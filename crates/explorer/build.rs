use std::{env, fs, path::PathBuf};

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

fn write_fallback_res(out_path: &PathBuf, ico_path: &PathBuf, manifest_path: &PathBuf) -> Result<(), String> {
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
    println!("cargo:rerun-if-changed=res/explorer.ico");
    println!("cargo:rerun-if-changed=res/explorer.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/explorer.ico")
        .set_manifest_file("res/explorer.manifest")
        .set("ProductName", "Smooth Explorer")
        .set("FileDescription", "Smooth Explorer")
        .set("CompanyName", "Smooth contributors")
        .set("OriginalFilename", "smooth-explorer.exe")
        .set("InternalName", "smooth-explorer")
        .set("LegalCopyright", "Copyright (c) 2026 Lemxy; MIT OR Apache-2.0");
    if let Err(e) = r.compile() {
        let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("res");
        let out_res = PathBuf::from(env::var("OUT_DIR").unwrap()).join("explorer.res");
        match write_fallback_res(&out_res, &dir.join("explorer.ico"), &dir.join("explorer.manifest")) {
            Ok(()) => {
                println!("cargo:rustc-link-arg={}", out_res.display());
            }
            Err(res_err) => {
                println!("cargo:warning=no explorer resources ({e}); fallback failed: {res_err}");
            }
        }
    }
}
