//! Downloads the official Stockfish build, following plaind's approach: `curl.exe` and `tar.exe`
//! ship with Windows 10 and later, so no HTTP or zip code is needed.

use crate::Engine;
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

const URL: &str = "https://github.com/official-stockfish/Stockfish/releases/latest/download/stockfish-windows-x86-64-universal.zip";

/// Where a downloaded engine is kept.
pub fn engine_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|a| Path::new(&a).join("chess-lab").join("engine"))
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
            if name.starts_with("stockfish") && name.ends_with(".exe") {
                return Some(path);
            }
        }
    }
    None
}

/// Downloads into `dir` and returns the path of a `stockfish.exe` that answers.
pub fn download(dir: &Path) -> Result<PathBuf> {
    let unpacked = dir.join("unpacked");
    std::fs::create_dir_all(&unpacked)?;
    let zip = dir.join("stockfish.zip");
    let (zip_text, unpacked_text) = (zip.to_string_lossy().into_owned(), unpacked.to_string_lossy().into_owned());
    run("curl.exe", &["-sSfL", "-o", &zip_text, URL])?;
    run("tar.exe", &["-xf", &zip_text, "-C", &unpacked_text])?;
    let found = find_exe(&unpacked).ok_or_else(|| anyhow!("the download held no Stockfish program"))?;
    let target = dir.join("stockfish.exe");
    std::fs::rename(found, &target)?;
    let _ = std::fs::remove_dir_all(&unpacked);
    let _ = std::fs::remove_file(&zip);
    Engine::id_name(&target).ok_or_else(|| anyhow!("the downloaded engine does not start"))?;
    Ok(target)
}
