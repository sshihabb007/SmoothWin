// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::ask;

const LIST: char = '\u{2}';
pub const NAMED: &str = "\u{2}named";
pub const NAMED_ALL: &str = "\u{2}named all";
pub const NAMED_MAX: usize = 10_000;

fn folder_request(folder: &str, text: &str) -> String {
    format!("{LIST}{folder}{LIST}{LIST}{text}")
}

fn named(reply: &str) -> Option<(Vec<String>, bool)> {
    let (first, paths) = reply.split_once('\n')?;
    (first == NAMED || first == NAMED_ALL).then(|| (paths.lines().map(String::from).collect(), first == NAMED_ALL))
}

pub fn names_in(folder: &str, text: &str) -> Option<(Vec<String>, bool)> {
    if text.is_empty() || text.contains(['\n', LIST]) || folder.contains(['\n', LIST]) {
        return None;
    }
    let request = folder_request(folder, &text.to_lowercase());
    if request.len() > super::REQUEST_MAX {
        return None;
    }
    named(&ask(folder.chars().next()?.to_ascii_uppercase(), &request)?.ok()?)
}

#[cfg(test)]
#[test]
fn only_a_reply_to_this_request_counts() {
    assert_eq!(folder_request(r"C:\a b", "x y"), "\u{2}C:\\a b\u{2}\u{2}x y");
    assert_eq!(named("\u{2}named\nC:\\a\nC:\\b"), Some((vec!["C:\\a".into(), "C:\\b".into()], false)));
    assert_eq!(named("\u{2}named all\nC:\\a"), Some((vec!["C:\\a".into()], true)));
    assert_eq!(named("\u{2}ok\n"), None);
}
