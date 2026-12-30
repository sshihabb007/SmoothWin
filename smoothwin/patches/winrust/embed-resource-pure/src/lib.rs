use std::{
    borrow::Cow,
    env,
    ffi::OsStr,
    fmt::{self, Display},
    fs,
    path::{Path, PathBuf},
};

pub const NONE: &[&OsStr] = &[];

#[derive(PartialEq, Eq, Debug)]
pub struct ParameterBundle<Ms, Mi, Is, Ii> {
    _macros: Mi,
    _include_dirs: Ii,
    _m: std::marker::PhantomData<(Ms, Is)>,
}

impl<Ms: AsRef<OsStr>, Mi: IntoIterator<Item = Ms>> From<Mi>
    for ParameterBundle<Ms, Mi, &'static &'static OsStr, &'static [&'static OsStr]>
{
    fn from(macros: Mi) -> Self {
        Self { _macros: macros, _include_dirs: NONE, _m: std::marker::PhantomData }
    }
}

pub struct ParamsMacros<Ms: AsRef<OsStr>, Mi: IntoIterator<Item = Ms>>(pub Mi, pub std::marker::PhantomData<Ms>);
pub struct ParamsIncludeDirs<Is: AsRef<OsStr>, Ii: IntoIterator<Item = Is>>(pub Ii, pub std::marker::PhantomData<Is>);
pub struct ParamsMacrosAndIncludeDirs<Ms: AsRef<OsStr>, Mi: IntoIterator<Item = Ms>, Is: AsRef<OsStr>, Ii: IntoIterator<Item = Is>>(
    pub Mi,
    pub Ii,
    pub std::marker::PhantomData<(Ms, Is)>,
);

#[must_use]
#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompilationResult {
    NotWindows,
    Ok,
    NotAttempted(Cow<'static, str>),
    Failed(Cow<'static, str>),
}

impl CompilationResult {
    pub fn manifest_optional(self) -> Result<(), CompilationResult> {
        match self {
            Self::NotWindows | Self::Ok | Self::NotAttempted(..) => Ok(()),
            err @ Self::Failed(..) => Err(err),
        }
    }

    pub fn manifest_required(self) -> Result<(), CompilationResult> {
        match self {
            Self::NotWindows | Self::Ok => Ok(()),
            err @ (Self::NotAttempted(..) | Self::Failed(..)) => Err(err),
        }
    }
}

impl Display for CompilationResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWindows => f.write_str("embed-resource: not building for windows"),
            Self::Ok => f.write_str("embed-resource: OK"),
            Self::NotAttempted(why) => write!(f, "embed-resource: not attempted: {why}"),
            Self::Failed(err) => write!(f, "embed-resource: failed: {err}"),
        }
    }
}

impl std::error::Error for CompilationResult {}

pub fn compile<
    T: AsRef<Path>,
    Ms: AsRef<OsStr>,
    Mi: IntoIterator<Item = Ms>,
    Is: AsRef<OsStr>,
    Ii: IntoIterator<Item = Is>,
    P: Into<ParameterBundle<Ms, Mi, Is, Ii>>,
>(
    resource_file: T,
    _parameters: P,
) -> CompilationResult {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return CompilationResult::NotWindows;
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let rc_path = manifest_dir.join(resource_file.as_ref());
    let stem = rc_path.file_stem().and_then(|s| s.to_str()).unwrap_or("resource");
    let out_res = out_dir.join(format!("{stem}.res"));
    match compile_rc_file(&rc_path, &out_res) {
        Ok(()) => {
            println!("cargo:rustc-link-arg={}", out_res.display());
            CompilationResult::Ok
        }
        Err(e) => CompilationResult::Failed(Cow::Owned(e)),
    }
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
    align4(out);
}

fn align4(buf: &mut Vec<u8>) {
    let rem = buf.len() & 3;
    if rem != 0 {
        buf.resize(buf.len() + (4 - rem), 0);
    }
}

fn push_utf16_nul(buf: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes());
}

fn build_ver_node(key: &str, w_type: u16, w_value_len: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&w_value_len.to_le_bytes());
    out.extend_from_slice(&w_type.to_le_bytes());
    push_utf16_nul(&mut out, key);
    if !value.is_empty() {
        align4(&mut out);
        out.extend_from_slice(value);
    }
    for child in children {
        align4(&mut out);
        out.extend_from_slice(child);
    }
    let len = out.len() as u16;
    out[0..2].copy_from_slice(&len.to_le_bytes());
    out
}

#[derive(Default)]
struct VersionInfo {
    id: u16,
    file_ver: [u16; 4],
    prod_ver: [u16; 4],
    file_os: u32,
    file_type: u32,
    string_table: String,
    strings: Vec<(String, String)>,
    translations: Vec<(u16, u16)>,
}

impl VersionInfo {
    fn encode(&self) -> Vec<u8> {
        let mut ffi = Vec::with_capacity(52);
        let dwords: [u32; 13] = [
            0xFEEF_04BD,
            0x0001_0000,
            ((self.file_ver[0] as u32) << 16) | (self.file_ver[1] as u32),
            ((self.file_ver[2] as u32) << 16) | (self.file_ver[3] as u32),
            ((self.prod_ver[0] as u32) << 16) | (self.prod_ver[1] as u32),
            ((self.prod_ver[2] as u32) << 16) | (self.prod_ver[3] as u32),
            0x0000_003F,
            0,
            if self.file_os != 0 { self.file_os } else { 0x0004_0004 },
            if self.file_type != 0 { self.file_type } else { 0x0000_0001 },
            0,
            0,
            0,
        ];
        for d in dwords {
            ffi.extend_from_slice(&d.to_le_bytes());
        }

        let mut root_children = Vec::new();
        if !self.strings.is_empty() {
            let mut str_nodes = Vec::with_capacity(self.strings.len());
            for (k, v) in &self.strings {
                let mut val_bytes = Vec::with_capacity((v.len() + 1) * 2);
                push_utf16_nul(&mut val_bytes, v);
                let wlen = (val_bytes.len() / 2) as u16;
                str_nodes.push(build_ver_node(k, 1, wlen, &val_bytes, &[]));
            }
            let table_key = if self.string_table.is_empty() { "040904B0" } else { self.string_table.as_str() };
            let st_node = build_ver_node(table_key, 1, 0, &[], &str_nodes);
            root_children.push(build_ver_node("StringFileInfo", 1, 0, &[], &[st_node]));
        }
        let translations = if self.translations.is_empty() { vec![(0x0409, 0x04B0)] } else { self.translations.clone() };
        let mut var_bytes = Vec::with_capacity(translations.len() * 4);
        for (lang, cp) in translations {
            var_bytes.extend_from_slice(&lang.to_le_bytes());
            var_bytes.extend_from_slice(&cp.to_le_bytes());
        }
        let var_node = build_ver_node("Translation", 0, var_bytes.len() as u16, &var_bytes, &[]);
        root_children.push(build_ver_node("VarFileInfo", 1, 0, &[], &[var_node]));

        build_ver_node("VS_VERSION_INFO", 0, ffi.len() as u16, &ffi, &root_children)
    }
}

fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let b = src.as_bytes();
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        if in_str {
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            if ch == '"' {
                in_str = false;
            }
            i += ch.len_utf8();
        } else if b[i] == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn parse_u32(s: &str) -> Result<u32, String> {
    let t = s.trim().trim_end_matches(['L', 'l', 'U', 'u']);
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).map_err(|e| format!("bad hex `{s}`: {e}"))
    } else {
        t.parse::<u32>().map_err(|e| format!("bad int `{s}`: {e}"))
    }
}

fn parse_quoted(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start();
    let rest = s.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((idx, ch)) = chars.next() {
        if ch == '\\' {
            if let Some((_, esc)) = chars.next() {
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => out.push(other),
                }
            }
        } else if ch == '"' {
            return Some((out, &rest[idx + 1..]));
        } else {
            out.push(ch);
        }
    }
    None
}

fn parse_ver4(rest: &str) -> Result<[u16; 4], String> {
    let mut out = [0u16; 4];
    for (i, part) in rest.split(',').take(4).enumerate() {
        out[i] = parse_u32(part)? as u16;
    }
    Ok(out)
}

fn add_ico(res: &mut Vec<u8>, group_id: u16, ico_path: &Path, next_icon_id: &mut u16) -> Result<(), String> {
    let ico = fs::read(ico_path).map_err(|e| format!("read {}: {e}", ico_path.display()))?;
    if ico.len() < 6 || u16::from_le_bytes([ico[0], ico[1]]) != 0 || u16::from_le_bytes([ico[2], ico[3]]) != 1 {
        return Err(format!("invalid ICO header in {}", ico_path.display()));
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if ico.len() < 6 + count * 16 {
        return Err(format!("truncated ICO directory in {}", ico_path.display()));
    }
    let mut grp = Vec::with_capacity(6 + count * 14);
    grp.extend_from_slice(&ico[..6]);
    for i in 0..count {
        let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let end = offset.checked_add(size).ok_or("icon entry offset overflow")?;
        if end > ico.len() {
            return Err(format!("icon entry exceeds bounds in {}", ico_path.display()));
        }
        let icon_id = *next_icon_id;
        *next_icon_id = next_icon_id.checked_add(1).ok_or("too many icon frames in .res")?;
        push_res_entry(res, 3, icon_id, &ico[offset..end], 0x0409, 0x1010);
        grp.extend_from_slice(&entry[..12]);
        grp.extend_from_slice(&icon_id.to_le_bytes());
    }
    push_res_entry(res, 14, group_id, &grp, 0x0409, 0x1030);
    Ok(())
}

fn compile_rc_file(rc_path: &Path, out_res: &Path) -> Result<(), String> {
    let raw = fs::read_to_string(rc_path).map_err(|e| format!("read {}: {e}", rc_path.display()))?;
    let base_dir = rc_path.parent().unwrap_or_else(|| Path::new("."));
    let cleaned = strip_comments(&raw);
    let mut res = Vec::new();
    push_res_entry(&mut res, 0, 0, &[], 0, 0);

    let mut next_icon_id: u16 = 1;
    let lines: Vec<&str> = cleaned.lines().collect();
    let mut idx = 0;
    while idx < lines.len() {
        let line = lines[idx].trim();
        idx += 1;
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(id_tok) = parts.next() else { continue };
        let Some(kind_tok) = parts.next() else { continue };
        let id = parse_u32(id_tok)? as u16;
        let after_id = line[id_tok.len()..].trim_start();
        let rest = after_id[kind_tok.len()..].trim();
        if kind_tok.eq_ignore_ascii_case("ICON") {
            let (rel, _) = parse_quoted(rest).ok_or_else(|| format!("expected quoted ICON path on `{line}`"))?;
            add_ico(&mut res, id, &base_dir.join(rel), &mut next_icon_id)?;
        } else if kind_tok == "24" || kind_tok.eq_ignore_ascii_case("RT_MANIFEST") {
            let (rel, _) = parse_quoted(rest).ok_or_else(|| format!("expected quoted manifest path on `{line}`"))?;
            let manifest = fs::read(base_dir.join(&rel)).map_err(|e| format!("read {rel}: {e}"))?;
            push_res_entry(&mut res, 24, id, &manifest, 0x0409, 0x0030);
        } else if kind_tok.eq_ignore_ascii_case("VERSIONINFO") {
            let mut vi = VersionInfo { id, ..Default::default() };
            let mut depth = 0usize;
            let mut started = false;
            let mut in_var = false;
            while idx < lines.len() {
                let vl = lines[idx].trim();
                idx += 1;
                if vl.is_empty() {
                    continue;
                }
                if vl.eq_ignore_ascii_case("BEGIN") || vl == "{" {
                    depth += 1;
                    started = true;
                    continue;
                }
                if vl.eq_ignore_ascii_case("END") || vl == "}" {
                    depth = depth.saturating_sub(1);
                    if started && depth == 0 {
                        break;
                    }
                    continue;
                }
                if !started {
                    let mut p = vl.splitn(2, char::is_whitespace);
                    let k = p.next().unwrap_or("");
                    let v = p.next().unwrap_or("").trim();
                    if k.eq_ignore_ascii_case("FILEVERSION") {
                        vi.file_ver = parse_ver4(v)?;
                    } else if k.eq_ignore_ascii_case("PRODUCTVERSION") {
                        vi.prod_ver = parse_ver4(v)?;
                    } else if k.eq_ignore_ascii_case("FILEOS") {
                        vi.file_os = parse_u32(v)?;
                    } else if k.eq_ignore_ascii_case("FILETYPE") {
                        vi.file_type = parse_u32(v)?;
                    }
                } else if let Some(rest) = vl.strip_prefix("BLOCK").or_else(|| vl.strip_prefix("block")) {
                    if let Some((name, _)) = parse_quoted(rest) {
                        if name.eq_ignore_ascii_case("VarFileInfo") {
                            in_var = true;
                        } else if name.eq_ignore_ascii_case("StringFileInfo") {
                            in_var = false;
                        } else if !in_var && name.len() == 8 && name.chars().all(|c| c.is_ascii_hexdigit()) {
                            vi.string_table = name;
                        }
                    }
                } else if let Some(rest) = vl.strip_prefix("VALUE").or_else(|| vl.strip_prefix("value")) {
                    if let Some((key, after_key)) = parse_quoted(rest) {
                        let after_comma = after_key.trim_start().strip_prefix(',').unwrap_or(after_key).trim();
                        if in_var && key.eq_ignore_ascii_case("Translation") {
                            let nums: Vec<&str> = after_comma.split(',').collect();
                            if nums.len() >= 2 {
                                vi.translations.push((parse_u32(nums[0])? as u16, parse_u32(nums[1])? as u16));
                            }
                        } else if let Some((val, _)) = parse_quoted(after_comma) {
                            vi.strings.push((key, val));
                        }
                    }
                }
            }
            let data = vi.encode();
            push_res_entry(&mut res, 16, vi.id, &data, 0x0409, 0x0030);
        }
    }

    fs::write(out_res, res).map_err(|e| format!("write {}: {e}", out_res.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_comments_preserves_quoted_strings() {
        let src = "1 ICON \"a//b.ico\" // trailing\n/* block */ 1 24 \"app.manifest\"\n";
        let out = strip_comments(src);
        assert!(out.contains("\"a//b.ico\""));
        assert!(!out.contains("trailing"));
        assert!(!out.contains("block"));
        assert!(out.contains("1 24 \"app.manifest\""));
    }

    #[test]
    fn version_info_encodes_fixed_info_strings_and_translation() {
        let vi = VersionInfo {
            id: 1,
            file_ver: [0, 9, 1, 0],
            prod_ver: [0, 9, 1, 0],
            file_os: 0x4,
            file_type: 0x1,
            string_table: "040904B0".into(),
            strings: vec![
                ("ProductName".into(), "WinRust".into()),
                ("OriginalFilename".into(), "photoview.exe".into()),
            ],
            translations: vec![(0x0409, 1200)],
        };
        let bytes = vi.encode();
        let total = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
        assert_eq!(total, bytes.len());
        assert_eq!(u16::from_le_bytes([bytes[2], bytes[3]]), 52);
        assert!(bytes.windows(4).any(|w| w == 0xFEEF_04BDu32.to_le_bytes()));
    }

    #[test]
    fn compile_rc_file_writes_icon_manifest_and_version_entries() {
        let dir = env::temp_dir().join(format!("embed-res-pure-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut ico = vec![0u8, 0, 1, 0, 1, 0];
        let mut entry = [0u8; 16];
        entry[0] = 16;
        entry[1] = 16;
        entry[8..12].copy_from_slice(&4u32.to_le_bytes());
        entry[12..16].copy_from_slice(&22u32.to_le_bytes());
        ico.extend_from_slice(&entry);
        ico.extend_from_slice(&[1, 2, 3, 4]);
        fs::write(dir.join("app.ico"), &ico).unwrap();
        fs::write(dir.join("app.manifest"), b"<assembly/>").unwrap();
        fs::write(
            dir.join("app.rc"),
            "1 ICON \"app.ico\"\n1 24 \"app.manifest\"\n1 VERSIONINFO\nFILEVERSION 1,0,0,0\nPRODUCTVERSION 1,0,0,0\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"040904B0\"\nBEGIN\nVALUE \"ProductName\", \"Test\"\nEND\nEND\nBLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x0409, 1200\nEND\nEND\n",
        )
        .unwrap();
        let out = dir.join("app.res");
        compile_rc_file(&dir.join("app.rc"), &out).unwrap();
        let data = fs::read(&out).unwrap();
        assert!(data.len() > 64);
        assert_eq!(&data[0..8], &[0, 0, 0, 0, 32, 0, 0, 0]);
        let _ = fs::remove_dir_all(&dir);
    }
}
