//! Shared asynchronous media metadata reader (image/video resolution and video length) for Explorer InfoTips.

use crate::wm::WM_ITEM_TIP;
use smooth_explorer_common::t;
use std::{
    collections::HashMap,
    io::Read,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, PROPERTYKEY},
        Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory, WICDecodeMetadataCacheOnDemand},
        System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
        UI::Shell::{IShellItem2, SHCreateItemFromParsingName},
    },
    core::{GUID, HSTRING, PCWSTR},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::PostMessageW};

pub(crate) type Stamp = (u64, u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MediaMeta {
    pub(crate) dims: Option<(u32, u32)>,
    pub(crate) duration_secs: Option<u64>,
}

impl MediaMeta {
    pub(crate) fn is_empty(&self) -> bool {
        self.dims.is_none() && self.duration_secs.is_none()
    }
}

const MAX_CACHE: usize = 512;
const CLOUD_RECALL_ATTRS: u32 = 0x0044_0000; // FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
const VIDEO_EXTS: &[&str] = &["mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v", "mpg", "mpeg", "ts"];

const PKEY_IMAGE_HORIZONTAL_SIZE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x6444048f_4c8b_11d1_8b70_080036b11a03), pid: 3 };
const PKEY_IMAGE_VERTICAL_SIZE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x6444048f_4c8b_11d1_8b70_080036b11a03), pid: 4 };
const PKEY_PHOTO_ORIENTATION: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x14b81da1_0135_4d31_96d9_6cbfc9671a99), pid: 274 };
const PKEY_VIDEO_FRAME_WIDTH: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x64440491_4c8b_11d1_8b70_080036b11a03), pid: 3 };
const PKEY_VIDEO_FRAME_HEIGHT: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x64440491_4c8b_11d1_8b70_080036b11a03), pid: 4 };
const PKEY_VIDEO_ORIENTATION: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x64440491_4c8b_11d1_8b70_080036b11a03), pid: 99 };
const PKEY_MEDIA_DURATION: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x64440490_4c8b_11d1_8b70_080036b11a03), pid: 3 };

struct MetaJob {
    ticket: usize,
    seq: usize,
    list: usize,
    row: usize,
    path: PathBuf,
    stamp: Stamp,
}

#[derive(Default)]
struct MetaCache {
    entries: HashMap<PathBuf, (Stamp, Option<MediaMeta>)>,
}

impl MetaCache {
    fn get(&self, path: &Path, stamp: Stamp) -> Option<Option<MediaMeta>> {
        self.entries.get(path).filter(|(s, _)| *s == stamp).map(|(_, meta)| *meta)
    }

    fn insert(&mut self, path: PathBuf, stamp: Stamp, value: Option<MediaMeta>) {
        if self.entries.len() >= MAX_CACHE && !self.entries.contains_key(&path) {
            self.entries.clear();
        }
        self.entries.insert(path, (stamp, value));
    }
}

static LATEST: AtomicUsize = AtomicUsize::new(0);
static CACHE: OnceLock<Mutex<MetaCache>> = OnceLock::new();
static META_SLOT: OnceLock<Arc<(Mutex<Option<MetaJob>>, Condvar)>> = OnceLock::new();

fn cache() -> &'static Mutex<MetaCache> {
    CACHE.get_or_init(|| Mutex::new(MetaCache::default()))
}

fn should_probe(ticket: usize, latest: &AtomicUsize) -> bool {
    ticket == latest.load(Relaxed)
}

pub(crate) fn is_video(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| VIDEO_EXTS.iter().any(|ext| e.eq_ignore_ascii_case(ext)))
}

pub(crate) fn is_ico(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ico"))
}

pub(crate) fn is_media_with_dims(p: &Path) -> bool {
    crate::is_pic(p) || is_ico(p) || is_video(p)
}

pub(crate) fn resolution_label() -> &'static str {
    t!("Разрешение", "Resolution", ar: "الدقة", ja: "解像度", pt: "Resolução", zh: "分辨率", es: "Resolución", de: "Auflösung", fr: "Résolution", tr: "Çözünürlük", tw: "解析度", ko: "해상도", uk: "Роздільна здатність", pl: "Rozdzielczość")
}

pub(crate) fn duration_label() -> &'static str {
    t!("Длительность", "Length", ar: "الطول", ja: "長さ", pt: "Duração", zh: "时长", es: "Duración", de: "Länge", fr: "Durée", tr: "Uzunluk", tw: "長度", ko: "길이", uk: "Тривалість", pl: "Długość")
}

pub(crate) fn format_resolution(w: u32, h: u32) -> String {
    format!("{w} × {h}")
}

pub(crate) fn format_duration(secs: u64) -> String {
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60) } else { format!("{:02}:{:02}", secs / 60, secs % 60) }
}

pub(crate) fn get_cached(path: &Path, stamp: Stamp) -> Option<Option<MediaMeta>> {
    cache().lock().unwrap_or_else(|e| e.into_inner()).get(path, stamp)
}

pub(crate) fn cancel() {
    LATEST.fetch_add(1, Relaxed);
    if let Some(shared) = META_SLOT.get() {
        *shared.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub(crate) fn request(seq: usize, list: HWND, row: usize, path: PathBuf, stamp: Stamp) {
    let ticket = LATEST.fetch_add(1, Relaxed).wrapping_add(1);
    if list.is_null() {
        return;
    }
    let job = MetaJob { ticket, seq, list: list as usize, row, path, stamp };
    let shared = META_SLOT.get_or_init(|| {
        let shared = Arc::new((Mutex::new(None::<MetaJob>), Condvar::new()));
        let worker = Arc::clone(&shared);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let (lock, cvar) = &*worker;
            loop {
                let job = {
                    let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while slot.is_none() {
                        slot = cvar.wait(slot).unwrap_or_else(|e| e.into_inner());
                    }
                    slot.take()
                };
                let Some(job) = job else { continue };
                if !should_probe(job.ticket, &LATEST) {
                    continue;
                }
                let result = probe_sync(&job.path);
                cache().lock().unwrap_or_else(|e| e.into_inner()).insert(job.path, job.stamp, result);
                if should_probe(job.ticket, &LATEST) && result.is_some() && job.list != 0 {
                    unsafe {
                        PostMessageW(job.list as HWND, WM_ITEM_TIP, job.seq, job.row as isize);
                    }
                }
            }
        });
        shared
    });
    *shared.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(job);
    shared.1.notify_one();
}

fn duration_ticks_to_secs(ticks: u64) -> Option<u64> {
    if ticks == 0 { None } else { Some((ticks.saturating_add(5_000_000) / 10_000_000).max(1)) }
}

fn apply_exif_orientation((w, h): (u32, u32), orient: Option<u32>) -> (u32, u32) {
    if matches!(orient, Some(5..=8)) { (h, w) } else { (w, h) }
}

fn apply_video_orientation((w, h): (u32, u32), orient: Option<u32>) -> (u32, u32) {
    if matches!(orient, Some(90 | 270)) { (h, w) } else { (w, h) }
}

fn is_local_file(path: &Path) -> bool {
    crate::exact::metadata(path).is_ok_and(|m| m.is_file() && m.file_attributes() & CLOUD_RECALL_ATTRS == 0)
}

fn wide_norm_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().map(|u| if u == u16::from(b'/') { u16::from(b'\\') } else { u }).chain([0]).collect()
}

fn open_shell_item2(path: &Path) -> Option<IShellItem2> {
    if crate::exact::beyond_shell(path) {
        return None;
    }
    let wide = wide_norm_path(path);
    unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(PCWSTR(wide.as_ptr()), None).ok() }
}

fn shell_u32(it: &IShellItem2, key: &PROPERTYKEY) -> Option<u32> {
    unsafe { it.GetUInt32(key).ok() }
}

fn shell_u64(it: &IShellItem2, key: &PROPERTYKEY) -> Option<u64> {
    unsafe { it.GetUInt64(key).ok() }
}

/// Width and height of the largest image in an ICO header; an entry stores 0 for 256.
fn ico_dims(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 6 || data[0] != 0 || data[1] != 0 || data[2] != 1 || data[3] != 0 {
        return None;
    }
    let n = usize::from(u16::from_le_bytes([data[4], data[5]]));
    let mut best: Option<(u32, u32)> = None;
    for i in 0..n {
        let o = 6 + i * 16;
        let Some(e) = data.get(o..o + 16) else { break };
        let (w, h) = (if e[0] == 0 { 256 } else { u32::from(e[0]) }, if e[1] == 0 { 256 } else { u32::from(e[1]) });
        if best.is_none_or(|(bw, bh)| w * h > bw * bh) {
            best = Some((w, h));
        }
    }
    best
}

fn ico_file_dims(path: &Path) -> Option<(u32, u32)> {
    let mut head = [0u8; 6];
    let mut f = crate::exact::File::open(path).ok()?;
    f.read_exact(&mut head).ok()?;
    let n = usize::from(u16::from_le_bytes([head[4], head[5]])).min(256);
    let mut buf = vec![0u8; 6 + n * 16];
    buf[..6].copy_from_slice(&head);
    let mut got = 6;
    while got < buf.len() {
        let k = f.read(&mut buf[got..]).ok()?;
        if k == 0 {
            break;
        }
        got += k;
    }
    buf.truncate(got);
    ico_dims(&buf)
}

fn wic_dims(path: &Path) -> Option<(u32, u32)> {
    let exact = crate::exact::exact(path);
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let dec = f.CreateDecoderFromFilename(&HSTRING::from(exact.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        (w > 0 && h > 0).then_some((w, h))
    }
}

fn probe_video(path: &Path) -> Option<MediaMeta> {
    let it2 = open_shell_item2(path)?;
    let dims = match (shell_u32(&it2, &PKEY_VIDEO_FRAME_WIDTH), shell_u32(&it2, &PKEY_VIDEO_FRAME_HEIGHT)) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some(apply_video_orientation((w, h), shell_u32(&it2, &PKEY_VIDEO_ORIENTATION))),
        _ => None,
    };
    let duration_secs = shell_u64(&it2, &PKEY_MEDIA_DURATION).and_then(duration_ticks_to_secs);
    let meta = MediaMeta { dims, duration_secs };
    (!meta.is_empty()).then_some(meta)
}

fn probe_ico(path: &Path) -> Option<MediaMeta> {
    ico_file_dims(path).or_else(|| wic_dims(path)).map(|dims| MediaMeta { dims: Some(dims), duration_secs: None })
}

fn probe_picture(path: &Path) -> Option<MediaMeta> {
    if let Some(raw) = wic_dims(path) {
        let orient = open_shell_item2(path).and_then(|it2| shell_u32(&it2, &PKEY_PHOTO_ORIENTATION));
        return Some(MediaMeta { dims: Some(apply_exif_orientation(raw, orient)), duration_secs: None });
    }
    let it2 = open_shell_item2(path)?;
    let (w, h) = (shell_u32(&it2, &PKEY_IMAGE_HORIZONTAL_SIZE)?, shell_u32(&it2, &PKEY_IMAGE_VERTICAL_SIZE)?);
    (w > 0 && h > 0).then_some(MediaMeta { dims: Some((w, h)), duration_secs: None })
}

fn probe_sync(path: &Path) -> Option<MediaMeta> {
    if !is_local_file(path) {
        return None;
    }
    if is_video(path) {
        probe_video(path)
    } else if is_ico(path) {
        probe_ico(path)
    } else if crate::is_pic(path) {
        probe_picture(path)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ico(entries: &[(u8, u8)]) -> Vec<u8> {
        let mut data = vec![0, 0, 1, 0];
        data.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for &(w, h) in entries {
            let mut entry = [0u8; 16];
            entry[0] = w;
            entry[1] = h;
            data.extend_from_slice(&entry);
        }
        data
    }

    #[test]
    fn media_extensions_match_case_insensitively() {
        for ext in ["mp4", "MKV", "Avi", "MOV", "wmv", "WEBM", "m4v", "mpg", "MPEG", "ts"] {
            let p = PathBuf::from(format!("clip.{ext}"));
            assert!(is_video(&p), "{ext}");
            assert!(!is_ico(&p), "{ext}");
            assert!(is_media_with_dims(&p), "{ext}");
        }
        assert!(is_ico(Path::new("app.ico")) && is_ico(Path::new("APP.ICO")));
        assert!(is_media_with_dims(Path::new("app.ICO")));
        for img in ["a.jpg", "b.PNG", "c.webp", "d.HEIC", "e.avif"] {
            let p = Path::new(img);
            assert!(!is_video(p) && !is_ico(p) && is_media_with_dims(p), "{img}");
        }
        for other in ["readme.txt", "doc.pdf", "song.mp3", "mp4", ".mp4", "ico"] {
            let p = Path::new(other);
            assert!(!is_video(p) && !is_ico(p) && !is_media_with_dims(p), "{other}");
        }
    }

    #[test]
    fn formatting_and_duration_ticks_round_cleanly() {
        assert_eq!(format_resolution(1920, 1080), "1920 × 1080");
        assert_eq!(format_resolution(256, 256), "256 × 256");
        assert_eq!(format_duration(0), "00:00");
        assert_eq!(format_duration(18), "00:18");
        assert_eq!(format_duration(65), "01:05");
        assert_eq!(format_duration(3599), "59:59");
        assert_eq!(format_duration(3600), "1:00:00");
        assert_eq!(format_duration(3661), "1:01:01");
        assert_eq!(duration_ticks_to_secs(0), None);
        assert_eq!(duration_ticks_to_secs(4_000_000), Some(1));
        assert_eq!(duration_ticks_to_secs(5_000_000), Some(1));
        assert_eq!(duration_ticks_to_secs(184_000_000), Some(18));
        assert_eq!(duration_ticks_to_secs(185_000_000), Some(19));
        assert!(duration_ticks_to_secs(u64::MAX).is_some());
        assert!(MediaMeta { dims: None, duration_secs: None }.is_empty());
        assert!(!MediaMeta { dims: Some((1, 1)), duration_secs: None }.is_empty());
        assert!(!MediaMeta { dims: None, duration_secs: Some(5) }.is_empty());
        assert_eq!(resolution_label(), "Разрешение");
        assert_eq!(duration_label(), "Длительность");
    }

    #[test]
    fn orientation_helpers_swap_only_quarter_turns() {
        assert_eq!(apply_exif_orientation((1920, 1080), None), (1920, 1080));
        for orient in 1..=4 {
            assert_eq!(apply_exif_orientation((1920, 1080), Some(orient)), (1920, 1080));
        }
        for orient in 5..=8 {
            assert_eq!(apply_exif_orientation((1920, 1080), Some(orient)), (1080, 1920));
        }
        assert_eq!(apply_video_orientation((1920, 1080), None), (1920, 1080));
        assert_eq!(apply_video_orientation((1920, 1080), Some(0)), (1920, 1080));
        assert_eq!(apply_video_orientation((1920, 1080), Some(180)), (1920, 1080));
        assert_eq!(apply_video_orientation((1920, 1080), Some(90)), (1080, 1920));
        assert_eq!(apply_video_orientation((1920, 1080), Some(270)), (1080, 1920));
    }

    #[test]
    fn ico_dims_picks_largest_frame_and_maps_zero_to_256() {
        assert_eq!(ico_dims(&[]), None);
        assert_eq!(ico_dims(&[0, 0, 2, 0, 1, 0]), None);
        assert_eq!(ico_dims(&make_ico(&[])), None);
        assert_eq!(ico_dims(&make_ico(&[(16, 16), (64, 48), (32, 32)])), Some((64, 48)));
        assert_eq!(ico_dims(&make_ico(&[(16, 16), (0, 0), (128, 128)])), Some((256, 256)));
        assert_eq!(ico_dims(&make_ico(&[(0, 48)])), Some((256, 48)));
    }

    #[test]
    fn cache_handles_hits_misses_stamp_invalidation_and_bounded_eviction() {
        let mut cache = MetaCache::default();
        let path = PathBuf::from(r"C:\media\photo.jpg");
        let meta = MediaMeta { dims: Some((4000, 3000)), duration_secs: None };
        assert_eq!(cache.get(&path, (100, 200)), None);

        cache.insert(path.clone(), (100, 200), Some(meta));
        assert_eq!(cache.get(&path, (100, 200)), Some(Some(meta)));
        assert_eq!(cache.get(&path, (101, 200)), None);
        assert_eq!(cache.get(&path, (100, 201)), None);

        let missing = PathBuf::from(r"C:\media\broken.mp4");
        cache.insert(missing.clone(), (50, 60), None);
        assert_eq!(cache.get(&missing, (50, 60)), Some(None));

        let mut bounded = MetaCache::default();
        for i in 0..MAX_CACHE {
            bounded.insert(PathBuf::from(format!(r"C:\media\f{i}.png")), (i as u64, 1), Some(meta));
        }
        assert_eq!(bounded.entries.len(), MAX_CACHE);
        bounded.insert(PathBuf::from(r"C:\media\f0.png"), (0, 2), Some(meta));
        assert_eq!(bounded.entries.len(), MAX_CACHE);
        let overflow = PathBuf::from(r"C:\media\overflow.png");
        bounded.insert(overflow.clone(), (999, 1), Some(meta));
        assert_eq!(bounded.entries.len(), 1);
        assert_eq!(bounded.get(&overflow, (999, 1)), Some(Some(meta)));
        assert_eq!(bounded.get(Path::new(r"C:\media\f0.png"), (0, 2)), None);
    }

    #[test]
    fn stale_tickets_and_cancel_skip_old_requests() {
        let latest = AtomicUsize::new(5);
        assert!(should_probe(5, &latest));
        assert!(!should_probe(4, &latest));
        latest.fetch_add(1, Relaxed);
        assert!(!should_probe(5, &latest));
        assert!(should_probe(6, &latest));

        let before = LATEST.load(Relaxed);
        cancel();
        assert!(!should_probe(before, &LATEST));
    }
}
