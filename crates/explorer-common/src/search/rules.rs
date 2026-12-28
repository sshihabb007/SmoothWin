// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::{REQUEST_MAX, is_wildcard, sort_paths, wildcard_match};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Exclude {
    pub drive: Option<char>,
    pub parts: Vec<String>,
}

impl Exclude {
    pub fn hides(&self, drive: char, comps: &[&str]) -> bool {
        match self.drive {
            Some(d) => d == drive.to_ascii_uppercase() && comps.len() >= self.parts.len() && comps.iter().zip(&self.parts).all(|(c, p)| same_name(c, p)),
            None => comps.windows(self.parts.len()).any(|w| w.iter().zip(&self.parts).all(|(c, p)| same_name(c, p))),
        }
    }

    pub fn may_end_at(&self, name: &str) -> bool {
        self.parts.last().is_none_or(|p| same_name(name, p))
    }

    pub fn hides_drive(&self, d: char) -> bool {
        self.drive == Some(d.to_ascii_uppercase()) && self.parts.is_empty()
    }

    fn line(&self) -> String {
        let rest = self.parts.join("\\");
        self.drive.map_or_else(|| format!("\\{rest}"), |d| format!("{d}:\\{rest}"))
    }
}

fn same_name(name: &str, lower: &str) -> bool {
    name.eq_ignore_ascii_case(lower) || (!name.is_ascii() && lower_eq(name, lower))
}

fn lower_eq(name: &str, lower: &str) -> bool {
    if name.contains('\u{3a3}') {
        return name.to_lowercase() == lower;
    }
    name.chars().flat_map(char::to_lowercase).eq(lower.chars())
}

pub fn parse_excludes(text: &str) -> Vec<Exclude> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let l = l.trim().replace('/', "\\");
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let b = l.as_bytes();
            let (drive, rest) = if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' { (Some(b[0].to_ascii_uppercase() as char), &l[2..]) } else { (None, &l[..]) };
            let parts: Vec<String> = rest.split('\\').map(str::trim).filter(|p| !p.is_empty()).map(str::to_lowercase).collect();
            (drive.is_some() || !parts.is_empty()).then_some(Exclude { drive, parts })
        })
        .collect()
}

pub fn exclude_file() -> Option<PathBuf> {
    Some(crate::theme::explorer_dir().join("search-exclude.txt"))
}

pub fn excludes() -> Vec<Exclude> {
    exclude_file().and_then(|f| fs::read_to_string(f).ok()).map_or_else(Vec::new, |t| parse_excludes(&t))
}

pub fn hidden(rules: &[Exclude], path: &str) -> bool {
    if rules.is_empty() {
        return false;
    }
    let mut it = path.split('\\');
    let Some(d) = it.next().and_then(|r| r.strip_suffix(':')).filter(|r| r.len() == 1).and_then(|r| r.chars().next()) else {
        return false;
    };
    if rules.iter().all(|r| r.drive.is_none() && r.parts.len() == 1) {
        return it.filter(|c| !c.is_empty()).any(|c| {
            let ascii = c.is_ascii();
            let mut lower = None;
            rules.iter().any(|r| {
                let name = r.parts[0].as_str();
                c.eq_ignore_ascii_case(name) || (!ascii && lower.get_or_insert_with(|| c.to_lowercase()).as_str() == name)
            })
        });
    }
    let comps: Vec<&str> = it.filter(|c| !c.is_empty()).collect();
    rules.iter().any(|r| r.hides(d, &comps))
}

pub fn request(q: &str, rules: &[&Exclude]) -> String {
    let mut out = q.lines().next().unwrap_or("").to_string();
    for r in rules {
        let l = r.line();
        if out.len() + 1 + l.len() > REQUEST_MAX {
            break;
        }
        out.push('\n');
        out.push_str(&l);
    }
    out
}

pub fn pins_file() -> Option<PathBuf> {
    Some(crate::theme::explorer_dir().join("search-pins.txt"))
}

pub fn pins() -> Vec<String> {
    pins_file().and_then(|f| fs::read_to_string(f).ok()).map_or_else(Vec::new, |s| parse_pins(&s))
}

fn parse_pins(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

pub fn is_pinned(pins: &[String], path: &str) -> bool {
    pins.iter().any(|x| x.eq_ignore_ascii_case(path))
}

pub fn toggle_pin(path: &str) -> io::Result<bool> {
    let f = pins_file().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no explorer dir"))?;
    toggle_pin_at(&f, path)
}

fn toggle_pin_at(f: &Path, path: &str) -> io::Result<bool> {
    let mut v = parse_pins(&crate::style::read_or_missing(f)?);
    let now = match v.iter().position(|x| x.eq_ignore_ascii_case(path)) {
        Some(i) => {
            v.remove(i);
            false
        }
        None => {
            v.push(path.to_string());
            true
        }
    };
    crate::style::write_atomic_bytes(f, v.join("\n").as_bytes())?;
    Ok(now)
}

pub fn pin_first(paths: &mut Vec<String>, q: &str, pins: &[String], exists: impl Fn(&str) -> bool) -> usize {
    let terms: Vec<String> = q.split_whitespace().map(|t| t.to_lowercase()).collect();
    if terms.is_empty() || pins.is_empty() {
        return 0;
    }
    let mut front: Vec<String> = vec![];
    for pin in pins {
        let l = pin.to_lowercase();
        let file = l.rsplit('\\').next().unwrap_or(&l);
        if !terms.iter().all(|t| if is_wildcard(t) { wildcard_match(file, t) } else { file.contains(t.as_str()) }) || front.iter().any(|f| f.eq_ignore_ascii_case(pin)) {
            continue;
        }
        match paths.iter().position(|p| p.eq_ignore_ascii_case(pin)) {
            Some(i) => front.push(paths.remove(i)),
            None if exists(pin) => front.push(pin.clone()),
            None => {}
        }
    }
    sort_paths(&mut front, q);
    let n = front.len();
    front.append(paths);
    *paths = front;
    n
}
