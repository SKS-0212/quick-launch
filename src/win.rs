//! Everything that talks to Windows directly: the global hotkey, the tray icon,
//! single instance, "start with Windows" and opening files.
//!
//! These calls are C functions, so they are `unsafe`: Rust cannot check them.
//! The rule in this file is that no `unsafe` leaves it. The functions marked
//! `pub` are ordinary safe Rust.

use crate::hotkey::Hotkey;
use crate::icon;
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowExW, FindWindowW,
    GetCursorPos, GetMessageW, GetWindowThreadProcessId, MB_ICONERROR, MB_OK, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, MSG, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SW_SHOWNORMAL, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY, WM_HOTKEY,
    WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};

const WINDOW_CLASS: &str = "QuickLaunchMessages";
const MUTEX_NAME: &str = "QuickLaunchSingleInstance";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "QuickLaunch";

/// Sent by the tray icon when the mouse is used on it.
const WM_TRAY: u32 = WM_APP + 1;
/// Sent by a second copy of the program, asking the first one to show itself.
const WM_SHOW_REQUEST: u32 = WM_APP + 2;

const HOTKEY_ID: i32 = 1;
const TRAY_ID: u32 = 1;

const MENU_SHOW: usize = 1;
const MENU_RESCAN: usize = 2;
const MENU_SETTINGS: usize = 3;
const MENU_AUTOSTART: usize = 4;
const MENU_QUIT: usize = 5;

/// What the user asked for through the hotkey or the tray icon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SystemEvent {
    Toggle,
    Show,
    Rescan,
    Settings,
    Quit,
}

/// Windows wants UTF-16 text that ends in a zero.
fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

/// The roots of the built-in drives, such as `C:\`. USB sticks, discs and
/// network drives are left out, because searching them can be very slow.
pub fn fixed_drives() -> Vec<PathBuf> {
    const DRIVE_FIXED: u32 = 3;
    // SAFETY: takes no pointers and only reads the system's drive list.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|bit| mask & (1 << bit) != 0)
        .map(|bit| format!("{}:\\", char::from(b'A' + bit)))
        .filter(|root| {
            let name = wide(root);
            // SAFETY: the name is zero terminated and outlives the call.
            unsafe { GetDriveTypeW(name.as_ptr()) == DRIVE_FIXED }
        })
        .map(PathBuf::from)
        .collect()
}

/// Opens a file, folder or address the way a double click would.
pub fn shell_open(path: &Path) -> std::io::Result<()> {
    let verb = wide("open");
    let file = wide(path);
    // SAFETY: both strings are zero terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    // By an old convention, values above 32 mean success.
    if result as isize > 32 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

pub fn error_box(message: &str) {
    let text = wide(message);
    let title = wide("Quick Launch");
    // SAFETY: both strings are zero terminated and outlive the call.
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Returns true if this is the only copy running. Otherwise it asks the other
/// copy to show its window and returns false.
pub fn claim_single_instance() -> bool {
    let name = wide(MUTEX_NAME);
    let class = wide(WINDOW_CLASS);
    // SAFETY: the strings are zero terminated. The mutex is deliberately never
    // closed: Windows releases it when the program ends.
    unsafe {
        CreateMutexW(null(), 0, name.as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        let other = FindWindowW(class.as_ptr(), null());
        if !other.is_null() {
            let mut process = 0;
            GetWindowThreadProcessId(other, &mut process);
            // Lets the other copy bring its window to the front.
            AllowSetForegroundWindow(process);
            PostMessageW(other, WM_SHOW_REQUEST, 0, 0);
        }
    }
    false
}

/// Asks Windows 11 to round the corners of this program's window.
pub fn round_corners(title: &str) {
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: u32 = 2;
    let title = wide(title);
    let mut window: HWND = null_mut();
    let preference = DWMWCP_ROUND;
    // SAFETY: the title outlives the calls, and the attribute pointer refers to
    // a value of the size that is passed. Older Windows ignores the request.
    unsafe {
        loop {
            window = FindWindowExW(null_mut(), window, null(), title.as_ptr());
            if window.is_null() {
                return;
            }
            let mut process = 0;
            GetWindowThreadProcessId(window, &mut process);
            // Another program could have a window with the same title.
            if process == GetCurrentProcessId() {
                DwmSetWindowAttribute(
                    window,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&raw const preference).cast(),
                    size_of::<u32>() as u32,
                );
            }
        }
    }
}

/// The package's family name when running as a Microsoft Store (MSIX) app, and
/// `None` for the installer and zip versions.
pub fn package_family() -> Option<String> {
    let mut name = [0u16; 256];
    let mut length = name.len() as u32;
    // SAFETY: `length` says how many characters `name` has room for.
    let status = unsafe { GetCurrentPackageFamilyName(&mut length, name.as_mut_ptr()) };
    if status != ERROR_SUCCESS {
        return None;
    }
    // The returned length counts the ending zero.
    let used = (length as usize).saturating_sub(1);
    Some(String::from_utf16_lossy(&name[..used]))
}

/// The command Windows runs at sign in.
fn autostart_command(program: &Path) -> String {
    format!("\"{}\" --hidden", program.display())
}

pub fn starts_with_windows() -> bool {
    let key = wide(RUN_KEY);
    let value = wide(RUN_VALUE);
    // SAFETY: only asks whether the value exists, so no buffer is passed.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    status == ERROR_SUCCESS
}

/// Adds or removes the "start with Windows" entry for the current user. It is
/// only ever changed when the user picks it in the tray menu.
pub fn set_start_with_windows(enabled: bool) -> std::io::Result<()> {
    let key = wide(RUN_KEY);
    let value = wide(RUN_VALUE);
    let status = if enabled {
        let command = wide(autostart_command(&std::env::current_exe()?));
        // SAFETY: the length is in bytes and includes the ending zero.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        }
    } else {
        // SAFETY: both strings are zero terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) }
    };

    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(status as i32))
    }
}

/// What the message thread needs while handling a message.
struct Shared {
    sender: Sender<SystemEvent>,
    /// Wakes the window so it reads the event.
    notify: Box<dyn Fn()>,
    /// The message Explorer sends after it restarts and forgets all icons.
    taskbar_created: u32,
}

thread_local! {
    static SHARED: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

fn emit(event: SystemEvent) {
    SHARED.with_borrow(|shared| {
        if let Some(shared) = shared {
            // Fails only while the program is closing.
            let _ = shared.sender.send(event);
            (shared.notify)();
        }
    });
}

fn tray_data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: TRAY_ID,
        ..Default::default()
    }
}

/// # Safety
/// `window` must be a live window owned by this thread.
unsafe fn add_tray_icon(window: HWND) {
    // Windows wants blue, green, red, alpha; the icon is drawn as red first.
    let mut pixels = icon::rgba();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    // One bit per pixel; all zero means "use the alpha channel everywhere".
    let mask = [0u8; icon::SIZE * icon::SIZE / 8];

    let mut data = tray_data(window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    for (slot, unit) in data.szTip.iter_mut().zip(wide("Quick Launch")) {
        *slot = unit;
    }
    // SAFETY: both buffers have the size that a 32 x 32, 32 bit icon needs.
    unsafe {
        data.hIcon = CreateIcon(
            null_mut(),
            icon::SIZE as i32,
            icon::SIZE as i32,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr(),
        );
        Shell_NotifyIconW(NIM_ADD, &data);
    }
}

/// # Safety
/// `window` must be a live window owned by this thread.
unsafe fn show_tray_menu(window: HWND) {
    // A Store app may not write the startup entry itself. Windows lists it
    // under Startup apps, where the user switches it on.
    let packaged = package_family().is_some();
    let autostart = !packaged && starts_with_windows();
    let autostart_flags = if autostart {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    };
    let autostart_label = if packaged {
        "Startup settings"
    } else {
        "Start with Windows"
    };

    // SAFETY: the menu is created, used and destroyed here, and every label is
    // alive during the call that copies it.
    let choice = unsafe {
        let menu = CreatePopupMenu();
        let add = |flags, id, label: &str| {
            let label = wide(label);
            AppendMenuW(menu, flags, id, label.as_ptr());
        };
        add(MF_STRING, MENU_SHOW, "Show");
        add(MF_STRING, MENU_RESCAN, "Rescan");
        add(MF_STRING, MENU_SETTINGS, "Settings");
        add(autostart_flags, MENU_AUTOSTART, autostart_label);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(MF_STRING, MENU_QUIT, "Quit");

        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        // Without this the menu stays open after clicking somewhere else.
        SetForegroundWindow(window);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            0,
            window,
            null(),
        );
        DestroyMenu(menu);
        choice as usize
    };

    match choice {
        MENU_SHOW => emit(SystemEvent::Show),
        MENU_RESCAN => emit(SystemEvent::Rescan),
        MENU_SETTINGS => emit(SystemEvent::Settings),
        MENU_AUTOSTART => {
            let result = if packaged {
                shell_open(Path::new("ms-settings:startupapps"))
            } else {
                set_start_with_windows(!autostart)
            };
            if let Err(e) = result {
                error_box(&format!("Could not change the startup setting: {e}"));
            }
        }
        MENU_QUIT => emit(SystemEvent::Quit),
        _ => {}
    }
}

/// Windows calls this for every message sent to the hidden window.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_created = SHARED.with_borrow(|shared| shared.as_ref().map(|s| s.taskbar_created));

    // SAFETY: Windows passes a live window that belongs to this thread.
    unsafe {
        match message {
            WM_HOTKEY => emit(SystemEvent::Toggle),
            WM_SHOW_REQUEST => emit(SystemEvent::Show),
            // The mouse event is in the low part of `lparam`.
            WM_TRAY => match (lparam as u32) & 0xffff {
                WM_LBUTTONUP => emit(SystemEvent::Show),
                WM_RBUTTONUP => show_tray_menu(window),
                _ => {}
            },
            WM_CLOSE => {
                DestroyWindow(window);
            }
            WM_DESTROY => {
                Shell_NotifyIconW(NIM_DELETE, &tray_data(window));
                UnregisterHotKey(window, HOTKEY_ID);
                PostQuitMessage(0);
            }
            other if Some(other) == taskbar_created => add_tray_icon(window),
            other => return DefWindowProcW(window, other, wparam, lparam),
        }
    }
    0
}

/// The hidden window that receives the hotkey and tray messages. Dropping it
/// removes the icon and ends its thread.
pub struct Tray {
    window: isize,
    thread: Option<JoinHandle<()>>,
    /// False when another program already uses the hotkey.
    pub hotkey_works: bool,
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: posting a message is safe even if the window is already gone.
        unsafe {
            PostMessageW(self.window as HWND, WM_CLOSE, 0, 0);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Starts the thread that listens for the hotkey and the tray icon.
pub fn start_tray(
    hotkey: Hotkey,
    sender: Sender<SystemEvent>,
    notify: impl Fn() + Send + 'static,
) -> Result<Tray, String> {
    let (ready_sender, ready) = mpsc::channel();

    let thread = thread::spawn(move || {
        let class = wide(WINDOW_CLASS);
        let taskbar_message = wide("TaskbarCreated");
        // SAFETY: the strings and the class description outlive their use, and
        // the window is only touched by this thread, which also runs its loop.
        unsafe {
            let instance = GetModuleHandleW(null());
            let taskbar_created = RegisterWindowMessageW(taskbar_message.as_ptr());
            SHARED.set(Some(Shared {
                sender,
                notify: Box::new(notify),
                taskbar_created,
            }));

            let description = WNDCLASSW {
                lpfnWndProc: Some(window_procedure),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&description);

            // Never shown. It exists only to receive messages.
            let window = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                let _ = ready_sender.send(None);
                return;
            }

            let hotkey_works = RegisterHotKey(
                window,
                HOTKEY_ID,
                hotkey.modifiers | MOD_NOREPEAT,
                hotkey.key,
            ) != 0;
            add_tray_icon(window);
            let _ = ready_sender.send(Some((window as isize, hotkey_works)));

            // The message loop: wait for a message, hand it to the procedure.
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    });

    match ready.recv() {
        Ok(Some((window, hotkey_works))) => Ok(Tray {
            window,
            thread: Some(thread),
            hotkey_works,
        }),
        _ => Err("Windows did not create the tray window".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_drive_is_a_fixed_drive() {
        let system = std::env::var("SystemDrive").unwrap();

        assert!(fixed_drives().contains(&PathBuf::from(format!("{system}\\"))));
    }

    #[test]
    fn tests_do_not_run_as_a_store_package() {
        assert_eq!(package_family(), None);
    }

    #[test]
    fn wide_text_ends_in_zero() {
        assert_eq!(wide("ab"), [97, 98, 0]);
    }

    #[test]
    fn autostart_command_quotes_the_path() {
        let command = autostart_command(Path::new(r"C:\My Apps\quick-launch.exe"));

        assert_eq!(command, r#""C:\My Apps\quick-launch.exe" --hidden"#);
    }
}
