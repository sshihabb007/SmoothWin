// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    Security::{DACL_SECURITY_INFORMATION, GetKernelObjectSecurity, LABEL_SECURITY_INFORMATION, SetKernelObjectSecurity, TOKEN_DUPLICATE, TOKEN_QUERY},
    Storage::FileSystem::{READ_CONTROL, WRITE_DAC, WRITE_OWNER},
    System::{
        Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock},
        JobObjects::{
            IsProcessInJob, JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, QueryInformationJobObject,
        },
        Threading::{
            CREATE_NEW_CONSOLE, CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
            InitializeProcThreadAttributeList, OpenProcess, OpenProcessToken, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, PROCESS_CREATE_PROCESS, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
            ResumeThread, STARTUPINFOEXW, UpdateProcThreadAttribute,
        },
    },
};

pub fn uac_disabled() -> bool {
    crate::reg::get_dword(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "EnableLUA") == Some(0)
}

fn can_spawn_under(want_elevated: bool, donor_elevated: Option<bool>) -> bool {
    donor_elevated == Some(want_elevated)
}

fn can_spawn_with_parent(require_outside_job: bool, donor_in_job: Option<bool>, want_elevated: bool, donor_elevated: Option<bool>) -> bool {
    (!require_outside_job || donor_in_job == Some(false)) && can_spawn_under(want_elevated, donor_elevated)
}

pub(super) fn closed() -> bool {
    unsafe {
        let mut inside = 0;
        if IsProcessInJob(GetCurrentProcess(), null_mut(), &mut inside) == 0 || inside == 0 {
            return false;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        let size = size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        QueryInformationJobObject(null_mut(), JobObjectExtendedLimitInformation, (&raw mut info).cast(), size, null_mut()) != 0
            && info.BasicLimitInformation.LimitFlags & (JOB_OBJECT_LIMIT_BREAKAWAY_OK | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK) == 0
    }
}

pub(super) fn start_under_parent(host: u32, line: &str, app: bool, cwd: Option<&std::path::Path>, want_elevated: bool, require_outside_job: bool) -> bool {
    unsafe {
        let parent = OpenProcess(PROCESS_CREATE_PROCESS | PROCESS_QUERY_LIMITED_INFORMATION | READ_CONTROL, 0, host);
        if parent.is_null() {
            return false;
        }
        let mut inside = 0;
        let donor_in_job = (IsProcessInJob(parent, null_mut(), &mut inside) != 0).then_some(inside != 0);
        let mut tok: HANDLE = null_mut();
        let donor_elev = (OpenProcessToken(parent, TOKEN_QUERY, &mut tok) != 0)
            .then(|| {
                let e = super::session::token_elevation(tok);
                CloseHandle(tok);
                e
            })
            .flatten();
        let started = if can_spawn_with_parent(require_outside_job, donor_in_job, want_elevated, donor_elev) { create_under(parent, line, app, cwd) } else { None };
        CloseHandle(parent);
        if let Some(pi) = &started {
            CloseHandle(pi.hProcess);
            CloseHandle(pi.hThread);
        }
        started.is_some()
    }
}

pub(super) fn start_outside(host: u32, line: &str, app: bool, cwd: Option<&std::path::Path>, want_elevated: bool) -> bool {
    start_under_parent(host, line, app, cwd, want_elevated, true)
}

pub(super) unsafe fn share_access(parent: HANDLE, pi: &PROCESS_INFORMATION) {
    unsafe {
        let copy = |from: HANDLE, to: HANDLE| {
            let what = DACL_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION;
            let mut size = 0;
            GetKernelObjectSecurity(from, what, null_mut(), 0, &mut size);
            if size == 0 {
                return;
            }
            let mut rules = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
            if GetKernelObjectSecurity(from, what, rules.as_mut_ptr().cast(), size, &mut size) != 0 && SetKernelObjectSecurity(to, what, rules.as_mut_ptr().cast()) == 0 {
                SetKernelObjectSecurity(to, DACL_SECURITY_INFORMATION, rules.as_mut_ptr().cast());
                SetKernelObjectSecurity(to, LABEL_SECURITY_INFORMATION, rules.as_mut_ptr().cast());
            }
        };
        copy(parent, pi.hProcess);
        copy(parent, pi.hThread);
        let (mut from, mut to): (HANDLE, HANDLE) = (null_mut(), null_mut());
        if OpenProcessToken(parent, READ_CONTROL, &mut from) != 0 {
            if OpenProcessToken(pi.hProcess, WRITE_DAC | WRITE_OWNER, &mut to) != 0 || OpenProcessToken(pi.hProcess, WRITE_DAC, &mut to) != 0 {
                copy(from, to);
                CloseHandle(to);
            }
            CloseHandle(from);
        }
    }
}

unsafe fn create_under(parent: HANDLE, line: &str, app: bool, cwd: Option<&std::path::Path>) -> Option<PROCESS_INFORMATION> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        let mut size = 0;
        InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
        let mut list = vec![0usize; size.div_ceil(size_of::<usize>())];
        let mut si: STARTUPINFOEXW = std::mem::zeroed();
        si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        si.lpAttributeList = list.as_mut_ptr().cast();
        if InitializeProcThreadAttributeList(si.lpAttributeList, 1, 0, &mut size) == 0 {
            return None;
        }
        let mut dir = super::session::cwd_wide(cwd);
        let mut env = null_mut();
        let mut tok: HANDLE = null_mut();
        if app && OpenProcessToken(parent, TOKEN_QUERY | TOKEN_DUPLICATE, &mut tok) != 0 {
            CreateEnvironmentBlock(&mut env, tok, 0);
            if dir.is_none() {
                dir = super::session::token_profile_dir(tok);
            }
            CloseHandle(tok);
        }
        let flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | if app { CREATE_NEW_CONSOLE | CREATE_SUSPENDED } else { CREATE_NO_WINDOW };
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = UpdateProcThreadAttribute(si.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize, (&raw const parent).cast(), size_of::<HANDLE>(), null_mut(), null()) != 0
            && CreateProcessW(null(), wide(line).as_mut_ptr(), null(), null(), 0, flags, env, dir.as_ref().map_or(null(), |d| d.as_ptr()), &si.StartupInfo, &mut pi) != 0;
        DeleteProcThreadAttributeList(si.lpAttributeList);
        if !env.is_null() {
            DestroyEnvironmentBlock(env);
        }
        if ok && app {
            share_access(parent, &pi);
            ResumeThread(pi.hThread);
        }
        ok.then_some(pi)
    }
}
