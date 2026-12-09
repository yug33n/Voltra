#![allow(unsafe_code, unsafe_op_in_unsafe_fn)]

use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr::null,
    sync::{Mutex, OnceLock},
    time::Duration,
};

type Handle = isize;
type RefreshCallback = fn() -> String;

const ERROR_ALREADY_EXISTS: u32 = 183;
const WM_DESTROY: u32 = 0x0002;
const WM_NULL: u32 = 0x0000;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_CONTEXTMENU: u32 = 0x007b;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_USER: u32 = 0x0400;
const WM_APP: u32 = 0x8000;
const TRAY_CALLBACK: u32 = WM_APP + 1;
const NIN_SELECT: u32 = WM_USER;

const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const NIF_SHOWTIP: u32 = 0x80;
const NOTIFYICON_VERSION_4: u32 = 4;

const MF_STRING: u32 = 0;
const MF_SEPARATOR: u32 = 0x0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_NONOTIFY: u32 = 0x0080;
const TPM_RETURNCMD: u32 = 0x0100;

const MB_OK: u32 = 0;
const MB_ICONINFORMATION: u32 = 0x40;
const IDI_APPLICATION: usize = 32512;
const TIMER_ID: usize = 1;
const CMD_OPEN: usize = 1001;
const CMD_REFRESH: usize = 1002;
const CMD_EXIT: usize = 1003;

static REFRESH_CALLBACK: OnceLock<RefreshCallback> = OnceLock::new();
static CURRENT_SUMMARY: OnceLock<Mutex<String>> = OnceLock::new();

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NotifyIconData {
    cb_size: u32,
    hwnd: Handle,
    id: u32,
    flags: u32,
    callback_message: u32,
    icon: Handle,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout_or_version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid_item: Guid,
    balloon_icon: Handle,
}

#[repr(C)]
struct WindowClass {
    style: u32,
    window_proc: Option<unsafe extern "system" fn(Handle, u32, usize, isize) -> isize>,
    class_extra: i32,
    window_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Message {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    point: Point,
    private: u32,
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconData) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> Handle;
    fn CloseHandle(handle: Handle) -> i32;
    fn GetLastError() -> u32;
    fn GetModuleHandleW(module_name: *const u16) -> Handle;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WindowClass) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        parameter: *const c_void,
    ) -> Handle;
    fn DefWindowProcW(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
    fn DestroyWindow(hwnd: Handle) -> i32;
    fn PostQuitMessage(exit_code: i32);
    fn GetMessageW(message: *mut Message, hwnd: Handle, min: u32, max: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn LoadIconW(instance: Handle, icon_name: *const u16) -> Handle;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    fn DestroyMenu(menu: Handle) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetForegroundWindow(hwnd: Handle) -> i32;
    fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Handle,
        rect: *const c_void,
    ) -> i32;
    fn PostMessageW(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> i32;
    fn MessageBoxW(hwnd: Handle, text: *const u16, caption: *const u16, kind: u32) -> i32;
    fn SetTimer(hwnd: Handle, id: usize, interval_ms: u32, callback: *const c_void) -> usize;
    fn KillTimer(hwnd: Handle, id: usize) -> i32;
}

pub fn run(refresh: RefreshCallback, interval: Duration) -> Result<(), String> {
    REFRESH_CALLBACK
        .set(refresh)
        .map_err(|_| "tray callback is already initialized".to_string())?;
    CURRENT_SUMMARY
        .set(Mutex::new(refresh()))
        .map_err(|_| "tray state is already initialized".to_string())?;

    // SAFETY: every native handle created here is released before returning.
    unsafe { run_native(interval) }
}

unsafe fn run_native(interval: Duration) -> Result<(), String> {
    let mutex_name = wide("Local\\Voltra.SingleInstance.6D1394B3");
    let instance_mutex = CreateMutexW(null(), 0, mutex_name.as_ptr());
    if instance_mutex == 0 {
        return Err("failed to create the single-instance lock".into());
    }
    if GetLastError() == ERROR_ALREADY_EXISTS {
        let title = wide("Voltra");
        let text = wide("Voltra is already running.");
        MessageBoxW(0, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONINFORMATION);
        CloseHandle(instance_mutex);
        return Ok(());
    }

    let instance = GetModuleHandleW(null());
    let class_name = wide("VoltraTrayWindow");
    let window_title = wide("Voltra");
    let class = WindowClass {
        style: 0,
        window_proc: Some(window_proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: LoadIconW(0, IDI_APPLICATION as *const u16),
        cursor: 0,
        background: 0,
        menu_name: null(),
        class_name: class_name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        CloseHandle(instance_mutex);
        return Err("failed to register the tray window".into());
    }
    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        window_title.as_ptr(),
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        instance,
        null(),
    );
    if hwnd == 0 {
        CloseHandle(instance_mutex);
        return Err("failed to create the tray window".into());
    }
    if !add_tray_icon(hwnd) {
        DestroyWindow(hwnd);
        CloseHandle(instance_mutex);
        return Err("failed to add the notification icon".into());
    }

    let interval_ms = interval.as_millis().clamp(1_000, u128::from(u32::MAX)) as u32;
    SetTimer(hwnd, TIMER_ID, interval_ms, null());

    let mut message: Message = zeroed();
    while GetMessageW(&mut message, 0, 0, 0) > 0 {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    CloseHandle(instance_mutex);
    Ok(())
}

unsafe extern "system" fn window_proc(
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_COMMAND => {
            handle_command(hwnd, wparam & 0xffff);
            0
        }
        WM_TIMER if wparam == TIMER_ID => {
            refresh_summary(hwnd);
            0
        }
        TRAY_CALLBACK => {
            let event = (lparam as u32) & 0xffff;
            if event == WM_CONTEXTMENU || event == WM_RBUTTONUP {
                show_context_menu(hwnd);
            } else if event == WM_LBUTTONDBLCLK || event == NIN_SELECT {
                show_summary(hwnd);
            }
            0
        }
        WM_CONTEXTMENU => {
            show_context_menu(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ID);
            delete_tray_icon(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn handle_command(hwnd: Handle, command: usize) {
    match command {
        CMD_OPEN => show_summary(hwnd),
        CMD_REFRESH => {
            refresh_summary(hwnd);
            show_summary(hwnd);
        }
        CMD_EXIT => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe fn refresh_summary(hwnd: Handle) {
    let Some(refresh) = REFRESH_CALLBACK.get() else {
        return;
    };
    let summary = refresh();
    if let Some(state) = CURRENT_SUMMARY.get() {
        *state.lock().unwrap_or_else(|error| error.into_inner()) = summary;
    }
    modify_tray_tip(hwnd);
}

unsafe fn show_summary(hwnd: Handle) {
    let summary = CURRENT_SUMMARY
        .get()
        .map(|state| {
            state
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone()
        })
        .unwrap_or_else(|| "No battery data available.".into());
    let text = wide(&summary);
    let title = wide("Voltra");
    MessageBoxW(hwnd, text.as_ptr(), title.as_ptr(), MB_OK);
}

unsafe fn show_context_menu(hwnd: Handle) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }
    let open = wide("Open");
    let refresh = wide("Refresh");
    let exit = wide("Exit");
    AppendMenuW(menu, MF_STRING, CMD_OPEN, open.as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_REFRESH, refresh.as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, CMD_EXIT, exit.as_ptr());

    let mut point = Point { x: 0, y: 0 };
    GetCursorPos(&mut point);
    SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
        point.x,
        point.y,
        0,
        hwnd,
        null(),
    );
    if command > 0 {
        PostMessageW(hwnd, WM_COMMAND, command as usize, 0);
    }
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
}

unsafe fn add_tray_icon(hwnd: Handle) -> bool {
    let mut data = tray_data(hwnd);
    data.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    data.callback_message = TRAY_CALLBACK;
    data.icon = LoadIconW(0, IDI_APPLICATION as *const u16);
    set_tip(&mut data);
    if Shell_NotifyIconW(NIM_ADD, &mut data) == 0 {
        return false;
    }
    data.timeout_or_version = NOTIFYICON_VERSION_4;
    // Older or restricted shells can reject version negotiation while still
    // accepting the icon. In that case the legacy callback format remains valid.
    Shell_NotifyIconW(NIM_SETVERSION, &mut data);
    true
}

unsafe fn modify_tray_tip(hwnd: Handle) {
    let mut data = tray_data(hwnd);
    data.flags = NIF_TIP | NIF_SHOWTIP;
    set_tip(&mut data);
    Shell_NotifyIconW(NIM_MODIFY, &mut data);
}

unsafe fn delete_tray_icon(hwnd: Handle) {
    let mut data = tray_data(hwnd);
    Shell_NotifyIconW(NIM_DELETE, &mut data);
}

unsafe fn tray_data(hwnd: Handle) -> NotifyIconData {
    let mut data: NotifyIconData = zeroed();
    data.cb_size = size_of::<NotifyIconData>() as u32;
    data.hwnd = hwnd;
    data.id = 1;
    data
}

fn set_tip(data: &mut NotifyIconData) {
    let summary = CURRENT_SUMMARY
        .get()
        .map(|state| {
            state
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .replace('\n', " | ")
        })
        .unwrap_or_else(|| "Voltra".into());
    let tip = format!("Voltra | {summary}");
    let limit = data.tip.len() - 1;
    for (target, value) in data.tip.iter_mut().zip(tip.encode_utf16().take(limit)) {
        *target = value;
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}
