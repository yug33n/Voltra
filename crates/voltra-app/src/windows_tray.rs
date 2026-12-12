#![allow(unsafe_code, unsafe_op_in_unsafe_fn)]

use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
    },
    time::Duration,
};

use voltra_core::DeviceKind;
use voltra_storage::AppSettings;

type Handle = isize;
type RefreshCallback = fn() -> AppSnapshot;

#[derive(Clone)]
pub struct AppSnapshot {
    summary: String,
    taskbar: String,
    items: Vec<TaskbarItem>,
}

#[derive(Clone, Copy)]
pub struct TaskbarItem {
    pub kind: DeviceKind,
    pub percentage: Option<u8>,
    pub charging: bool,
}

impl AppSnapshot {
    pub fn new(summary: impl Into<String>, taskbar: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            taskbar: taskbar.into(),
            items: Vec::new(),
        }
    }

    pub fn with_items(
        summary: impl Into<String>,
        taskbar: impl Into<String>,
        items: Vec<TaskbarItem>,
    ) -> Self {
        Self {
            summary: summary.into(),
            taskbar: taskbar.into(),
            items,
        }
    }
}

const ERROR_ALREADY_EXISTS: u32 = 183;
const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_NCDESTROY: u32 = 0x0082;
const WM_PAINT: u32 = 0x000f;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_NULL: u32 = 0x0000;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_CONTEXTMENU: u32 = 0x007b;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSELEAVE: u32 = 0x02a3;
const WM_DRAWITEM: u32 = 0x002b;
const WM_MEASUREITEM: u32 = 0x002c;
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

const MF_CHECKED: u32 = 0x0008;
const MF_DISABLED: u32 = 0x0002;
const MF_OWNERDRAW: u32 = 0x0100;
const MIM_BACKGROUND: u32 = 0x0000_0002;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_NONOTIFY: u32 = 0x0080;
const TPM_RETURNCMD: u32 = 0x0100;

const MB_OK: u32 = 0;
const MB_ICONINFORMATION: u32 = 0x40;
const IDI_APPLICATION: usize = 32512;
const TIMER_ID: usize = 1;
const TASKBAR_TIMER_ID: usize = 2;
const CMD_OPEN: usize = 1001;
const CMD_REFRESH: usize = 1002;
const CMD_EXIT: usize = 1003;
const CMD_TOGGLE_WIDGET: usize = 1004;
const CMD_TOGGLE_CHARGING: usize = 1005;
const CMD_SEPARATOR: usize = 1006;
const CMD_STARTUP: usize = 1007;
const CMD_INTERVAL: usize = 1008;
const CMD_SECONDS: usize = 1100;
const INTERVALS: [u32; 4] = [5, 15, 30, 60];

const PBT_APMRESUMESUSPEND: usize = 0x0007;
const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
const PBT_APMPOWERSTATUSCHANGE: usize = 0x000a;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const DEVICE_NOTIFY_WINDOW_HANDLE: u32 = 0;

const WS_CHILD: u32 = 0x4000_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const LWA_COLORKEY: u32 = 0x0000_0001;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const TME_LEAVE: u32 = 0x0000_0002;
const GWL_STYLE: i32 = -16;
const DT_CENTER: u32 = 0x0001;
const DT_RIGHT: u32 = 0x0002;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_NOPREFIX: u32 = 0x0800;
const TRANSPARENT: i32 = 1;
const COLOR_KEY: u32 = 0x0003_0201;
const TEXT_COLOR: u32 = 0x00ff_ffff;
const SECONDARY_TEXT_COLOR: u32 = 0x00d4_d4d4;
const LOW_BATTERY_COLOR: u32 = 0x0000_66ff;
const CHARGING_COLOR: u32 = 0x00e8_c962;
const PS_SOLID: i32 = 0;
const NULL_BRUSH: i32 = 5;
const ODS_SELECTED: u32 = 0x0001;
const ODS_CHECKED: u32 = 0x0008;
// Windows 11 keeps the overflow chevron inside a wider notification host.
// Move the widget slightly into that host so it sits beside the chevron
// instead of leaving the host's internal leading space between them.
const TASKBAR_TRAY_INSET: i32 = 24;
const TASKBAR_ITEM_GAP: i32 = 14;
const TASKBAR_RECOVERY_INTERVAL_MS: u32 = 1_000;
const SUMMARY_WINDOW_WIDTH: i32 = 400;
const SUMMARY_HEADER_HEIGHT: i32 = 52;
const SUMMARY_ROW_HEIGHT: i32 = 34;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: Handle = -4;

static POLL: OnceLock<std::sync::mpsc::SyncSender<Handle>> = OnceLock::new();
const WM_READY: u32 = 0x8000 + 408;
static CURRENT_SNAPSHOT: OnceLock<Mutex<AppSnapshot>> = OnceLock::new();
static CURRENT_SETTINGS: OnceLock<Mutex<AppSettings>> = OnceLock::new();
static TASKBAR_WIDGET: OnceLock<Mutex<Handle>> = OnceLock::new();
static SUMMARY_WINDOW: AtomicIsize = AtomicIsize::new(0);
static SUMMARY_CLOSE_HOVERED: AtomicBool = AtomicBool::new(false);
static APP_INSTANCE: AtomicIsize = AtomicIsize::new(0);
static APP_WINDOW: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED_MESSAGE: AtomicU32 = AtomicU32::new(0);
static POWER_SOURCE_NOTIFICATION: AtomicIsize = AtomicIsize::new(0);
static BATTERY_NOTIFICATION: AtomicIsize = AtomicIsize::new(0);
static APP_ICON: AtomicIsize = AtomicIsize::new(0);

const GUID_ACDC_POWER_SOURCE: Guid = Guid {
    data1: 0x5d3e9a59,
    data2: 0xe9d5,
    data3: 0x4b00,
    data4: [0xa6, 0xbd, 0xff, 0x34, 0xff, 0x51, 0x65, 0x48],
};
const GUID_BATTERY_PERCENTAGE_REMAINING: Guid = Guid {
    data1: 0xa7ad8041,
    data2: 0xb45a,
    data3: 0x4cae,
    data4: [0x87, 0xa3, 0xee, 0xcb, 0xb4, 0x68, 0xa9, 0xe1],
};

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
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct PaintStruct {
    device_context: Handle,
    erase: i32,
    paint: Rect,
    restore: i32,
    incremental_update: i32,
    reserved: [u8; 32],
}

#[repr(C)]
struct TrackMouseEventData {
    size: u32,
    flags: u32,
    window: Handle,
    hover_time: u32,
}

#[repr(C)]
struct MeasureItemStruct {
    control_type: u32,
    control_id: u32,
    item_id: u32,
    item_width: u32,
    item_height: u32,
    item_data: usize,
}

#[repr(C)]
struct DrawItemStruct {
    control_type: u32,
    control_id: u32,
    item_id: u32,
    item_action: u32,
    item_state: u32,
    hwnd_item: Handle,
    device_context: Handle,
    item_rect: Rect,
    item_data: usize,
}

#[repr(C)]
struct MenuInfo {
    size: u32,
    mask: u32,
    style: u32,
    max_height: u32,
    background: Handle,
    context_help_id: u32,
    menu_data: usize,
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
    fn SetProcessDpiAwarenessContext(value: Handle) -> i32;
    fn RegisterClassW(class: *const WindowClass) -> u16;
    fn RegisterWindowMessageW(value: *const u16) -> u32;
    fn RegisterPowerSettingNotification(
        recipient: Handle,
        power_setting_guid: *const Guid,
        flags: u32,
    ) -> Handle;
    fn UnregisterPowerSettingNotification(notification: Handle) -> i32;
    fn FindWindowW(class_name: *const u16, window_name: *const u16) -> Handle;
    fn FindWindowExW(
        parent: Handle,
        child_after: Handle,
        class_name: *const u16,
        window_name: *const u16,
    ) -> Handle;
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
    fn IsWindow(hwnd: Handle) -> i32;
    fn GetParent(hwnd: Handle) -> Handle;
    fn SetParent(hwnd: Handle, parent: Handle) -> Handle;
    fn GetWindowLongPtrW(hwnd: Handle, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
    fn GetWindowRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn GetDpiForWindow(hwnd: Handle) -> u32;
    fn SetWindowPos(
        hwnd: Handle,
        insert_after: Handle,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn SetLayeredWindowAttributes(hwnd: Handle, color_key: u32, alpha: u8, flags: u32) -> i32;
    fn InvalidateRect(hwnd: Handle, rect: *const Rect, erase: i32) -> i32;
    fn BeginPaint(hwnd: Handle, paint: *mut PaintStruct) -> Handle;
    fn EndPaint(hwnd: Handle, paint: *const PaintStruct) -> i32;
    fn FillRect(device_context: Handle, rect: *const Rect, brush: Handle) -> i32;
    fn ShowWindow(hwnd: Handle, command: i32) -> i32;
    fn UpdateWindow(hwnd: Handle) -> i32;
    fn TrackMouseEvent(event: *mut TrackMouseEventData) -> i32;
    fn PostQuitMessage(exit_code: i32);
    fn GetMessageW(message: *mut Message, hwnd: Handle, min: u32, max: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn LoadIconW(instance: Handle, icon_name: *const u16) -> Handle;
    fn CreateIcon(
        instance: Handle,
        width: i32,
        height: i32,
        planes: u8,
        bits_pixel: u8,
        and_mask: *const u8,
        xor_mask: *const u8,
    ) -> Handle;
    fn DestroyIcon(icon: Handle) -> i32;
    fn LoadCursorW(instance: Handle, cursor_name: *const u16) -> Handle;
    fn CreatePopupMenu() -> Handle;
    fn SetMenuInfo(menu: Handle, info: *const MenuInfo) -> i32;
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
    fn SendMessageW(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
    fn MessageBoxW(hwnd: Handle, text: *const u16, caption: *const u16, kind: u32) -> i32;
    fn SetTimer(hwnd: Handle, id: usize, interval_ms: u32, callback: *const c_void) -> usize;
    fn KillTimer(hwnd: Handle, id: usize) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> Handle;
    fn CreatePen(style: i32, width: i32, color: u32) -> Handle;
    fn GetStockObject(index: i32) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn SetBkMode(device_context: Handle, mode: i32) -> i32;
    fn SetTextColor(device_context: Handle, color: u32) -> u32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        character_set: u32,
        output_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> Handle;
    fn SelectObject(device_context: Handle, object: Handle) -> Handle;
    fn DrawTextW(
        device_context: Handle,
        text: *const u16,
        count: i32,
        rect: *mut Rect,
        format: u32,
    ) -> i32;
    fn MoveToEx(device_context: Handle, x: i32, y: i32, point: *mut Point) -> i32;
    fn LineTo(device_context: Handle, x: i32, y: i32) -> i32;
    fn Rectangle(device_context: Handle, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn RoundRect(
        device_context: Handle,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn Ellipse(device_context: Handle, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn Arc(
        device_context: Handle,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
    ) -> i32;
}

pub fn run(
    refresh: RefreshCallback,
    interval: Duration,
    settings: AppSettings,
) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Handle>(1);
    POLL.set(tx)
        .map_err(|_| "poller already initialized".to_string())?;
    CURRENT_SNAPSHOT
        .set(Mutex::new(AppSnapshot::new("Scanning devices…", "Voltra")))
        .map_err(|_| "tray state is already initialized".to_string())?;
    std::thread::Builder::new()
        .name("accessory-poll".into())
        .spawn(move || {
            while let Ok(hwnd) = rx.recv() {
                let snapshot = refresh();
                if let Some(state) = CURRENT_SNAPSHOT.get() {
                    *state.lock().unwrap_or_else(|e| e.into_inner()) = snapshot;
                }
                unsafe {
                    PostMessageW(hwnd, WM_READY, 0, 0);
                }
            }
        })
        .map_err(|e| e.to_string())?;
    CURRENT_SETTINGS
        .set(Mutex::new(settings))
        .map_err(|_| "settings are already initialized".to_string())?;
    TASKBAR_WIDGET
        .set(Mutex::new(0))
        .map_err(|_| "taskbar state is already initialized".to_string())?;

    // SAFETY: every native handle created here is released before returning.
    unsafe { run_native(interval) }
}

unsafe fn run_native(interval: Duration) -> Result<(), String> {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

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
    APP_INSTANCE.store(instance, Ordering::Relaxed);
    let class_name = wide("VoltraTrayWindow");
    let window_title = wide("Voltra");
    let class = WindowClass {
        style: 0,
        window_proc: Some(window_proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: app_icon(),
        cursor: 0,
        background: 0,
        menu_name: null(),
        class_name: class_name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        CloseHandle(instance_mutex);
        return Err("failed to register the tray window".into());
    }
    if !register_taskbar_widget_class(instance) {
        CloseHandle(instance_mutex);
        return Err("failed to register the taskbar widget".into());
    }
    if !register_summary_window_class(instance) {
        CloseHandle(instance_mutex);
        return Err("failed to register the summary window".into());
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
    APP_WINDOW.store(hwnd, Ordering::Relaxed);
    register_power_notifications(hwnd);
    refresh_snapshot(hwnd);
    let taskbar_created = wide("TaskbarCreated");
    TASKBAR_CREATED_MESSAGE.store(
        RegisterWindowMessageW(taskbar_created.as_ptr()),
        Ordering::Relaxed,
    );
    if !add_tray_icon(hwnd) {
        DestroyWindow(hwnd);
        CloseHandle(instance_mutex);
        return Err("failed to add the notification icon".into());
    }
    ensure_taskbar_widget();

    let interval_ms = interval.as_millis().clamp(1_000, u128::from(u32::MAX)) as u32;
    SetTimer(hwnd, TIMER_ID, interval_ms, null());
    SetTimer(hwnd, TASKBAR_TIMER_ID, TASKBAR_RECOVERY_INTERVAL_MS, null());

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
    let taskbar_created = TASKBAR_CREATED_MESSAGE.load(Ordering::Relaxed);
    if taskbar_created != 0 && message == taskbar_created {
        add_tray_icon(hwnd);
        ensure_taskbar_widget();
        return 0;
    }

    match message {
        WM_COMMAND => {
            handle_command(hwnd, wparam & 0xffff);
            0
        }
        WM_MEASUREITEM if lparam != 0 => {
            let measure = &mut *(lparam as *mut MeasureItemStruct);
            measure.item_width = 430;
            measure.item_height = if measure.item_id as usize == CMD_SEPARATOR {
                16
            } else {
                54
            };
            1
        }
        WM_DRAWITEM if lparam != 0 => {
            draw_menu_item(&*(lparam as *const DrawItemStruct));
            1
        }
        WM_READY => {
            modify_tray_tip(hwnd);
            ensure_taskbar_widget();
            invalidate_taskbar_widget();
            let summary = SUMMARY_WINDOW.load(Ordering::Relaxed);
            if summary != 0 {
                InvalidateRect(summary, null(), 1);
            }
            0
        }
        WM_TIMER if wparam == TIMER_ID => {
            refresh_snapshot(hwnd);
            0
        }
        WM_TIMER if wparam == TASKBAR_TIMER_ID => {
            ensure_taskbar_widget();
            0
        }
        WM_POWERBROADCAST
            if matches!(
                wparam,
                PBT_APMRESUMEAUTOMATIC
                    | PBT_APMRESUMESUSPEND
                    | PBT_APMPOWERSTATUSCHANGE
                    | PBT_POWERSETTINGCHANGE
            ) =>
        {
            // Device drivers often become queryable a moment after resume;
            // the normal polling timer will perform a follow-up refresh.
            refresh_snapshot(hwnd);
            1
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
            KillTimer(hwnd, TASKBAR_TIMER_ID);
            close_summary_window();
            destroy_taskbar_widget();
            unregister_power_notifications();
            delete_tray_icon(hwnd);
            let icon = APP_ICON.swap(0, Ordering::Relaxed);
            if icon != 0 {
                DestroyIcon(icon);
            }
            APP_WINDOW.store(0, Ordering::Relaxed);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn register_power_notifications(hwnd: Handle) {
    let power_source = RegisterPowerSettingNotification(
        hwnd,
        &GUID_ACDC_POWER_SOURCE,
        DEVICE_NOTIFY_WINDOW_HANDLE,
    );
    if power_source != 0 {
        POWER_SOURCE_NOTIFICATION.store(power_source, Ordering::Relaxed);
    }
    let battery = RegisterPowerSettingNotification(
        hwnd,
        &GUID_BATTERY_PERCENTAGE_REMAINING,
        DEVICE_NOTIFY_WINDOW_HANDLE,
    );
    if battery != 0 {
        BATTERY_NOTIFICATION.store(battery, Ordering::Relaxed);
    }
}

unsafe fn unregister_power_notifications() {
    let power_source = POWER_SOURCE_NOTIFICATION.swap(0, Ordering::Relaxed);
    if power_source != 0 {
        UnregisterPowerSettingNotification(power_source);
    }
    let battery = BATTERY_NOTIFICATION.swap(0, Ordering::Relaxed);
    if battery != 0 {
        UnregisterPowerSettingNotification(battery);
    }
}

fn settings_snapshot() -> AppSettings {
    CURRENT_SETTINGS
        .get()
        .unwrap()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn set_startup(enabled: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe()?;
    let mut reg = std::process::Command::new(
        std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| std::io::Error::other("Missing SystemRoot"))?
            .join("System32\\reg.exe"),
    );
    reg.creation_flags(0x08000000).args([
        if enabled { "add" } else { "delete" },
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "/v",
        "Voltra",
        "/f",
    ]);
    if enabled {
        let mut path = std::ffi::OsString::from("\"");
        path.push(exe);
        path.push("\"");
        reg.args(["/t", "REG_SZ", "/d"]).arg(path);
    }
    if reg.status()?.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("Windows could not change startup."))
    }
}

unsafe fn choose_interval(hwnd: Handle) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }
    let seconds = settings_snapshot().poll_interval_seconds;
    for (i, value) in INTERVALS.iter().enumerate() {
        let flags = MF_OWNERDRAW | if seconds == *value { MF_CHECKED } else { 0 };
        AppendMenuW(menu, flags, CMD_SECONDS + i, null());
    }
    let mut cursor = Point { x: 0, y: 0 };
    GetCursorPos(&mut cursor);
    SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
        cursor.x,
        cursor.y,
        0,
        hwnd,
        null(),
    ) as usize;
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    if let Some(&next) = INTERVALS.get(choice.wrapping_sub(CMD_SECONDS))
        && next != seconds
    {
        if SetTimer(hwnd, TIMER_ID, next * 1000, null()) == 0 {
            MessageBoxW(
                hwnd,
                wide("Could not change refresh interval.").as_ptr(),
                wide("Voltra").as_ptr(),
                MB_OK,
            );
        } else {
            update_settings(|s| s.poll_interval_seconds = next);
        }
    }
}

unsafe fn handle_command(hwnd: Handle, command: usize) {
    match command {
        CMD_INTERVAL => choose_interval(hwnd),
        CMD_STARTUP => {
            let enabled = !settings_snapshot().start_with_windows;
            match set_startup(enabled) {
                Ok(()) => update_settings(|s| s.start_with_windows = enabled),
                Err(e) => {
                    MessageBoxW(
                        hwnd,
                        wide(&e.to_string()).as_ptr(),
                        wide("Voltra").as_ptr(),
                        MB_OK,
                    );
                }
            }
        }
        CMD_OPEN => show_summary(hwnd),
        CMD_REFRESH => {
            refresh_snapshot(hwnd);
            show_summary(hwnd);
        }
        CMD_EXIT => {
            DestroyWindow(hwnd);
        }
        CMD_TOGGLE_WIDGET => {
            update_settings(|settings| {
                settings.show_taskbar_widget = !settings.show_taskbar_widget
            });
            if taskbar_widget_enabled() {
                ensure_taskbar_widget();
            } else {
                destroy_taskbar_widget();
            }
        }
        CMD_TOGGLE_CHARGING => {
            update_settings(|settings| settings.charging_highlight = !settings.charging_highlight);
            invalidate_taskbar_widget();
        }
        _ => {}
    }
}

fn taskbar_widget_enabled() -> bool {
    CURRENT_SETTINGS
        .get()
        .map(|state| {
            state
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .show_taskbar_widget
        })
        .unwrap_or(true)
}

fn charging_highlight_enabled() -> bool {
    CURRENT_SETTINGS
        .get()
        .map(|state| {
            state
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .charging_highlight
        })
        .unwrap_or(true)
}

fn update_settings(update: impl FnOnce(&mut AppSettings)) {
    let Some(state) = CURRENT_SETTINGS.get() else {
        return;
    };
    let mut settings = state.lock().unwrap_or_else(|error| error.into_inner());
    update(&mut settings);
    let result = settings.save();
    drop(settings);
    if let Err(e) = result {
        unsafe {
            MessageBoxW(
                APP_WINDOW.load(Ordering::Relaxed),
                wide(&format!("Could not save settings. {e}")).as_ptr(),
                wide("Voltra").as_ptr(),
                MB_OK,
            );
        }
    }
}

unsafe fn refresh_snapshot(hwnd: Handle) {
    if let Some(tx) = POLL.get() {
        let _ = tx.try_send(hwnd);
    }
}

unsafe fn show_summary(hwnd: Handle) {
    let existing = SUMMARY_WINDOW.load(Ordering::Relaxed);
    if existing != 0 && IsWindow(existing) != 0 {
        SetForegroundWindow(existing);
        ShowWindow(existing, 1);
        InvalidateRect(existing, null(), 0);
        UpdateWindow(existing);
        return;
    }

    let mut point = Point { x: 0, y: 0 };
    GetCursorPos(&mut point);
    let shell_class = wide("Shell_TrayWnd");
    let shell = FindWindowW(shell_class.as_ptr(), null());
    let dpi = if shell == 0 {
        96
    } else {
        GetDpiForWindow(shell).max(96) as i32
    };
    let row_count = CURRENT_SNAPSHOT
        .get()
        .map(|state| {
            state
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .summary
                .lines()
                .count()
                .clamp(1, 6) as i32
        })
        .unwrap_or(1);
    let width = SUMMARY_WINDOW_WIDTH.saturating_mul(dpi) / 96;
    let height_at_96 = SUMMARY_HEADER_HEIGHT
        .saturating_add(16)
        .saturating_add(SUMMARY_ROW_HEIGHT.saturating_mul(row_count));
    let height = height_at_96.saturating_mul(dpi) / 96;
    let (x, y) = summary_window_position(shell, point, width, height, dpi);
    let class_name = wide("VoltraSummaryWindow");
    let title = wide("Voltra");
    let window = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        x,
        y,
        width,
        height,
        hwnd,
        0,
        APP_INSTANCE.load(Ordering::Relaxed),
        null(),
    );
    if window == 0 {
        return;
    }
    SUMMARY_WINDOW.store(window, Ordering::Relaxed);
    SetForegroundWindow(window);
    ShowWindow(window, 1);
    UpdateWindow(window);
}

unsafe fn summary_window_position(
    shell: Handle,
    cursor: Point,
    width: i32,
    height: i32,
    dpi: i32,
) -> (i32, i32) {
    let margin = 8_i32.saturating_mul(dpi) / 96;
    let mut shell_rect: Rect = zeroed();
    if shell == 0 || GetWindowRect(shell, &mut shell_rect) == 0 {
        return (cursor.x - width / 2, cursor.y - height - margin);
    }

    let min_x = shell_rect.left.saturating_add(margin);
    let max_x = shell_rect
        .right
        .saturating_sub(width)
        .saturating_sub(margin);
    let x = if min_x <= max_x {
        (cursor.x - width / 2).clamp(min_x, max_x)
    } else {
        cursor.x - width / 2
    };
    let y = if shell_rect.top > height + margin {
        shell_rect.top - height - margin
    } else {
        shell_rect.bottom + margin
    };
    (x, y)
}

unsafe fn register_summary_window_class(instance: Handle) -> bool {
    let class_name = wide("VoltraSummaryWindow");
    let class = WindowClass {
        style: 0,
        window_proc: Some(summary_window_proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: app_icon(),
        cursor: LoadCursorW(0, IDI_APPLICATION as *const u16),
        background: 0,
        menu_name: null(),
        class_name: class_name.as_ptr(),
    };
    RegisterClassW(&class) != 0
}

unsafe fn close_summary_window() {
    let summary = SUMMARY_WINDOW.swap(0, Ordering::Relaxed);
    if summary != 0 && IsWindow(summary) != 0 {
        DestroyWindow(summary);
    }
}

unsafe extern "system" fn summary_window_proc(
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_PAINT => {
            paint_summary_window(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let hovered = summary_close_hit_test(hwnd, lparam);
            if SUMMARY_CLOSE_HOVERED.swap(hovered, Ordering::Relaxed) != hovered {
                InvalidateRect(hwnd, null(), 0);
            }
            let mut tracking = TrackMouseEventData {
                size: size_of::<TrackMouseEventData>() as u32,
                flags: TME_LEAVE,
                window: hwnd,
                hover_time: 0,
            };
            TrackMouseEvent(&mut tracking);
            0
        }
        WM_MOUSELEAVE => {
            if SUMMARY_CLOSE_HOVERED.swap(false, Ordering::Relaxed) {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP => {
            if summary_close_hit_test(hwnd, lparam) {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_NCDESTROY => {
            SUMMARY_CLOSE_HOVERED.store(false, Ordering::Relaxed);
            if SUMMARY_WINDOW.load(Ordering::Relaxed) == hwnd {
                SUMMARY_WINDOW.store(0, Ordering::Relaxed);
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn summary_close_hit_test(hwnd: Handle, lparam: isize) -> bool {
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let x = (lparam as u16 as i16) as i32;
    let y = ((lparam >> 16) as u16 as i16) as i32;
    let mut client: Rect = zeroed();
    if GetClientRect(hwnd, &mut client) == 0 {
        return false;
    }
    let close_width = 52_i32.saturating_mul(dpi) / 96;
    let header_height = SUMMARY_HEADER_HEIGHT.saturating_mul(dpi) / 96;
    x >= client.right - close_width && x < client.right && y >= 0 && y < header_height
}

unsafe fn paint_summary_window(hwnd: Handle) {
    let mut paint: PaintStruct = zeroed();
    let device_context = BeginPaint(hwnd, &mut paint);
    if device_context == 0 {
        return;
    }

    let mut client: Rect = zeroed();
    GetClientRect(hwnd, &mut client);
    let background = CreateSolidBrush(0x0020_2024);
    if background != 0 {
        FillRect(device_context, &client, background);
        DeleteObject(background);
    }

    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let scale = |value: i32| value.saturating_mul(dpi) / 96;
    let header_height = scale(SUMMARY_HEADER_HEIGHT);
    let header = CreateSolidBrush(0x0028_282c);
    if header != 0 {
        let header_rect = Rect {
            left: 0,
            top: 0,
            right: client.right,
            bottom: header_height,
        };
        FillRect(device_context, &header_rect, header);
        DeleteObject(header);
    }
    let face = wide("Segoe UI");
    let title_font = CreateFontW(
        -scale(17),
        0,
        0,
        0,
        600,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        face.as_ptr(),
    );
    let body_font = CreateFontW(
        -scale(15),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        face.as_ptr(),
    );
    let previous_font = if title_font == 0 {
        0
    } else {
        SelectObject(device_context, title_font)
    };
    SetBkMode(device_context, TRANSPARENT);
    SetTextColor(device_context, TEXT_COLOR);
    let heading = wide("Voltra");
    let mut heading_rect = Rect {
        left: scale(18),
        top: 0,
        right: client.right - scale(52),
        bottom: header_height,
    };
    DrawTextW(
        device_context,
        heading.as_ptr(),
        -1,
        &mut heading_rect,
        DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    let line_pen = CreatePen(PS_SOLID, scale(1).max(1), 0x0043_4348);
    let previous_pen = if line_pen == 0 {
        0
    } else {
        SelectObject(device_context, line_pen)
    };
    MoveToEx(device_context, 0, header_height - 1, null_mut());
    LineTo(device_context, client.right, header_height - 1);

    let close_color = if SUMMARY_CLOSE_HOVERED.load(Ordering::Relaxed) {
        0x0038_38e8
    } else {
        SECONDARY_TEXT_COLOR
    };
    let close_pen = CreatePen(PS_SOLID, scale(2).max(1), close_color);
    if close_pen != 0 {
        SelectObject(device_context, close_pen);
    }
    let close_center_x = client.right - scale(20);
    let close_center_y = header_height / 2;
    let close_radius = scale(5);
    MoveToEx(
        device_context,
        close_center_x - close_radius,
        close_center_y - close_radius,
        null_mut(),
    );
    LineTo(
        device_context,
        close_center_x + close_radius,
        close_center_y + close_radius,
    );
    MoveToEx(
        device_context,
        close_center_x + close_radius,
        close_center_y - close_radius,
        null_mut(),
    );
    LineTo(
        device_context,
        close_center_x - close_radius,
        close_center_y + close_radius,
    );

    if body_font != 0 {
        SelectObject(device_context, body_font);
    }
    let summary = CURRENT_SNAPSHOT
        .get()
        .map(|state| {
            state
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .summary
                .clone()
        })
        .unwrap_or_else(|| "No battery data available.".into());
    let mut top = header_height + scale(8);
    for line in summary.lines().take(6) {
        let bottom = top + scale(SUMMARY_ROW_HEIGHT);
        let (name, value) = line.rsplit_once(": ").unwrap_or((line, ""));
        let name_text = wide(name);
        let value_text = wide(value);
        let mut name_rect = Rect {
            left: scale(18),
            top,
            right: client.right - scale(92),
            bottom,
        };
        SetTextColor(device_context, SECONDARY_TEXT_COLOR);
        DrawTextW(
            device_context,
            name_text.as_ptr(),
            -1,
            &mut name_rect,
            DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        if !value.is_empty() {
            let mut value_rect = Rect {
                left: client.right - scale(90),
                top,
                right: client.right - scale(18),
                bottom,
            };
            SetTextColor(device_context, TEXT_COLOR);
            DrawTextW(
                device_context,
                value_text.as_ptr(),
                -1,
                &mut value_rect,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
        top = bottom;
    }

    if previous_font != 0 {
        SelectObject(device_context, previous_font);
    }
    if previous_pen != 0 {
        SelectObject(device_context, previous_pen);
    }
    if line_pen != 0 {
        DeleteObject(line_pen);
    }
    if close_pen != 0 {
        DeleteObject(close_pen);
    }
    if title_font != 0 {
        DeleteObject(title_font);
    }
    if body_font != 0 {
        DeleteObject(body_font);
    }
    EndPaint(hwnd, &paint);
}

unsafe fn show_context_menu(hwnd: Handle) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }
    let menu_brush = CreateSolidBrush(0x00252427);
    if menu_brush != 0 {
        let info = MenuInfo {
            size: size_of::<MenuInfo>() as u32,
            mask: MIM_BACKGROUND,
            style: 0,
            max_height: 0,
            background: menu_brush,
            context_help_id: 0,
            menu_data: 0,
        };
        SetMenuInfo(menu, &info);
    }
    AppendMenuW(menu, MF_OWNERDRAW, CMD_OPEN, null());
    AppendMenuW(menu, MF_OWNERDRAW, CMD_REFRESH, null());
    AppendMenuW(menu, MF_OWNERDRAW, CMD_INTERVAL, null());
    let startup = if settings_snapshot().start_with_windows {
        MF_CHECKED
    } else {
        0
    };
    AppendMenuW(menu, MF_OWNERDRAW | startup, CMD_STARTUP, null());
    let widget_flags = MF_OWNERDRAW
        | if taskbar_widget_enabled() {
            MF_CHECKED
        } else {
            0
        };
    let charging_flags = MF_OWNERDRAW
        | if charging_highlight_enabled() {
            MF_CHECKED
        } else {
            0
        };
    AppendMenuW(menu, widget_flags, CMD_TOGGLE_WIDGET, null());
    AppendMenuW(menu, charging_flags, CMD_TOGGLE_CHARGING, null());
    AppendMenuW(menu, MF_OWNERDRAW | MF_DISABLED, CMD_SEPARATOR, null());
    AppendMenuW(menu, MF_OWNERDRAW, CMD_EXIT, null());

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
    if menu_brush != 0 {
        DeleteObject(menu_brush);
    }
}

unsafe fn draw_menu_item(item: &DrawItemStruct) {
    let selected = item.item_state & ODS_SELECTED != 0;
    let checked = item.item_state & ODS_CHECKED != 0;
    let background = if selected { 0x0039363e } else { 0x00252427 };
    let brush = CreateSolidBrush(background);
    if brush != 0 {
        FillRect(item.device_context, &item.item_rect, brush);
        DeleteObject(brush);
    }

    if item.item_id as usize == CMD_SEPARATOR {
        let line_pen = CreatePen(PS_SOLID, 1, 0x00686360);
        let previous_pen = if line_pen != 0 {
            SelectObject(item.device_context, line_pen)
        } else {
            0
        };
        let y = (item.item_rect.top + item.item_rect.bottom) / 2;
        MoveToEx(item.device_context, item.item_rect.left + 32, y, null_mut());
        LineTo(item.device_context, item.item_rect.right - 16, y);
        if previous_pen != 0 {
            SelectObject(item.device_context, previous_pen);
        }
        if line_pen != 0 {
            DeleteObject(line_pen);
        }
        return;
    }

    let dynamic;
    let label = match item.item_id as usize {
        CMD_STARTUP => "Start with Windows",
        CMD_INTERVAL => {
            dynamic = format!(
                "Refresh interval   {} s…",
                settings_snapshot().poll_interval_seconds
            );
            &dynamic
        }
        id if INTERVALS.get(id.wrapping_sub(CMD_SECONDS)).is_some() => {
            dynamic = format!("{} seconds", INTERVALS[id - CMD_SECONDS]);
            &dynamic
        }
        CMD_OPEN => "Open",
        CMD_REFRESH => "Refresh",
        CMD_TOGGLE_WIDGET => "Show taskbar widget",
        CMD_TOGGLE_CHARGING => "Highlight charging",
        CMD_EXIT => "Exit",
        _ => "",
    };
    let label_wide = wide(label);
    let mut text_rect = item.item_rect;
    text_rect.left += 56;
    text_rect.right -= 18;
    let text_color = 0x00f2f2f2;
    SetBkMode(item.device_context, TRANSPARENT);
    SetTextColor(item.device_context, text_color);
    let font = CreateFontW(
        -21,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    );
    let previous_font = if font != 0 {
        SelectObject(item.device_context, font)
    } else {
        0
    };
    DrawTextW(
        item.device_context,
        label_wide.as_ptr(),
        -1,
        &mut text_rect,
        DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
    );
    if checked {
        let pen = CreatePen(PS_SOLID, 2, 0x00e8c962);
        let previous_pen = if pen != 0 {
            SelectObject(item.device_context, pen)
        } else {
            0
        };
        let x = item.item_rect.left + 24;
        let y = (item.item_rect.top + item.item_rect.bottom) / 2;
        MoveToEx(item.device_context, x - 5, y, null_mut());
        LineTo(item.device_context, x - 1, y + 4);
        LineTo(item.device_context, x + 7, y - 5);
        if previous_pen != 0 {
            SelectObject(item.device_context, previous_pen);
        }
        if pen != 0 {
            DeleteObject(pen);
        }
    }
    if previous_font != 0 {
        SelectObject(item.device_context, previous_font);
    }
    if font != 0 {
        DeleteObject(font);
    }
}

unsafe fn app_icon() -> Handle {
    let existing = APP_ICON.load(Ordering::Relaxed);
    if existing != 0 {
        return existing;
    }
    const ICON_SIZE: usize = 32;
    let mut color = [0u8; ICON_SIZE * ICON_SIZE * 4];
    let mut mask = [0xffu8; ICON_SIZE * ICON_SIZE / 8];

    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = px - 16.0;
            let dy = py - 16.0;
            let radius = (dx * dx + dy * dy).sqrt();
            let inside = radius <= 14.0;
            if !inside {
                continue;
            }

            let mask_index = y * 4 + x / 8;
            mask[mask_index] &= !(0x80 >> (x % 8));

            let first_stroke = distance_to_segment(px, py, 8.0, 8.5, 16.0, 23.5);
            let second_stroke = distance_to_segment(px, py, 24.0, 8.5, 16.0, 23.5);
            let stroke_distance = first_stroke.min(second_stroke);
            let offset = (y * ICON_SIZE + x) * 4;

            if stroke_distance <= 2.35 {
                let position = x as f32 / (ICON_SIZE - 1) as f32;
                let (red, green, blue) = if position < 0.5 {
                    let blend = position * 2.0;
                    (
                        0xff,
                        lerp_channel(0xf4, 0xd5, blend),
                        lerp_channel(0xc2, 0x4a, blend),
                    )
                } else {
                    let blend = (position - 0.5) * 2.0;
                    (
                        0xff,
                        lerp_channel(0xd5, 0xb3, blend),
                        lerp_channel(0x4a, 0x00, blend),
                    )
                };
                color[offset] = blue;
                color[offset + 1] = green;
                color[offset + 2] = red;
            } else if stroke_distance <= 3.05 {
                color[offset] = 0x29;
                color[offset + 1] = 0x25;
                color[offset + 2] = 0x23;
            } else {
                let shade = 0x4au8.saturating_sub(((y * 0x16) / 31) as u8);
                if radius >= 13.0 {
                    color[offset] = 0x69;
                    color[offset + 1] = 0x64;
                    color[offset + 2] = 0x60;
                } else {
                    color[offset] = shade.saturating_add(8);
                    color[offset + 1] = shade.saturating_add(3);
                    color[offset + 2] = shade;
                }
            }
            color[offset + 3] = 0xff;
        }
    }

    let created = CreateIcon(
        0,
        ICON_SIZE as i32,
        ICON_SIZE as i32,
        1,
        32,
        mask.as_ptr(),
        color.as_ptr(),
    );
    if created == 0 {
        return LoadIconW(0, IDI_APPLICATION as *const u16);
    }
    match APP_ICON.compare_exchange(0, created, Ordering::Relaxed, Ordering::Relaxed) {
        Ok(_) => created,
        Err(existing) => {
            DestroyIcon(created);
            existing
        }
    }
}

fn lerp_channel(start: u8, end: u8, amount: f32) -> u8 {
    (start as f32 + (end as f32 - start as f32) * amount).round() as u8
}

fn distance_to_segment(
    point_x: f32,
    point_y: f32,
    start_x: f32,
    start_y: f32,
    end_x: f32,
    end_y: f32,
) -> f32 {
    let segment_x = end_x - start_x;
    let segment_y = end_y - start_y;
    let length_squared = segment_x * segment_x + segment_y * segment_y;
    let projection = (((point_x - start_x) * segment_x + (point_y - start_y) * segment_y)
        / length_squared)
        .clamp(0.0, 1.0);
    let nearest_x = start_x + projection * segment_x;
    let nearest_y = start_y + projection * segment_y;
    let dx = point_x - nearest_x;
    let dy = point_y - nearest_y;
    (dx * dx + dy * dy).sqrt()
}

unsafe fn add_tray_icon(hwnd: Handle) -> bool {
    let mut data = tray_data(hwnd);
    data.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    data.callback_message = TRAY_CALLBACK;
    data.icon = app_icon();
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

unsafe fn register_taskbar_widget_class(instance: Handle) -> bool {
    let class_name = wide("VoltraTaskbarWidget");
    let class = WindowClass {
        style: 0,
        window_proc: Some(taskbar_widget_proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: app_icon(),
        cursor: LoadCursorW(0, IDI_APPLICATION as *const u16),
        background: 0,
        menu_name: null(),
        class_name: class_name.as_ptr(),
    };
    RegisterClassW(&class) != 0
}

unsafe fn ensure_taskbar_widget() -> bool {
    if !taskbar_widget_enabled() {
        destroy_taskbar_widget();
        return false;
    }
    let shell_class = wide("Shell_TrayWnd");
    let notify_class = wide("TrayNotifyWnd");
    let shell = FindWindowW(shell_class.as_ptr(), null());
    let notify = if shell == 0 {
        0
    } else {
        FindWindowExW(shell, 0, notify_class.as_ptr(), null())
    };
    if shell == 0 || notify == 0 {
        destroy_taskbar_widget();
        return false;
    }
    let overflow_button = find_overflow_button(notify);

    let current = TASKBAR_WIDGET
        .get()
        .map(|state| *state.lock().unwrap_or_else(|error| error.into_inner()))
        .unwrap_or(0);
    if current != 0 && IsWindow(current) != 0 && GetParent(current) == shell {
        if position_taskbar_widget(current, shell, notify, overflow_button) {
            return true;
        }
        destroy_taskbar_widget();
    } else if current != 0 {
        destroy_taskbar_widget();
    }

    let class_name = wide("VoltraTaskbarWidget");
    let title = wide("Voltra taskbar widget");
    let widget = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        0,
        0,
        1,
        1,
        0,
        0,
        APP_INSTANCE.load(Ordering::Relaxed),
        null(),
    );
    if widget == 0 {
        return false;
    }
    // Create the window in our process first, then attach it to Explorer.
    // CreateWindowExW with a cross-process child parent is rejected on some
    // Windows builds even though SetParent explicitly supports this case.
    let previous_parent = SetParent(widget, shell);
    // SetParent returns the previous parent. A null result is therefore also
    // a successful result when the popup did not have a parent before.
    if previous_parent == 0 && GetParent(widget) != shell {
        DestroyWindow(widget);
        return false;
    }
    let style = GetWindowLongPtrW(widget, GWL_STYLE) as u32;
    SetWindowLongPtrW(
        widget,
        GWL_STYLE,
        ((style & !WS_POPUP) | WS_CHILD | WS_VISIBLE) as isize,
    );
    if SetLayeredWindowAttributes(widget, COLOR_KEY, 255, LWA_COLORKEY) == 0
        || !position_taskbar_widget(widget, shell, notify, overflow_button)
    {
        DestroyWindow(widget);
        return false;
    }
    if let Some(state) = TASKBAR_WIDGET.get() {
        *state.lock().unwrap_or_else(|error| error.into_inner()) = widget;
    }
    InvalidateRect(widget, null(), 0);
    true
}

unsafe fn find_overflow_button(notify: Handle) -> Handle {
    let button_class = wide("Button");
    let direct = FindWindowExW(notify, 0, button_class.as_ptr(), null());
    if direct != 0 {
        return direct;
    }

    let pager_class = wide("SysPager");
    let pager = FindWindowExW(notify, 0, pager_class.as_ptr(), null());
    if pager == 0 {
        0
    } else {
        FindWindowExW(pager, 0, button_class.as_ptr(), null())
    }
}

unsafe fn position_taskbar_widget(
    widget: Handle,
    shell: Handle,
    notify: Handle,
    overflow_button: Handle,
) -> bool {
    let mut shell_rect: Rect = zeroed();
    let mut notify_rect: Rect = zeroed();
    if GetWindowRect(shell, &mut shell_rect) == 0 || GetWindowRect(notify, &mut notify_rect) == 0 {
        return false;
    }

    let taskbar_width = shell_rect.right - shell_rect.left;
    let taskbar_height = shell_rect.bottom - shell_rect.top;
    if taskbar_width <= taskbar_height.saturating_mul(2) || taskbar_height <= 0 {
        return false;
    }

    let dpi = GetDpiForWindow(shell).max(96) as i32;
    let minimum_width = 72_i32.saturating_mul(dpi) / 96;
    let maximum_width = (taskbar_width / 4).max(minimum_width);
    let width = desired_widget_width(dpi).min(maximum_width);
    let gap = TASKBAR_ITEM_GAP.saturating_mul(dpi) / 96;
    let anchor_left = if overflow_button != 0 {
        let mut button_rect: Rect = zeroed();
        if GetWindowRect(overflow_button, &mut button_rect) != 0 {
            button_rect.left
        } else {
            notify_rect.left + TASKBAR_TRAY_INSET.saturating_mul(dpi) / 96
        }
    } else {
        notify_rect.left + TASKBAR_TRAY_INSET.saturating_mul(dpi) / 96
    };
    let x = anchor_left - shell_rect.left - width - gap;
    if x < 0 {
        return false;
    }

    SetWindowPos(
        widget,
        0,
        x,
        0,
        width,
        taskbar_height,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    ) != 0
}

fn desired_widget_width(dpi: i32) -> i32 {
    let (item_kinds, character_count) = CURRENT_SNAPSHOT
        .get()
        .map(|state| {
            let snapshot = state.lock().unwrap_or_else(|error| error.into_inner());
            let kinds = snapshot.items.iter().map(|item| item.kind).collect();
            (kinds, snapshot.taskbar.chars().count() as i32)
        })
        .unwrap_or((Vec::new(), 8));
    let width_at_96_dpi = if item_kinds.is_empty() {
        character_count.saturating_mul(9).saturating_add(20)
    } else {
        7 + item_kinds
            .into_iter()
            .map(|kind| icon_width_at_96_dpi(kind) + 65)
            .sum::<i32>()
    };
    width_at_96_dpi.clamp(72, 600).saturating_mul(dpi) / 96
}

unsafe fn destroy_taskbar_widget() {
    let widget = TASKBAR_WIDGET
        .get()
        .map(|state| {
            let mut state = state.lock().unwrap_or_else(|error| error.into_inner());
            std::mem::replace(&mut *state, 0)
        })
        .unwrap_or(0);
    if widget != 0 && IsWindow(widget) != 0 {
        DestroyWindow(widget);
    }
}

unsafe fn invalidate_taskbar_widget() {
    let widget = TASKBAR_WIDGET
        .get()
        .map(|state| *state.lock().unwrap_or_else(|error| error.into_inner()))
        .unwrap_or(0);
    if widget != 0 && IsWindow(widget) != 0 {
        InvalidateRect(widget, null(), 0);
    }
}

unsafe extern "system" fn taskbar_widget_proc(
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_PAINT => {
            paint_taskbar_widget(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
            let owner = APP_WINDOW.load(Ordering::Relaxed);
            if owner != 0 {
                SendMessageW(owner, WM_COMMAND, CMD_OPEN, 0);
            }
            0
        }
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            let owner = APP_WINDOW.load(Ordering::Relaxed);
            if owner != 0 {
                SendMessageW(owner, WM_CONTEXTMENU, 0, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

unsafe fn paint_taskbar_widget(hwnd: Handle) {
    let mut paint: PaintStruct = zeroed();
    let device_context = BeginPaint(hwnd, &mut paint);
    if device_context == 0 {
        return;
    }

    let mut rect: Rect = zeroed();
    GetClientRect(hwnd, &mut rect);
    let background = CreateSolidBrush(COLOR_KEY);
    if background != 0 {
        FillRect(device_context, &rect, background);
        DeleteObject(background);
    }

    let (items, fallback_text) = CURRENT_SNAPSHOT
        .get()
        .map(|state| {
            let snapshot = state.lock().unwrap_or_else(|error| error.into_inner());
            (snapshot.items.clone(), snapshot.taskbar.clone())
        })
        .unwrap_or_else(|| (Vec::new(), "Voltra".into()));
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let font_height = -(15_i32.saturating_mul(dpi) / 96);
    let face = wide("Segoe UI");
    let font = CreateFontW(
        font_height,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        face.as_ptr(),
    );
    let previous_font = if font == 0 {
        0
    } else {
        SelectObject(device_context, font)
    };
    SetBkMode(device_context, TRANSPARENT);
    if items.is_empty() {
        let text = wide(&fallback_text);
        SetTextColor(device_context, TEXT_COLOR);
        DrawTextW(
            device_context,
            text.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    } else {
        let icon_size = (18_i32.saturating_mul(dpi) / 96).max(14);
        let gap = (7_i32.saturating_mul(dpi) / 96).max(5);
        let mut x = (7_i32.saturating_mul(dpi) / 96).max(5);
        let y = ((rect.bottom - rect.top - icon_size) / 2).max(0);
        for (index, item) in items.iter().enumerate() {
            let color = item_color(*item);
            let icon_width = icon_width_at_96_dpi(item.kind).saturating_mul(dpi) / 96;
            let label_width = (45_i32.saturating_mul(dpi) / 96).max(38);
            let item_width = icon_width + gap + label_width + gap + 3;
            let remaining = items.len() - index;
            let overflow_width = (38_i32.saturating_mul(dpi) / 96).max(32);
            if x + item_width > rect.right
                || (remaining > 1 && x + item_width + overflow_width > rect.right)
            {
                let overflow = wide(&format!("+{remaining}"));
                let mut overflow_rect = Rect {
                    left: x,
                    top: 0,
                    right: rect.right,
                    bottom: rect.bottom,
                };
                SetTextColor(device_context, SECONDARY_TEXT_COLOR);
                DrawTextW(
                    device_context,
                    overflow.as_ptr(),
                    -1,
                    &mut overflow_rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                break;
            }

            draw_device_icon(device_context, *item, x, y, icon_width, icon_size, color);
            let label = item
                .percentage
                .map_or_else(|| "?".to_string(), |value| format!("{value}%"));
            let mut label_rect = Rect {
                left: x + icon_width + gap,
                top: 0,
                right: x + icon_width + gap + label_width,
                bottom: rect.bottom,
            };
            SetTextColor(device_context, color);
            let text = wide(&label);
            DrawTextW(
                device_context,
                text.as_ptr(),
                -1,
                &mut label_rect,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            x += item_width;
        }
    }
    if previous_font != 0 {
        SelectObject(device_context, previous_font);
    }
    if font != 0 {
        DeleteObject(font);
    }
    EndPaint(hwnd, &paint);
}

const DT_LEFT: u32 = 0x0000;

fn item_color(item: TaskbarItem) -> u32 {
    if item.charging && charging_highlight_enabled() {
        CHARGING_COLOR
    } else if item.percentage.is_some_and(|value| value <= 15) {
        LOW_BATTERY_COLOR
    } else {
        TEXT_COLOR
    }
}

fn icon_width_at_96_dpi(kind: DeviceKind) -> i32 {
    match kind {
        DeviceKind::Headphones | DeviceKind::Earbuds => 22,
        DeviceKind::Keyboard => 27,
        _ => 18,
    }
}

unsafe fn draw_device_icon(
    device_context: Handle,
    item: TaskbarItem,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    color: u32,
) {
    let pen_width = (height / 10).max(1);
    let pen = CreatePen(PS_SOLID, pen_width, color);
    if pen == 0 {
        return;
    }
    let previous_pen = SelectObject(device_context, pen);
    let null_brush = GetStockObject(NULL_BRUSH);
    let previous_brush = if null_brush == 0 {
        0
    } else {
        SelectObject(device_context, null_brush)
    };
    match item.kind {
        DeviceKind::Mouse => {
            let x0 = left + width / 5;
            let x1 = left + width * 4 / 5;
            // RoundRect excludes the right edge. Center on the painted pixels.
            let wheel = x0 + (x1 - x0 - 1) / 2;
            RoundRect(
                device_context,
                x0,
                top,
                x1,
                top + height,
                width / 2,
                width / 2,
            );
            MoveToEx(device_context, wheel, top + height / 6, null_mut());
            LineTo(device_context, wheel, top + height / 3);
        }
        DeviceKind::Keyboard => {
            RoundRect(
                device_context,
                left,
                top + height / 5,
                left + width,
                top + height * 4 / 5,
                height / 4,
                height / 4,
            );
            draw_keyboard_keys(device_context, left, top, width, height, color);
        }
        DeviceKind::Headphones | DeviceKind::Earbuds => {
            let middle_y = top + height / 2;
            Arc(
                device_context,
                left + width / 8,
                top,
                left + width * 7 / 8,
                top + height,
                left + width * 7 / 8,
                middle_y,
                left + width / 8,
                middle_y,
            );
            RoundRect(
                device_context,
                left + width / 10,
                middle_y,
                left + width / 3,
                top + height * 9 / 10,
                width / 6,
                width / 6,
            );
            RoundRect(
                device_context,
                left + width * 2 / 3,
                middle_y,
                left + width * 9 / 10,
                top + height * 9 / 10,
                width / 6,
                width / 6,
            );
        }
        DeviceKind::Gamepad => {
            RoundRect(
                device_context,
                left,
                top + height / 4,
                left + width,
                top + height * 3 / 4,
                height / 3,
                height / 3,
            );
            MoveToEx(
                device_context,
                left + width / 4,
                top + height / 2,
                null_mut(),
            );
            LineTo(device_context, left + width * 2 / 5, top + height / 2);
            MoveToEx(
                device_context,
                left + width * 13 / 40,
                top + height * 3 / 8,
                null_mut(),
            );
            LineTo(device_context, left + width * 13 / 40, top + height * 5 / 8);
            Ellipse(
                device_context,
                left + width * 3 / 5,
                top + height * 3 / 8,
                left + width * 3 / 5 + height / 7,
                top + height * 3 / 8 + height / 7,
            );
        }
        DeviceKind::Speaker => {
            Rectangle(
                device_context,
                left + width / 6,
                top + height / 3,
                left + width / 2,
                top + height * 2 / 3,
            );
            MoveToEx(
                device_context,
                left + width / 2,
                top + height / 3,
                null_mut(),
            );
            LineTo(device_context, left + width * 4 / 5, top + height / 6);
            MoveToEx(
                device_context,
                left + width / 2,
                top + height * 2 / 3,
                null_mut(),
            );
            LineTo(device_context, left + width * 4 / 5, top + height * 5 / 6);
        }
        _ => {
            RoundRect(
                device_context,
                left + width / 6,
                top + height / 5,
                left + width * 5 / 6,
                top + height * 4 / 5,
                height / 8,
                height / 8,
            );
            MoveToEx(
                device_context,
                left + width * 5 / 6,
                top + height / 3,
                null_mut(),
            );
            LineTo(
                device_context,
                left + width * 5 / 6 + height / 8,
                top + height / 3,
            );
        }
    }
    if previous_brush != 0 {
        SelectObject(device_context, previous_brush);
    }
    SelectObject(device_context, previous_pen);
    DeleteObject(pen);
}

unsafe fn draw_keyboard_keys(
    device_context: Handle,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    color: u32,
) {
    let brush = CreateSolidBrush(color);
    if brush == 0 {
        return;
    }
    let previous_brush = SelectObject(device_context, brush);
    let key = (height / 9).max(2);
    let start_x = left + width / 5;
    let step = (width / 6).max(key + 1);
    let top_y = top + height * 2 / 5;
    for column in 0..4 {
        let x = start_x + column * step;
        RoundRect(device_context, x, top_y, x + key, top_y + key, key, key);
    }
    let bottom_y = top + height * 3 / 5;
    for column in 0..3 {
        let x = start_x + column * step;
        RoundRect(
            device_context,
            x,
            bottom_y,
            x + key,
            bottom_y + key,
            key,
            key,
        );
    }
    RoundRect(
        device_context,
        start_x + 3 * step,
        bottom_y,
        left + width * 4 / 5,
        bottom_y + key,
        key,
        key,
    );
    SelectObject(device_context, previous_brush);
    DeleteObject(brush);
}

fn set_tip(data: &mut NotifyIconData) {
    let summary = CURRENT_SNAPSHOT
        .get()
        .map(|state| {
            state
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .summary
                .clone()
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
