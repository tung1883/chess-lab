//! Downloads the official Stockfish build, following plaind's approach: `curl` and `tar` ship with
//! Windows 10 and later, macOS and Linux, so no HTTP or zip code is needed.

use crate::Engine;
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The official build for this system.
const ASSET: &str = if cfg!(all(windows, target_arch = "aarch64")) {
    "stockfish-windows-arm64-universal.zip"
} else if cfg!(windows) {
    "stockfish-windows-x86-64-universal.zip"
} else if cfg!(target_os = "macos") {
    "stockfish-macos-universal.tar.gz"
} else if cfg!(target_arch = "aarch64") {
    "stockfish-linux-arm64-universal.tar.gz"
} else {
    "stockfish-linux-x86-64-universal.tar.gz"
};

/// The engine program's file name.
pub const EXE: &str = if cfg!(windows) { "stockfish.exe" } else { "stockfish" };

/// Where a downloaded engine is kept.
pub fn engine_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let data = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
    };
    data.map(|d| d.join("chess-lab").join("engine"))
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let mut command = Command::new(program);
    command.args(args);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    let status = command.status().with_context(|| format!("cannot run {program}"))?;
    if !status.success() {
        bail!("{program} failed ({status})");
    }
    Ok(())
}

fn find_exe(dir: &Path) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_exe(&path) {
                return Some(found);
            }
        } else {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            // the program, not the source or notes that come with it
            let program = if cfg!(windows) { name.ends_with(".exe") } else { !name.contains('.') };
            if name.starts_with("stockfish") && program {
                return Some(path);
            }
        }
    }
    None
}

/// Downloads into `dir` and returns the path of an engine that answers.
pub fn download(dir: &Path) -> Result<PathBuf> {
    let unpacked = dir.join("unpacked");
    std::fs::create_dir_all(&unpacked)?;
    let zip = dir.join(ASSET);
    let (zip_text, unpacked_text) = (zip.to_string_lossy().into_owned(), unpacked.to_string_lossy().into_owned());
    let url = format!("https://github.com/official-stockfish/Stockfish/releases/latest/download/{ASSET}");
    run("curl", &["-sSfL", "-o", &zip_text, &url])?;
    run("tar", &["-xf", &zip_text, "-C", &unpacked_text])?;
    let found = find_exe(&unpacked).ok_or_else(|| anyhow!("the download held no Stockfish program"))?;
    let target = dir.join(EXE);
    std::fs::rename(found, &target)?;
    #[cfg(unix)]
    std::fs::set_permissions(&target, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let _ = std::fs::remove_dir_all(&unpacked);
    let _ = std::fs::remove_file(&zip);
    Engine::id_name(&target).ok_or_else(|| anyhow!("the downloaded engine does not start"))?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    /// Goes online: run with `cargo test -p engine -- --ignored`.
    #[test]
    #[ignore]
    fn downloads_an_engine_that_starts() {
        let dir = std::env::temp_dir().join(format!("chess-lab-engine-{}", std::process::id()));
        let engine = super::download(&dir).unwrap();
        assert!(engine.ends_with(super::EXE));
        let _ = std::fs::remove_dir_all(dir);
    }
}
