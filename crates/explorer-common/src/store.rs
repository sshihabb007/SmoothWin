// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
pub fn sha256_read(r: &mut impl std::io::Read, mut go_on: impl FnMut(u64) -> bool) -> std::io::Result<Option<String>> {
    use sha2::{Digest, Sha256};
    let (mut sha, mut buf, mut read) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
        read += n as u64;
        if !go_on(read) {
            return Ok(None);
        }
    }
    Ok(Some(sha.finalize().iter().map(|x| format!("{x:02x}")).collect()))
}

#[cfg(test)]
#[test]
fn hashes_stream_and_stops_when_cancelled() {
    let mut r = std::io::Cursor::new(b"abc".as_slice());
    assert_eq!(sha256_read(&mut r, |_| true).unwrap().as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    let mut r2 = std::io::Cursor::new(b"abc".as_slice());
    assert_eq!(sha256_read(&mut r2, |_| false).unwrap(), None);
}
