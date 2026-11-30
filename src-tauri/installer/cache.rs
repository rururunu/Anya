#![windows_subsystem = "windows"]

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const INVENTORY: &str = include_str!(env!("ANYA_CACHE_INVENTORY"));
const VERSION: &str = env!("ANYA_CACHE_VERSION");

// The MSI removes the old installation immediately after this action. Keep local
// files as candidates only. The app checks hashes embedded in its signed release.
fn stage_legacy(install: &Path, data: &Path) {
    for line in INVENTORY.lines() {
        let mut fields = line.split('\t');
        let (Some(name), Some(version), Some(file), Some(size)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let relative = if name == "office" {
            Path::new("office").join(file)
        } else {
            Path::new(file).to_owned()
        };
        let source = install.join(&relative);
        let Ok(metadata) = fs::metadata(&source) else {
            continue;
        };
        if !metadata.is_file() || Some(metadata.len()) != size.parse().ok() {
            continue;
        }
        if data
            .join("components")
            .join(name)
            .join(version)
            .join(".complete")
            .is_file()
        {
            continue;
        }
        let target = data.join("legacy-components").join(relative);
        if target.exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        if let Err(error) = fs::hard_link(&source, &target) {
            if error.kind() != ErrorKind::AlreadyExists {
                let _ = copy_candidate(&source, &target);
            }
        }
    }
}

// Publish a finished copy without replacing a concurrent installer's seed.
fn copy_candidate(source: &Path, target: &Path) -> io::Result<()> {
    if target.exists() {
        return Ok(());
    }
    let mut input = File::open(source)?;
    let parent = target.parent().ok_or(ErrorKind::InvalidInput)?;
    fs::create_dir_all(parent)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = parent.join(format!(".anya-cache-{}-{nonce}.part", std::process::id()));
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let copied = io::copy(&mut input, &mut output).and_then(|_| output.sync_all());
    drop(output);
    let result = copied.and_then(|_| match fs::hard_link(&temp, target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(_) => fs::rename(&temp, target),
    });
    let _ = fs::remove_file(temp);
    result
}

fn main() {
    let mut args = env::args_os().skip(1);
    let (Some(install), Some(source), Some(local)) =
        (args.next(), args.next(), env::var_os("LOCALAPPDATA"))
    else {
        return;
    };
    let data = Path::new(&local).join("ai.anya.desktop");
    stage_legacy(Path::new(&install), &data);
    let _ = copy_candidate(
        Path::new(&source),
        &data.join("updates").join(VERSION).join("installer.msi"),
    );
}
