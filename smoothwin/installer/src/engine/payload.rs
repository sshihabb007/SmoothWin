use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

pub const SMOOTH_EXE: &str = "smooth.exe";
pub const SETUP_EXE: &str = "Smooth-Setup.exe";

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn embedded_entry(name: &str) -> Option<(&'static [u8], &'static str)> {
    PAYLOAD.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(name)).map(|(_, bytes, sha)| (*bytes, *sha))
}

pub fn dev_fallback_dirs_for(exe_path: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let Some(mut cur) = exe_path.parent() else {
        return dirs;
    };
    loop {
        let is_target = cur.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("target"));
        if is_target {
            let Some(crate_root) = cur.parent() else {
                return dirs;
            };
            if !crate_root.join("Cargo.toml").is_file() {
                return dirs;
            }
            let is_standalone_installer = crate_root.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("installer"))
                && crate_root.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("smoothwin"));
            if is_standalone_installer && let Some(repo_root) = crate_root.parent().and_then(|p| p.parent()) && repo_root.join("Cargo.toml").is_file() {
                for candidate in [
                    repo_root.join("target").join("release"),
                    repo_root.join("vendor").join("winrust").join("target").join("release"),
                    repo_root.join("dist"),
                    cur.join("release"),
                ] {
                    if candidate.is_dir() && !dirs.contains(&candidate) {
                        dirs.push(candidate);
                    }
                }
                return dirs;
            }
            let release = cur.join("release");
            if release.is_dir() {
                dirs.push(release);
            }
            return dirs;
        }
        let Some(parent) = cur.parent() else {
            return dirs;
        };
        cur = parent;
    }
}

pub fn dev_fallback_dir_for(exe_path: &Path) -> Option<PathBuf> {
    dev_fallback_dirs_for(exe_path).into_iter().next()
}

pub fn dev_fallback_file(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    for dir in dev_fallback_dirs_for(&exe) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn has_payload(name: &str) -> bool {
    embedded_entry(name).is_some() || dev_fallback_file(name).is_some()
}

pub fn expected_sha256(name: &str) -> Option<String> {
    if let Some((_, sha)) = embedded_entry(name) {
        return Some(sha.to_string());
    }
    let dev = dev_fallback_file(name)?;
    sha256_file(&dev)
}

pub fn is_file_stale(name: &str, installed_path: &Path) -> bool {
    let Some(expected) = expected_sha256(name) else {
        return false;
    };
    match sha256_file(installed_path) {
        Some(actual) => !actual.eq_ignore_ascii_case(&expected),
        None => true,
    }
}

pub fn decompress_and_verify(name: &str, compressed: &[u8], expected_sha: &str) -> Result<Vec<u8>, String> {
    let raw = miniz_oxide::inflate::decompress_to_vec(compressed).map_err(|e| format!("failed to decompress {name}: {e:?}"))?;
    let actual = sha256_hex(&raw);
    if !actual.eq_ignore_ascii_case(expected_sha) {
        return Err(format!("SHA-256 verification failed for {name}: expected {expected_sha}, got {actual}"));
    }
    Ok(raw)
}

pub fn extract_to(name: &str, dest_file: &Path) -> Result<(), String> {
    if let Some((compressed, expected_sha)) = embedded_entry(name) {
        let raw = decompress_and_verify(name, compressed, expected_sha)?;
        if let Some(parent) = dest_file.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let mut f = File::create(dest_file).map_err(|e| format!("{}: {e}", dest_file.display()))?;
        f.write_all(&raw).map_err(|e| format!("{}: {e}", dest_file.display()))?;
        f.sync_all().map_err(|e| format!("{}: {e}", dest_file.display()))?;
        return Ok(());
    }

    if let Some(src) = dev_fallback_file(name) {
        let raw = fs::read(&src).map_err(|e| format!("{}: {e}", src.display()))?;
        if raw.is_empty() {
            return Err(format!("{} is empty", src.display()));
        }
        if let Some(parent) = dest_file.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let mut f = File::create(dest_file).map_err(|e| format!("{}: {e}", dest_file.display()))?;
        f.write_all(&raw).map_err(|e| format!("{}: {e}", dest_file.display()))?;
        f.sync_all().map_err(|e| format!("{}: {e}", dest_file.display()))?;
        return Ok(());
    }

    Err(format!("embedded payload for {name} is not available in this build"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("smooth-payload-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn compress_decompress_and_sha256_verify_round_trip() {
        let data = b"Smooth installer binary payload test data 0123456789".repeat(256);
        let expected = sha256_hex(&data);
        let compressed = miniz_oxide::deflate::compress_to_vec(&data, 9);
        assert!(compressed.len() < data.len());

        let ok = decompress_and_verify("smooth.exe", &compressed, &expected).unwrap();
        assert_eq!(ok, data);

        let wrong_sha = "0".repeat(64);
        let err = decompress_and_verify("smooth.exe", &compressed, &wrong_sha).unwrap_err();
        assert!(err.contains("SHA-256 verification failed"));

        let corrupt = decompress_and_verify("smooth.exe", &[0xFF, 0x00, 0xAB], &expected);
        assert!(corrupt.is_err());
    }

    #[test]
    fn dev_fallback_supports_standalone_installer_workspace_and_rejects_downloads() {
        let root = temp_dir("dev-fallback");
        let repo = root.join("SmoothWin");
        let root_rel = repo.join("target").join("release");
        let winrust_rel = repo.join("vendor").join("winrust").join("target").join("release");
        let inst = repo.join("smoothwin").join("installer");
        let inst_dbg = inst.join("target").join("debug").join("deps");
        fs::create_dir_all(&root_rel).unwrap();
        fs::create_dir_all(&winrust_rel).unwrap();
        fs::create_dir_all(&inst_dbg).unwrap();
        fs::write(repo.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::write(inst.join("Cargo.toml"), "[workspace]\n").unwrap();

        let test_exe = inst_dbg.join("smooth_installer.exe");
        let dirs = dev_fallback_dirs_for(&test_exe);
        assert_eq!(dirs, vec![root_rel.clone(), winrust_rel.clone()]);
        assert_eq!(dev_fallback_dir_for(&test_exe), Some(root_rel));

        let downloads = root.join("Downloads").join("Smooth-Setup.exe");
        assert_eq!(dev_fallback_dir_for(&downloads), None);

        let fake_target = root.join("Downloads").join("target").join("debug").join("smooth-installer.exe");
        assert_eq!(dev_fallback_dir_for(&fake_target), None);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn sha256_file_streams_multichunk_files() {
        let dir = temp_dir("sha-file");
        let path = dir.join("sample.bin");
        let bytes = vec![0xA5u8; 150_000];
        fs::write(&path, &bytes).unwrap();
        assert_eq!(sha256_file(&path), Some(sha256_hex(&bytes)));
        let _ = fs::remove_dir_all(&dir);
    }
}
