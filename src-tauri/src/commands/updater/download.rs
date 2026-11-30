use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use reqwest::{header, Client, Response, StatusCode};
use url::Url;

/// Writes into a caller-owned staging file. The caller authenticates it before promotion.
pub(crate) async fn fetch(
    urls: &[Url],
    part: &Path,
    max_bytes: u64,
    progress: &mut (impl FnMut(u64, Option<u64>) + Send),
) -> Result<(), String> {
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(45))
        .user_agent(concat!("Anya-Updater/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let mut last_error = String::from("No update download URL");
    for url in urls {
        match fetch_from(&client, url, part, max_bytes, progress).await {
            Ok(()) => return Ok(()),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

async fn fetch_from(
    client: &Client,
    url: &Url,
    part: &Path,
    max_bytes: u64,
    progress: &mut (impl FnMut(u64, Option<u64>) + Send),
) -> Result<(), String> {
    let mut offset = match fs::metadata(part) {
        Ok(meta) if meta.len() <= max_bytes => meta.len(),
        Ok(_) => 0,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => return Err(e.to_string()),
    };
    loop {
        let mut request = client
            .get(url.clone())
            .header(header::ACCEPT, "application/octet-stream")
            .header(header::ACCEPT_ENCODING, "identity");
        if offset > 0 {
            request = request.header(header::RANGE, format!("bytes={offset}-"));
        }
        let mut response = request.send().await.map_err(|e| e.to_string())?;
        let range = content_range(&response);
        if response.status() == StatusCode::RANGE_NOT_SATISFIABLE && offset > 0 {
            if range.strip_prefix("bytes */").and_then(|s| s.parse().ok()) == Some(offset) {
                progress(offset, Some(offset));
                return Ok(());
            }
            offset = 0;
            continue;
        }
        if response
            .headers()
            .get(header::CONTENT_ENCODING)
            .is_some_and(|h| h != "identity")
        {
            return Err("Unexpected transfer encoding for update download".into());
        }
        let (start, segment_end, total) = match response.status() {
            StatusCode::OK => (0, response.content_length(), response.content_length()),
            StatusCode::PARTIAL_CONTENT => match parse_range(range, offset) {
                Some((end, total)) => (offset, Some(end), Some(total)),
                None if offset > 0 => {
                    offset = 0;
                    continue;
                }
                None => return Err("Invalid Content-Range for update download".into()),
            },
            status => return Err(format!("Update download returned HTTP {status}")),
        };
        if total.is_some_and(|size| size > max_bytes) {
            return Err("Update download exceeds its size limit".into());
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(start == 0)
            .append(start > 0)
            .open(part)
            .map_err(|e| e.to_string())?;
        offset = start;
        progress(offset, total);
        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            let next = offset
                .checked_add(chunk.len() as u64)
                .ok_or("Update too large")?;
            if next > segment_end.unwrap_or(max_bytes) {
                return Err("Update response body exceeds its declared size".into());
            }
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            offset = next;
            progress(offset, total);
        }
        if segment_end.is_some_and(|end| end != offset) || offset == 0 {
            return Err("Incomplete update download".into());
        }
        if total.is_none_or(|size| size == offset) {
            file.sync_data().map_err(|e| e.to_string())?;
            return Ok(());
        }
        // Some servers cap the length of each 206 response.
    }
}

fn content_range(response: &Response) -> &str {
    response
        .headers()
        .get(header::CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
}

/// Return exclusive end and total, only for a contiguous, bounded HTTP byte range.
fn parse_range(header: &str, offset: u64) -> Option<(u64, u64)> {
    let (range, total) = header.strip_prefix("bytes ")?.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    let start: u64 = start.parse().ok()?;
    let end = end.parse::<u64>().ok()?.checked_add(1)?;
    let total = total.parse().ok()?;
    (start == offset && end > start && end <= total).then_some((end, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn server(
        responses: Vec<(&'static str, &'static str)>,
    ) -> (Url, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}/file", listener.local_addr().unwrap())).unwrap();
        let task = tokio::spawn(async move {
            for (range, response) in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(stream.read_u8().await.unwrap());
                }
                let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
                if range.is_empty() {
                    assert!(!request.contains("range:"));
                } else {
                    assert!(request.contains(range), "{request}");
                }
                stream.write_all(response.as_bytes()).await.unwrap();
            }
        });
        (url, task)
    }

    fn temp_file() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("anya-updater-test-{}.part", uuid::Uuid::new_v4()))
    }

    #[tokio::test]
    async fn resumes_after_disconnect_on_a_new_request() {
        let path = temp_file();
        let (url, task) = server(vec![
            ("", "HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nabc"),
            ("range: bytes=3-", "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 3-5/6\r\nContent-Length: 3\r\n\r\ndef"),
        ]).await;
        assert!(fetch(std::slice::from_ref(&url), &path, 6, &mut |_, _| {})
            .await
            .is_err());
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        let mut first = None;
        fetch(&[url], &path, 6, &mut |n, size| {
            first.get_or_insert((n, size));
        })
        .await
        .unwrap();
        assert_eq!(first, Some((3, Some(6))));
        assert_eq!(fs::read(&path).unwrap(), b"abcdef");
        task.await.unwrap();
        fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn ignores_wrong_range_and_restarts_on_full_response() {
        let path = temp_file();
        fs::write(&path, b"old").unwrap();
        let (url, task) = server(vec![
            ("range: bytes=3-", "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 1-3/6\r\nContent-Length: 3\r\n\r\nbcd"),
            ("", "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nabcdef"),
        ]).await;
        fetch(&[url], &path, 6, &mut |_, _| {}).await.unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"abcdef");
        task.await.unwrap();
        fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn mirror_can_ignore_range_and_overwrite_partial() {
        let path = temp_file();
        fs::write(&path, b"old").unwrap();
        let (first, first_task) = server(vec![(
            "range: bytes=3-",
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n",
        )])
        .await;
        let (second, second_task) = server(vec![(
            "range: bytes=3-",
            "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\ngood",
        )])
        .await;
        fetch(&[first, second], &path, 4, &mut |_, _| {})
            .await
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"good");
        first_task.await.unwrap();
        second_task.await.unwrap();
        fs::remove_file(path).unwrap();
    }
}
