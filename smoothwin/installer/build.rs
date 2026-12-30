use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const CORE_PAYLOAD: &str = "smooth.exe";
const COMPANION_PAYLOADS: &[&str] = &[
    "rust-explorer.exe",
    "rtaskmgr-win32.exe",
    "photoview.exe",
    "wiztree.exe",
    "rs-du.exe",
    "wintools.exe",
];

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn generate_payload(out_dir: &Path) {
    println!("cargo:rerun-if-env-changed=SMOOTH_INSTALLER_PAYLOAD_DIR");
    let payload_rs = out_dir.join("payload.rs");

    let payload_dir = env::var_os("SMOOTH_INSTALLER_PAYLOAD_DIR").filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = payload_dir {
        println!("cargo:rerun-if-changed={}", dir.display());
        let smooth_src = dir.join(CORE_PAYLOAD);
        println!("cargo:rerun-if-changed={}", smooth_src.display());

        let mut sources: Vec<(&str, PathBuf)> = Vec::new();
        if smooth_src.is_file() {
            sources.push((CORE_PAYLOAD, smooth_src));
            for &name in COMPANION_PAYLOADS {
                let candidate = dir.join(name);
                println!("cargo:rerun-if-changed={}", candidate.display());
                if candidate.is_file() {
                    sources.push((name, candidate));
                }
            }
        }

        if !sources.is_empty() {
            let mut entries = String::new();
            for (name, src) in &sources {
                let raw = fs::read(src).unwrap_or_else(|e| panic!("failed to read {}: {e}", src.display()));
                let digest = sha256_hex(&raw);
                let compressed = miniz_oxide::deflate::compress_to_vec(&raw, 9);
                let bin_name = format!("{name}.bin");
                let bin_path = out_dir.join(&bin_name);
                fs::write(&bin_path, &compressed).unwrap_or_else(|e| panic!("failed to write {}: {e}", bin_path.display()));
                entries.push_str(&format!("    (\"{name}\", include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{bin_name}\")), \"{digest}\"),\n"));
            }
            let code = format!("pub(crate) static PAYLOAD: &[(&str, &[u8], &str)] = &[\n{entries}];\n");
            fs::write(&payload_rs, code).expect("write payload.rs");
            return;
        }
        println!("cargo:warning=SMOOTH_INSTALLER_PAYLOAD_DIR={} does not contain {}; building with empty payload", dir.display(), CORE_PAYLOAD);
    }

    fs::write(&payload_rs, "pub(crate) static PAYLOAD: &[(&str, &[u8], &str)] = &[];\n").expect("write empty payload.rs");
}

fn push_res_entry(out: &mut Vec<u8>, type_id: u16, name_id: u16, data: &[u8], lang: u16, mem_flags: u16) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&type_id.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&name_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&mem_flags.to_le_bytes());
    out.extend_from_slice(&lang.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn write_fallback_res(out_path: &Path, ico_path: &Path, manifest_path: &Path) -> Result<(), String> {
    let mut res = Vec::new();
    push_res_entry(&mut res, 0, 0, &[], 0, 0);

    let ico = fs::read(ico_path).map_err(|e| format!("read {}: {e}", ico_path.display()))?;
    if ico.len() >= 6 && u16::from_le_bytes([ico[0], ico[1]]) == 0 && u16::from_le_bytes([ico[2], ico[3]]) == 1 {
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        if ico.len() >= 6 + count * 16 {
            let mut grp = Vec::with_capacity(6 + count * 14);
            grp.extend_from_slice(&ico[..6]);
            for i in 0..count {
                let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
                let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
                let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
                let end = offset.checked_add(size).ok_or("icon entry offset overflow")?;
                if end > ico.len() {
                    return Err("icon entry exceeds file bounds".into());
                }
                let id = (i + 1) as u16;
                push_res_entry(&mut res, 3, id, &ico[offset..end], 0x0409, 0x1010);
                grp.extend_from_slice(&entry[..12]);
                grp.extend_from_slice(&id.to_le_bytes());
            }
            push_res_entry(&mut res, 14, 1, &grp, 0x0409, 0x1030);
        }
    }

    let manifest = fs::read(manifest_path).map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
    push_res_entry(&mut res, 24, 1, &manifest, 0x0409, 0x0030);

    fs::write(out_path, res).map_err(|e| format!("write {}: {e}", out_path.display()))
}

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    generate_payload(&out_dir);

    println!("cargo:rerun-if-changed=res/installer.ico");
    println!("cargo:rerun-if-changed=res/installer.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/installer.ico")
        .set_manifest_file("res/installer.manifest")
        .set("ProductName", "Smooth Setup")
        .set("FileDescription", "Smooth Setup")
        .set("CompanyName", "Smooth contributors")
        .set("OriginalFilename", "Smooth-Setup.exe")
        .set("InternalName", "smooth-installer")
        .set("LegalCopyright", "Smooth contributors, GPL-3.0-only");

    if let Err(e) = r.compile() {
        let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("res");
        let out_res = out_dir.join("installer.res");
        match write_fallback_res(&out_res, &dir.join("installer.ico"), &dir.join("installer.manifest")) {
            Ok(()) => {
                println!("cargo:rustc-link-arg={}", out_res.display());
            }
            Err(res_err) => {
                println!("cargo:warning=no installer resources ({e}); fallback failed: {res_err}");
            }
        }
    }
}
