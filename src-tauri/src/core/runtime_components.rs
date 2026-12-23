//! Content-pinned Office and Deno runtimes shared across desktop releases.
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::core::tools::error::ToolError;

#[derive(Deserialize)]
struct Index {
    #[serde(default)]
    components: HashMap<String, Package>,
}

#[derive(Deserialize)]
struct Package {
    version: String,
    asset: String,
    size: u64,
    sha256: String,
    files: Vec<PackageFile>,
}

#[derive(Deserialize)]
struct PackageFile {
    path: String,
    size: u64,
    sha256: String,
    #[cfg(unix)]
    #[serde(default)]
    executable: bool,
}

// The manifest is embedded in the signed desktop update. Network content cannot
// substitute an archive, executable, or version by replacing a remote manifest.
static INDEX: LazyLock<Index> = LazyLock::new(|| {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/components.json")))
        .expect("build-time component manifest")
});

#[derive(Clone, Copy)]
pub(crate) enum Component {
    Office,
    Deno,
}

impl Component {
    fn name(self) -> &'static str {
        match self {
            Self::Office => "office",
            Self::Deno => "deno",
        }
    }

    fn entry(self) -> &'static str {
        match self {
            Self::Office => "kit/BUILD.json",
            Self::Deno if cfg!(windows) => "deno.exe",
            Self::Deno => "deno",
        }
    }

    fn package(self) -> Result<&'static Package, ToolError> {
        INDEX.components.get(self.name()).ok_or_else(|| {
            ToolError::new(format!(
                "Missing {} runtime. Build the development resources first.",
                self.name()
            ))
        })
    }

    fn cache_root(self) -> Result<PathBuf, ToolError> {
        Ok(local_data()?.join("components").join(self.name()))
    }

    #[cfg(debug_assertions)]
    fn development(self) -> Option<PathBuf> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        match self {
            Self::Office => {
                let path = root.join("resources/office");
                path.join(self.entry()).is_file().then_some(path)
            }
            Self::Deno => {
                let path = root.join("binaries").join(format!(
                    "deno-{}{}",
                    env!("TARGET_TRIPLE"),
                    std::env::consts::EXE_SUFFIX
                ));
                path.is_file().then_some(path)
            }
        }
    }

    fn installed_path(self, dir: &Path) -> Option<PathBuf> {
        if !dir.join(self.entry()).is_file()
            || fs::read_to_string(dir.join(".complete")).ok()? != self.package().ok()?.version
        {
            return None;
        }
        Some(match self {
            Self::Office => dir.to_owned(),
            Self::Deno => dir.join(self.entry()),
        })
    }

    /// Status checks never trigger network requests.
    pub(crate) fn installed(self) -> Option<PathBuf> {
        #[cfg(debug_assertions)]
        if let Some(path) = self.development() {
            return Some(path);
        }
        self.installed_path(&self.cache_root().ok()?.join(&self.package().ok()?.version))
    }

    pub(crate) fn ensure(self) -> Result<PathBuf, ToolError> {
        if let Some(path) = self.installed() {
            return Ok(path);
        }
        // Some synchronous tool entrypoints run inside a Tokio task and others
        // do not. Enter the download runtime on a plain OS thread in both cases.
        std::thread::spawn(move || self.install())
            .join()
            .map_err(|_| ToolError::new("Runtime component worker failed"))?
    }

    fn install(self) -> Result<PathBuf, ToolError> {
        let root = self.cache_root()?;
        let staged = local_data()?.join("legacy-components");
        let installed = std::env::current_exe()?.parent().map(Path::to_path_buf);
        self.install_in(&root, &staged, installed)
    }

    fn install_in(
        self,
        root: &Path,
        staged: &Path,
        installed: Option<PathBuf>,
    ) -> Result<PathBuf, ToolError> {
        let package = self.package()?;
        fs::create_dir_all(root)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("install.lock"))?;
        lock.lock()?;
        let target = root.join(&package.version);
        if let Some(path) = self.installed_path(&target) {
            return Ok(path);
        }
        // All temporary trees are in this dedicated, locked component directory.
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with(".unpack-")
                && entry.file_type()?.is_dir()
            {
                fs::remove_dir_all(entry.path())?;
            }
        }
        let tmp = tempfile::Builder::new()
            .prefix(".unpack-")
            .tempdir_in(root)?;
        let mut reused = false;
        for previous in std::iter::once(staged.to_owned()).chain(installed) {
            let link_staged_files = previous == staged;
            let source = match self {
                Self::Office => previous.join("office"),
                Self::Deno => previous,
            };
            if source.join(self.entry()).is_file()
                && copy_legacy(package, &source, tmp.path(), link_staged_files).is_ok()
            {
                reused = true;
                break;
            }
        }
        if !reused {
            let archive = root.join(format!("{}.part", package.sha256));
            obtain_archive(package, &archive)?;
            extract(package, &archive, tmp.path())?;
            let _ = fs::remove_file(archive);
        }
        fs::write(tmp.path().join(".complete"), package.version.as_bytes())?;
        if target.exists() {
            // An earlier complete tree has lost its entrypoint or marker.
            fs::remove_dir_all(&target)?;
        }
        fs::rename(tmp.path(), &target)?;
        // The MSI saved these old runtime files solely for the first migration.
        match self {
            Self::Office => {
                let _ = fs::remove_dir_all(staged.join("office"));
            }
            Self::Deno => {
                let _ = fs::remove_file(staged.join(self.entry()));
            }
        }
        let _ = fs::remove_dir(staged);
        self.installed_path(&target)
            .ok_or_else(|| ToolError::new("Component is incomplete after install"))
    }
}

pub(crate) fn local_data() -> Result<PathBuf, ToolError> {
    let id = if cfg!(debug_assertions) {
        "ai.anya.desktop.debug"
    } else {
        "ai.anya.desktop"
    };
    dirs::data_local_dir()
        .map(|path| path.join(id))
        .ok_or_else(|| ToolError::new("Local application data directory unavailable"))
}

fn copy_verified(
    source: impl Read,
    destination: &Path,
    info: &PackageFile,
) -> Result<(), ToolError> {
    fs::create_dir_all(destination.parent().expect("component path parent"))?;
    // A rejected partial migration may already have placed a verified hard link
    // here. Unlink it before extracting a replacement so its source stays intact.
    if destination.exists() {
        fs::remove_file(destination)?;
    }
    let mut output = File::create_new(destination)?;
    let mut reader = source.take(info.size + 1);
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut written = 0u64;
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        output.write_all(&buffer[..n])?;
        hash.update(&buffer[..n]);
        written += n as u64;
    }
    if written != info.size || format!("{:x}", hash.finalize()) != info.sha256 {
        return Err(ToolError::new(format!(
            "Incorrect component file: {}",
            info.path
        )));
    }
    #[cfg(unix)]
    if info.executable {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(destination, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn copy_legacy(
    package: &Package,
    source: &Path,
    dest: &Path,
    link_staged_files: bool,
) -> Result<(), ToolError> {
    for info in &package.files {
        let input = source.join(&info.path);
        let output = dest.join(&info.path);
        let replacement: Option<&[u8]> = match info.path.as_str() {
            "runtime.mjs" => Some(include_bytes!(concat!(env!("OUT_DIR"), "/runtime.mjs"))),
            "THIRD_PARTY_LICENSES.txt" => Some(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/THIRD_PARTY_LICENSES.txt"
            ))),
            _ => None,
        };
        if let Some(bytes) = replacement {
            copy_verified(bytes, &output, info)?;
            continue;
        }
        if link_staged_files {
            fs::create_dir_all(output.parent().expect("component path parent"))?;
            if fs::hard_link(&input, &output).is_ok() {
                if !file_matches(&output, info.size, &info.sha256) {
                    return Err(ToolError::new(format!(
                        "Incorrect staged file: {}",
                        info.path
                    )));
                }
                continue;
            }
        }
        copy_verified(File::open(input)?, &output, info)?;
    }
    Ok(())
}

fn file_matches(path: &Path, size: u64, sha256: &str) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    if file.metadata().map(|m| m.len()).ok() != Some(size) {
        return false;
    }
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).is_ok() && format!("{:x}", hash.finalize()) == sha256
}

fn obtain_archive(package: &Package, archive: &Path) -> Result<(), ToolError> {
    use crate::commands::updater::download::fetch;
    if file_matches(archive, package.size, &package.sha256) {
        return Ok(());
    }
    if archive.metadata().is_ok_and(|m| m.len() >= package.size) {
        fs::remove_file(archive)?;
    }
    let mut error = String::new();
    for base in [
        "https://gitcode.com/GuoLvaita/Anya/releases/download",
        "https://github.com/rururunu/Anya/releases/download",
    ] {
        let url = format!("{base}/v{}/{}", env!("CARGO_PKG_VERSION"), package.asset)
            .parse()
            .map_err(|_| ToolError::new("Invalid component URL"))?;
        let result =
            tauri::async_runtime::block_on(fetch(&[url], archive, package.size, &mut |_, _| {}));
        if let Err(reason) = result {
            error = reason;
            continue;
        }
        if file_matches(archive, package.size, &package.sha256) {
            return Ok(());
        }
        fs::remove_file(archive)?;
        error = "Component archive failed integrity verification".to_owned();
    }
    Err(ToolError::new(format!(
        "Cannot install {}: {error}",
        package.asset
    )))
}

fn extract(package: &Package, archive: &Path, dest: &Path) -> Result<(), ToolError> {
    let zip_err = |error: zip::result::ZipError| ToolError::new(error.to_string());
    let mut zip = zip::ZipArchive::new(File::open(archive)?).map_err(zip_err)?;
    if zip.len() != package.files.len() {
        return Err(ToolError::new("Unexpected component archive entries"));
    }
    // Only the paths in the app's pinned manifest are created on disk.
    for info in &package.files {
        let entry = zip.by_name(&info.path).map_err(zip_err)?;
        copy_verified(entry, &dest.join(&info.path), info)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_staging_cannot_alter_the_migration_source_or_supersede_download() {
        let tmp = tempfile::tempdir().unwrap();
        let staged = tmp.path().join("legacy");
        let dest = tmp.path().join("output");
        fs::create_dir_all(&staged).unwrap();
        fs::write(staged.join("one"), b"ok").unwrap();
        fs::write(staged.join("two"), b"no").unwrap();
        let package = Package {
            version: "fixture".into(),
            asset: String::new(),
            size: 0,
            sha256: String::new(),
            files: ["one", "two"]
                .iter()
                .map(|name| PackageFile {
                    path: name.to_string(),
                    size: 2,
                    sha256: format!("{:x}", Sha256::digest(b"ok")),
                    #[cfg(unix)]
                    executable: false,
                })
                .collect(),
        };
        assert!(copy_legacy(&package, &staged, &dest, true).is_err());
        let archive = tmp.path().join("runtime.zip");
        let mut zip = zip::ZipWriter::new(File::create(&archive).unwrap());
        for file in &package.files {
            zip.start_file(&file.path, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"ok").unwrap();
        }
        zip.finish().unwrap();
        extract(&package, &archive, &dest).unwrap();
        assert_eq!(fs::read(dest.join("two")).unwrap(), b"ok");
        assert_eq!(fs::read(staged.join("two")).unwrap(), b"no");
    }

    #[test]
    #[ignore = "requires the extracted old MSI's migrated legacy-components directory"]
    fn migrates_staged_office_without_network() {
        let source = std::env::var_os("ANYA_TEST_LEGACY_COMPONENTS").expect("legacy directory");
        let staging = tempfile::tempdir().unwrap();
        let package = Component::Office.package().unwrap();
        copy_legacy(
            package,
            &Path::new(&source).join("office"),
            staging.path(),
            true,
        )
        .unwrap();
        for file in &package.files {
            assert!(
                file_matches(&staging.path().join(&file.path), file.size, &file.sha256),
                "{}",
                file.path
            );
        }
    }

    #[test]
    #[ignore = "integration with generated release components; run after build-components.mjs"]
    fn installs_real_office_archive_and_reuses_legacy_deno_offline() {
        use std::process::Command;
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let assets = repo.parent().unwrap().join("release/components");
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("cache");
        let legacy = tmp.path().join("legacy-components");
        fs::create_dir_all(&legacy).unwrap();
        let office_cache = cache.join("office");
        fs::create_dir_all(&office_cache).unwrap();
        let office = Component::Office.package().unwrap();
        fs::copy(
            assets.join(&office.asset),
            office_cache.join(format!("{}.part", office.sha256)),
        )
        .unwrap();
        let office_path = Component::Office
            .install_in(&office_cache, &legacy, None)
            .unwrap();
        let deno = repo.join(format!(
            "binaries/deno-{}{}",
            env!("TARGET_TRIPLE"),
            std::env::consts::EXE_SUFFIX
        ));
        fs::create_dir_all(&legacy).unwrap();
        fs::copy(deno, legacy.join(Component::Deno.entry())).unwrap();
        let deno_path = Component::Deno
            .install_in(&cache.join("deno"), &legacy, None)
            .unwrap();
        assert!(!legacy.join(Component::Deno.entry()).exists());
        assert_eq!(
            deno_path,
            Component::Deno
                .install_in(&cache.join("deno"), &legacy, None)
                .unwrap()
        );
        assert!(Command::new(deno_path)
            .arg("--version")
            .output()
            .unwrap()
            .status
            .success());
        let node = office_path.join(if cfg!(windows) { "node.exe" } else { "node" });
        assert!(Command::new(node)
            .arg("--version")
            .output()
            .unwrap()
            .status
            .success());
        assert!(office_path.join("kit/worker.mjs").is_file());
    }
}
