use super::draw::{HEAD, Ui};
use super::layout::{WIN_H, WIN_W};
use super::paint::paint_scene;
use super::{Modal, UiState};
use crate::features::{InstallSnapshot, default_data_dir, default_install_dir};
use crate::i18n::{self, Lang};
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::{null_mut, slice_from_raw_parts};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, WICBitmapEncoderNoCache};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::core::HSTRING;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC, DeleteObject, FillRect, GdiFlush, SelectObject,
};
use windows_sys::Win32::Graphics::GdiPlus::{GdipCreateFromHDC, GdipDeleteGraphics, GdipSetSmoothingMode, GdiplusShutdown, GdiplusStartup, GdiplusStartupInput, GpGraphics, SmoothingModeAntiAlias};

pub fn render_preview(out: &Path, preview_modal: bool, lang: Option<&str>) -> Result<(), String> {
    if let Some(code) = lang {
        if !i18n::set_code(code) {
            return Err(format!("unknown language code: {code}"));
        }
    } else {
        i18n::set(Lang::En);
    }

    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }

    let snap = InstallSnapshot::fresh(default_install_dir(), default_data_dir());
    let mut state = UiState::new(snap);
    state.preview_mode = true;
    if preview_modal {
        state.modal = Modal::SetupOptions;
    }

    let w = WIN_W.round() as i32;
    let h = WIN_H.round() as i32;
    let pixels = render_to_bgra(&state, w, h)?;
    save_bgra_png(out, w as u32, h as u32, &pixels)
}

fn render_to_bgra(state: &UiState, w: i32, h: i32) -> Result<Vec<u8>, String> {
    unsafe {
        let mut token = 0usize;
        let mut input: GdiplusStartupInput = zeroed();
        input.GdiplusVersion = 1;
        if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
            return Err("GdiplusStartup failed".into());
        }

        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            GdiplusShutdown(token);
            return Err("CreateCompatibleDC failed".into());
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() },
            ..zeroed()
        };
        let mut bits = null_mut();
        let dib = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(dc);
            GdiplusShutdown(token);
            return Err("CreateDIBSection failed".into());
        }

        let old = SelectObject(dc, dib);
        let rc = RECT { left: 0, top: 0, right: w, bottom: h };
        let bg = CreateSolidBrush(HEAD);
        FillRect(dc, &rc, bg);
        DeleteObject(bg);

        let mut g = null_mut::<GpGraphics>();
        GdipCreateFromHDC(dc, &mut g);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        let ui = Ui { dc, g, s: 1.0 };
        paint_scene(&ui, state, w as f32);
        GdipDeleteGraphics(g);
        GdiFlush();

        let byte_len = (w as usize) * (h as usize) * 4;
        let mut out = (&*slice_from_raw_parts(bits as *const u8, byte_len)).to_vec();
        for px in out.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }

        SelectObject(dc, old);
        DeleteObject(dib);
        DeleteDC(dc);
        GdiplusShutdown(token);
        Ok(out)
    }
}

fn save_bgra_png(path: &Path, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let res = (|| -> windows::core::Result<()> {
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let bmp = factory.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGRA, w * 4, bgra)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
            let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
            frame.Initialize(None)?;
            frame.SetSize(w, h)?;
            let mut fmt = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut fmt)?;
            frame.WriteSource(&bmp, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()
        })();
        if com_ok {
            CoUninitialize();
        }
        res.map_err(|e| format!("WIC PNG save failed for {}: {e}", path.display()))
    }
}
