//! Shell integration through COM (windows crate): file operations, context menu, drag and drop.

use std::ffi::c_void;
use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Ole::*},
        UI::Shell::*,
    },
    core::*,
};

mod bg_menu;
mod clip;
mod copy_sink;
mod drop;
mod drop_async;
mod drop_util;
#[allow(clippy::duplicate_mod)]
mod fileop;
mod later;
#[allow(clippy::duplicate_mod)]
mod menu;
#[allow(clippy::duplicate_mod)]
mod menu_util;
mod ole_pump;
mod pad;
mod portable;
mod rename_sink;
mod tab_drop;

use portable::name_of;
pub use portable::{PORTABLE, PortableDevice, PortablePidl, enter_portable, is_portable, marshal_portable, open_portable, paste_target, portable_device_list, portable_properties, portable_rows};

pub use fileop::{copy_as, delete_permanent, delete_recycle, move_as, paste_items, rename};
#[cfg(test)]
pub use fileop::{fileop, test_provider_conflicts};
pub(crate) use fileop::{tracked_copy_as, tracked_fileop};

pub use clip::{can_paste, can_paste_link, clip_clear, clip_get, clip_set, clip_text, clip_text_get, data_object_for, has_files, image, start_thumbs, when_free};
pub use later::{image_so_far, picture_path};
pub use pad::pad_group;

pub use menu_util::{MenuChoice, menu_msg};
pub(crate) use menu_util::{keep_on_screen, top_windows};

pub use bg_menu::show_folder_bg;
#[cfg(test)]
pub use menu::menu_dump;
pub use menu::{is_busy, show};

pub use drop::register_drop;
pub use drop_async::end_async_drop;
pub use drop_util::{create_shortcut, drag, write_shortcut};
pub use tab_drop::register_tab_drop;

#[derive(Clone, Copy)]
pub enum Op {
    Copy,
    Move,
    #[cfg_attr(not(test), allow(dead_code))]
    Erase,
} // Erase: for good, the shell asks first

/// The three outcomes a Shell file operation can have. Cancelling one of its confirmation boxes can still
/// return S_OK from PerformOperations; GetAnyOperationsAborted is the authoritative cancellation flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Cancelled,
    Failed(String),
}

pub(crate) fn error_text(e: &Error) -> String {
    let msg = e.message();
    let msg = msg.trim();
    let code = format!("0x{:08X}", e.code().0 as u32);
    if msg.is_empty() { code } else { format!("{msg} ({code})") }
}

pub(super) fn failed(e: Error) -> Outcome {
    if matches!(e.code(), COPYENGINE_E_USER_CANCELLED | COPYENGINE_E_CANCELLED | E_ABORT) || e.code() == ERROR_CANCELLED.to_hresult() { Outcome::Cancelled } else { Outcome::Failed(error_text(&e)) }
}

pub(super) unsafe fn finish(fo: &IFileOperation, r: Result<()>) -> Outcome {
    match r {
        Err(e) => failed(e),
        Ok(()) => match unsafe { fo.GetAnyOperationsAborted() } {
            Ok(aborted) if aborted.as_bool() => Outcome::Cancelled,
            Ok(_) => Outcome::Done,
            Err(e) => Outcome::Failed(error_text(&e)),
        },
    }
}

pub(super) unsafe fn perform(fo: IFileOperation) -> Outcome {
    let r = unsafe { fo.PerformOperations() };
    unsafe { finish(&fo, r) }
}

pub struct DeleteResult {
    pub outcome: Outcome,
    pub new_paths: Vec<PathBuf>,
    pub deleted: Vec<PathBuf>,
    pub locked: Option<PathBuf>,
}

#[derive(Default)]
pub(super) struct Deleted {
    new_paths: Vec<PathBuf>,
    deleted: Vec<PathBuf>,
    failure: Option<(HRESULT, Option<PathBuf>)>,
}

#[implement(IFileOperationProgressSink)]
pub(super) struct DeleteSink {
    items: std::sync::Arc<std::sync::Mutex<Deleted>>,
    job: std::sync::Arc<crate::jobs::Progress>,
}

impl DeleteSink {
    fn wait(&self) -> Result<()> {
        if !self.job.wait() {
            return Err(E_ABORT.into());
        }
        Ok(())
    }
}

impl IFileOperationProgressSink_Impl for DeleteSink_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, hr: HRESULT) -> Result<()> {
        if hr.is_err() {
            self.items.lock().unwrap().failure.get_or_insert((hr, None));
        }
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, _: u32, _: Ref<IShellItem>) -> Result<()> {
        self.wait()
    }
    fn PostDeleteItem(&self, _: u32, psiitem: Ref<IShellItem>, hrdelete: HRESULT, psinewlycreated: Ref<IShellItem>) -> Result<()> {
        let path = |it: &IShellItem| unsafe { name_of(it, SIGDN_DESKTOPABSOLUTEPARSING).map(PathBuf::from) };
        let source = psiitem.ok().ok().and_then(path);
        if hrdelete.is_err() {
            self.items.lock().unwrap().failure.get_or_insert((hrdelete, source));
        } else if hrdelete != COPYENGINE_S_USER_IGNORED {
            let created = psinewlycreated.ok().ok().and_then(path);
            let mut items = self.items.lock().unwrap();
            items.deleted.extend(source);
            items.new_paths.extend(created);
        }
        self.wait()
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        self.wait()
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

/// [user Desktop, public Desktop] (the user one may be redirected, e.g. to OneDrive).
pub fn desktop_dirs() -> Vec<PathBuf> {
    [&FOLDERID_Desktop, &FOLDERID_PublicDesktop]
        .iter()
        .filter_map(|id| unsafe {
            let p = SHGetKnownFolderPath(*id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const c_void));
            s.map(PathBuf::from)
        })
        .collect()
}

/// A known folder where Windows says it is (it may be moved to another drive).
pub fn known_dir(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s.map(PathBuf::from)
    }
}

pub fn init() {
    unsafe {
        let _ = OleInitialize(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_text_includes_hex_hresult_when_message_is_empty() {
        // FACILITY_SHELL / COPYENGINE_E_* HRESULT without a FormatMessageW system string
        let hr = HRESULT(0x8027_0035u32 as i32);
        let text = error_text(&Error::from_hresult(hr));
        assert!(text.contains("0x80270035"), "expected hex HRESULT, got {text:?}");
        assert_eq!(error_text(&Error::new(E_INVALIDARG, "custom reason")), "custom reason (0x80070057)");
    }

    #[test]
    fn failed_preserves_cancellations_and_formats_shell_hresults() {
        for hr in [COPYENGINE_E_USER_CANCELLED, COPYENGINE_E_CANCELLED, E_ABORT, ERROR_CANCELLED.to_hresult()] {
            assert_eq!(failed(Error::from_hresult(hr)), Outcome::Cancelled);
        }
        let hr = HRESULT(0x8027_0035u32 as i32);
        assert!(matches!(failed(Error::from_hresult(hr)), Outcome::Failed(ref s) if s.contains("0x80270035")));
    }
}
