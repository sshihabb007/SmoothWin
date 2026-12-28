// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    thread,
};

pub fn drive_replies(drives: &[char], query: impl Fn(char) -> Option<String> + Sync) -> Vec<String> {
    if drives.len() <= 1 {
        return drives.iter().copied().filter_map(query).collect();
    }
    let next = AtomicUsize::new(0);
    let replies: Vec<_> = drives.iter().map(|_| OnceLock::new()).collect();
    let worker = || loop {
        let i = next.fetch_add(1, Relaxed);
        let Some(&d) = drives.get(i) else { break };
        if let Some(reply) = query(d) {
            let _ = replies[i].set(reply);
        }
    };
    thread::scope(|scope| {
        for _ in 1..drives.len().min(3) {
            if thread::Builder::new().spawn_scoped(scope, worker).is_err() {
                break;
            }
        }
        worker();
    });
    replies.into_iter().filter_map(OnceLock::into_inner).collect()
}
