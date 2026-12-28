//! Transfers are limited to pinned catalog files. Only verified bytes reach disk.
use crate::{
    catalog::{self, Asset},
    prefs::atomic_write,
};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::fetch;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix::fetch;
/// Returns false when canceled. Existing good files survive errors or cancellation.
pub fn install(
    dir: &Path,
    files: Vec<&'static Asset>,
    stop: &AtomicBool,
    mut progress: impl FnMut(u64, u64, &str),
) -> Result<bool, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let total = catalog::total(&files);
    let mut done = 0;
    for asset in files {
        if stop.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let target = dir.join(&asset.name);
        progress(done, total, &asset.name);
        let valid =
            asset.present(dir) && std::fs::read(&target).is_ok_and(|bytes| asset.validate(&bytes));
        if !valid {
            let result = fetch(asset, stop, |n| progress(done + n, total, &asset.name));
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let data = result.map_err(|e| format!("{} · {e}", asset.name))?;
            if !asset.validate(&data) {
                return Err(format!("SHA-256 · {}", asset.name));
            }
            atomic_write(&target, &data).map_err(|e| e.to_string())?;
        }
        done += asset.bytes;
        progress(done, total, &asset.name);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn scratch(name: &str) -> std::path::PathBuf {
        let path =
            Path::new("target/checks/downloads").join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }
    #[test]
    fn cancellation_keeps_existing_files_and_never_opens_a_connection() {
        let dir = scratch("cancel");
        let before = b"partial, preserve until a checked replacement exists";
        let file = catalog::find(catalog::VAD).unwrap();
        fs::write(dir.join(&file.name), before).unwrap();
        let stop = AtomicBool::new(true);
        assert!(
            !install(&dir, vec![file], &stop, |_, _, _| panic!(
                "canceled before progress"
            ))
            .unwrap()
        );
        assert_eq!(fs::read(dir.join(&file.name)).unwrap(), before);
    }
    #[test]
    fn same_length_invalid_file_is_rejected_before_decompression() {
        let dir = scratch("corrupt");
        let file = catalog::find(catalog::PARA).unwrap();
        fs::write(dir.join(&file.name), vec![0x11; file.bytes as usize]).unwrap();
        assert!(file.present(&dir));
        assert!(file.read(&dir).unwrap_err().contains("SHA-256"));
    }
    #[test]
    #[ignore = "Run tools/test-models.ps1 first"]
    fn up_to_date_models_are_verified_offline_without_writes() {
        let files = catalog::required(&[catalog::TRIO.to_string()], true, true);
        let dir = Path::new("target/checks/models");
        let stamps = || {
            files
                .iter()
                .map(|f| {
                    let path = dir.join(&f.name);
                    assert!(f.validate(&fs::read(&path).unwrap()));
                    fs::metadata(path).unwrap().modified().unwrap()
                })
                .collect::<Vec<_>>()
        };
        let before = stamps();
        let total = catalog::total(&files);
        let mut last = 0;
        assert!(
            install(
                dir,
                files.clone(),
                &AtomicBool::new(false),
                |now, size, name| {
                    assert_eq!(size, total);
                    assert!(now >= last && now <= total && catalog::find(name).is_some());
                    last = now;
                }
            )
            .unwrap()
        );
        assert_eq!(last, total);
        assert_eq!(before, stamps());
    }
}
