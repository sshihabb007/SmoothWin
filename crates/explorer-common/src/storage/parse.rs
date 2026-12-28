// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::mem::size_of;
use windows_sys::Win32::{
    Storage::FileSystem::{BusTypeAta, BusTypeFileBackedVirtual, BusTypeNvme, BusTypeRAID, BusTypeSCM, BusTypeSata, BusTypeScsi, BusTypeUsb, BusTypeVirtual},
    System::Ioctl::{DISK_EXTENT, VOLUME_DISK_EXTENTS},
};

pub(super) const MAX_EXTENTS: usize = 256;
pub(super) const BUS_SCSI: i32 = BusTypeScsi;
pub(super) const BUS_ATA: i32 = BusTypeAta;
pub(super) const BUS_USB: i32 = BusTypeUsb;
pub(super) const BUS_RAID: i32 = BusTypeRAID;
pub(super) const BUS_SATA: i32 = BusTypeSata;
pub(super) const BUS_VIRTUAL: i32 = BusTypeVirtual;
pub(super) const BUS_FILE_BACKED_VIRTUAL: i32 = BusTypeFileBackedVirtual;
pub(super) const BUS_NVME: i32 = BusTypeNvme;
pub(super) const BUS_SCM: i32 = BusTypeSCM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Nvme,
    Ssd,
    Hdd,
    UnknownConservative,
}

impl MediaKind {
    pub fn recommended_workers(self, cpus: usize) -> usize {
        match self {
            Self::Hdd => 1,
            Self::UnknownConservative => cpus.clamp(1, 2),
            Self::Ssd | Self::Nvme => cpus.clamp(1, 8),
        }
    }

    pub fn conservative(self, other: Self) -> Self {
        let rank = |k| match k {
            Self::Nvme => 0,
            Self::Ssd => 1,
            Self::UnknownConservative => 2,
            Self::Hdd => 3,
        };
        if rank(self) >= rank(other) { self } else { other }
    }

    pub fn is_hdd(self) -> bool {
        self == Self::Hdd
    }

    pub fn is_ssd(self) -> bool {
        matches!(self, Self::Ssd | Self::Nvme)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhysicalDiskProfile {
    pub disk_number: Option<u32>,
    pub media: MediaKind,
    pub bus_type: Option<i32>,
    pub model: Option<String>,
    pub bytes_per_physical_sector: Option<u32>,
    pub max_transfer_length: Option<u32>,
}

impl PhysicalDiskProfile {
    pub fn unknown(disk_number: Option<u32>) -> Self {
        Self { disk_number, media: MediaKind::UnknownConservative, bus_type: None, model: None, bytes_per_physical_sector: None, max_transfer_length: None }
    }

    pub fn recommended_workers(&self, cpus: usize) -> usize {
        self.media.recommended_workers(cpus)
    }
}

pub(super) fn u32_at(buf: &[u8], off: usize) -> Option<u32> {
    buf.get(off..off + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn ascii_field(buf: &[u8], off: u32) -> Option<String> {
    let off = off as usize;
    if off == 0 || off >= buf.len() {
        return None;
    }
    let raw = &buf[off..];
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let s: String = raw[..end].iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { ' ' }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

pub fn parse_device_descriptor(buf: &[u8]) -> Option<(Option<String>, i32)> {
    let bus = u32_at(buf, 28)? as i32;
    let product = ascii_field(buf, u32_at(buf, 16)?);
    let vendor = ascii_field(buf, u32_at(buf, 12)?).filter(|v| {
        let lv = v.to_ascii_lowercase();
        !matches!(lv.as_str(), "ata" | "nvme" | "scsi") && !product.as_ref().is_some_and(|p| p.to_ascii_lowercase().contains(&lv))
    });
    let model = match (vendor, product) {
        (Some(v), Some(p)) => Some(format!("{v} {p}")),
        (v, p) => v.or(p),
    };
    Some((model, bus))
}

pub fn parse_bool_descriptor(buf: &[u8]) -> Option<bool> {
    buf.get(8).map(|&b| b != 0)
}

pub fn parse_alignment_descriptor(buf: &[u8]) -> Option<u32> {
    u32_at(buf, 20).filter(|&v| v > 0)
}

pub fn parse_adapter_descriptor(buf: &[u8]) -> Option<u32> {
    u32_at(buf, 8).filter(|&v| v > 0)
}

pub fn parse_disk_extents(buf: &[u8]) -> Option<Vec<u32>> {
    const EXTENTS_OFF: usize = std::mem::offset_of!(VOLUME_DISK_EXTENTS, Extents);
    const EXTENT_SIZE: usize = size_of::<DISK_EXTENT>();
    let count = u32_at(buf, 0)? as usize;
    let capped = count.min(MAX_EXTENTS);
    let mut out = Vec::with_capacity(capped);
    for i in 0..capped {
        let off = EXTENTS_OFF.checked_add(i.checked_mul(EXTENT_SIZE)?)?;
        if off + EXTENT_SIZE > buf.len() {
            break;
        }
        let disk = u32_at(buf, off)?;
        if !out.contains(&disk) {
            out.push(disk);
        }
    }
    (!out.is_empty()).then_some(out)
}

pub fn classify_media(bus_type: Option<i32>, seek_penalty: Option<bool>, trim: Option<bool>) -> MediaKind {
    if matches!(bus_type, Some(BUS_NVME | BUS_SCM)) {
        return MediaKind::Nvme;
    }
    if seek_penalty == Some(true) {
        return MediaKind::Hdd;
    }
    if matches!(bus_type, Some(BUS_VIRTUAL | BUS_FILE_BACKED_VIRTUAL)) {
        return MediaKind::UnknownConservative;
    }
    if seek_penalty == Some(false) || trim == Some(true) {
        return MediaKind::Ssd;
    }
    MediaKind::UnknownConservative
}

pub fn bus_name(bus_type: i32) -> &'static str {
    match bus_type {
        BUS_NVME => "NVMe",
        BUS_SATA => "SATA",
        BUS_USB => "USB",
        BUS_RAID => "RAID",
        BUS_ATA => "ATA",
        BUS_SCSI => "SCSI",
        BUS_SCM => "SCM",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_media_cascade() {
        assert_eq!(classify_media(Some(BUS_NVME), None, None), MediaKind::Nvme);
        assert_eq!(classify_media(Some(BUS_SATA), Some(true), Some(true)), MediaKind::Hdd);
        assert_eq!(classify_media(Some(BUS_SATA), Some(false), None), MediaKind::Ssd);
        assert_eq!(classify_media(Some(BUS_FILE_BACKED_VIRTUAL), Some(false), Some(true)), MediaKind::UnknownConservative);
        assert_eq!(classify_media(Some(BUS_USB), None, None), MediaKind::UnknownConservative);
        assert_eq!(bus_name(BUS_NVME), "NVMe");
    }
}
