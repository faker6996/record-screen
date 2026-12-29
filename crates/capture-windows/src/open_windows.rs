//! The windows that can be recorded.

use std::collections::HashSet;

use capture::CaptureError;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, RECT},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GW_OWNER, GetWindow, GetWindowRect, GetWindowTextW,
            GetWindowThreadProcessId, IsWindowVisible,
        },
    },
    core::{BOOL, PWSTR},
};

const MIN_WIDTH: i32 = 240;
const MIN_HEIGHT: i32 = 160;
const OWN_TITLE_PREFIX: &str = "record screen";

#[derive(Debug, Clone)]
pub(crate) struct OpenWindow {
    pub id: i64,
    pub title: String,
    pub process_name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

/// The main window of each program, sorted by program name.
pub(crate) fn list_open_windows() -> Result<Vec<OpenWindow>, CaptureError> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: `EnumWindows` only runs the callback before it returns, while `handles` is alive.
    unsafe { EnumWindows(Some(collect_window), LPARAM(&raw mut handles as isize)) }
        .map_err(|error| CaptureError::BackendUnavailable(error.message().to_string()))?;

    let mut seen_processes = HashSet::new();
    let mut windows: Vec<OpenWindow> = handles
        .into_iter()
        .filter(|window| is_main_window(*window))
        .filter(|window| seen_processes.insert(process_id(*window)))
        .filter_map(describe_window)
        .collect();
    windows.sort_by_cached_key(|window| window.process_name.to_lowercase());
    Ok(windows)
}

unsafe extern "system" fn collect_window(window: HWND, handles: LPARAM) -> BOOL {
    // SAFETY: `list_open_windows` passes a pointer to its own list.
    let handles = unsafe { &mut *(handles.0 as *mut Vec<HWND>) };
    handles.push(window);
    true.into()
}

/// Visible, and not a dialog or tool window of another one.
fn is_main_window(window: HWND) -> bool {
    // SAFETY: these calls accept any handle and fail for one that is gone.
    unsafe { IsWindowVisible(window).as_bool() && GetWindow(window, GW_OWNER).is_err() }
}

fn process_id(window: HWND) -> u32 {
    let mut process_id = 0;
    // SAFETY: the pointer is valid for the call.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    process_id
}

fn describe_window(window: HWND) -> Option<OpenWindow> {
    let mut text = [0_u16; 512];
    let mut rect = RECT::default();
    // SAFETY: both buffers are valid for the calls.
    let length = unsafe { GetWindowTextW(window, &mut text) };
    unsafe { GetWindowRect(window, &mut rect) }.ok()?;

    let title = String::from_utf16_lossy(&text[..usize::try_from(length).ok()?]);
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if title.is_empty()
        || title.to_lowercase().starts_with(OWN_TITLE_PREFIX)
        || width <= MIN_WIDTH
        || height <= MIN_HEIGHT
    {
        return None;
    }

    Some(OpenWindow {
        id: window.0 as i64,
        title,
        process_name: process_name(process_id(window)).unwrap_or_else(|| "Unknown app".to_string()),
        width: width.unsigned_abs(),
        height: height.unsigned_abs(),
        x: rect.left,
        y: rect.top,
    })
}

/// The program's file name without `.exe`.
fn process_name(process_id: u32) -> Option<String> {
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: `length` holds the size of `path`, and the handle is closed once.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        result.ok()?;
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    let file = path.rsplit('\\').next()?;
    Some(file.strip_suffix(".exe").unwrap_or(file).to_string())
}
