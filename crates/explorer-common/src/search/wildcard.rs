// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
pub fn is_wildcard(term: &str) -> bool {
    term.strip_prefix('*').unwrap_or(term).contains(['*', '?']) && term.contains(|c| c != '*')
}

pub fn wildcard_match(name: &str, term: &str) -> bool {
    if name.is_ascii() { covers(name.bytes().map(|b| b.to_ascii_lowercase() as char), term) } else { covers(name.to_lowercase().chars(), term) }
}

fn covers(mut name: impl Iterator<Item = char> + Clone, term: &str) -> bool {
    let mut term = term.chars();
    let mut star = None;
    loop {
        let here = name.clone();
        match (term.next(), name.next()) {
            (Some('*'), _) => {
                name = here;
                star = Some((name.clone(), term.clone()));
            }
            (Some(t), Some(n)) if t == '?' || t == n => {}
            (None, None) => return true,
            (_, None) => return false,
            _ => {
                let Some((from, after)) = &mut star else { return false };
                from.next();
                (name, term) = (from.clone(), after.clone());
            }
        }
    }
}

pub fn rank_text(term: &str) -> &str {
    if is_wildcard(term) { term.split(['*', '?']).find(|p| !p.is_empty()).unwrap_or("") } else { term }
}
