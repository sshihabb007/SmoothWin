// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::{ptr::null_mut, thread::sleep, time::Duration};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG};

pub fn next(m: &mut MSG) -> bool {
    wait(|| unsafe { GetMessageW(m, null_mut(), 0, 0) }, || sleep(Duration::from_millis(10)))
}

fn wait(mut get: impl FnMut() -> i32, mut pause: impl FnMut()) -> bool {
    for _ in 0..1000 {
        match get() {
            0 => return false,
            -1 => pause(),
            _ => return true,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_is_not_the_end_but_endless_errors_are() {
        let run = |answers: &[i32]| {
            let (mut i, mut pauses) = (0, 0);
            let more = wait(
                || {
                    i += 1;
                    answers[(i - 1).min(answers.len() - 1)]
                },
                || pauses += 1,
            );
            (more, pauses)
        };
        assert_eq!(run(&[1]), (true, 0));
        assert_eq!(run(&[0]), (false, 0));
        assert_eq!(run(&[-1, 1]), (true, 1));
        assert_eq!(run(&[-1, 0]), (false, 1));
        assert_eq!(run(&[-1]), (false, 1000));
    }
}
