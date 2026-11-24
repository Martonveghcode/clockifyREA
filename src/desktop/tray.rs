use anyhow::{bail, Result};
use std::{cell::Cell, ptr};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
                NIN_SELECT, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetSystemMetrics, LoadImageW,
                PostMessageW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu,
                IMAGE_ICON, LR_SHARED, MF_STRING, SM_CXSMICON, SM_CYSMICON, TPM_NONOTIFY,
                TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CONTEXTMENU, WM_LBUTTONUP, WM_NULL,
            },
        },
    },
};

const TRAY_MESSAGE: u32 = WM_APP + 51;
const SUBCLASS_ID: usize = 1;
const KEY_SELECT: u32 = NIN_SELECT | 1;
const OPEN: usize = 1;
const QUIT: usize = 2;

pub(super) enum Action {
    Open,
    Quit,
}

pub(super) struct Tray(Box<State>);

struct State {
    icon: NOTIFYICONDATAW,
    shell_restarted: u32,
    added: Cell<bool>,
    on_action: Box<dyn Fn(Action)>,
}

impl Tray {
    pub(super) fn new(hwnd: HWND, on_action: impl Fn(Action) + 'static) -> Result<Self> {
        let icon = unsafe {
            LoadImageW(
                GetModuleHandleW(ptr::null()),
                ptr::without_provenance(1), // The icon's integer resource ID in build.rs.
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            )
        };
        if icon.is_null() {
            bail!("Could not load the clockifyREA tray icon");
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TRAY_MESSAGE,
            hIcon: icon,
            ..Default::default()
        };
        for (slot, ch) in data.szTip.iter_mut().zip("clockifyREA".encode_utf16()) {
            *slot = ch;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let state = Box::new(State {
            icon: data,
            shell_restarted: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            added: Cell::new(false),
            on_action: Box::new(on_action),
        });
        if unsafe {
            SetWindowSubclass(
                hwnd,
                Some(window_proc),
                SUBCLASS_ID,
                &*state as *const State as usize,
            )
        } == 0
        {
            bail!("Could not register the clockifyREA tray controls");
        }
        state.ensure_icon();
        Ok(Self(state))
    }

    pub(super) fn ensure_icon(&self) -> bool {
        self.0.ensure_icon()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.0.icon.hWnd, Some(window_proc), SUBCLASS_ID);
            Shell_NotifyIconW(NIM_DELETE, &self.0.icon);
        }
    }
}

impl State {
    fn ensure_icon(&self) -> bool {
        if !self.added.get() {
            self.added
                .set(unsafe { Shell_NotifyIconW(NIM_ADD, &self.icon) } != 0);
            if self.added.get() {
                unsafe { Shell_NotifyIconW(NIM_SETVERSION, &self.icon) };
            }
        }
        self.added.get()
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    state: usize,
) -> LRESULT {
    // Tray owns this allocation and removes the subclass before freeing it.
    let tray = unsafe { &*(state as *const State) };
    if message == TRAY_MESSAGE {
        let action = match lparam as u32 & 0xffff {
            NIN_SELECT | KEY_SELECT | WM_LBUTTONUP => Some(Action::Open),
            WM_CONTEXTMENU => {
                let x = wparam as i16 as i32;
                let y = (wparam >> 16) as i16 as i32;
                context_menu(hwnd, x, y)
            }
            _ => None,
        };
        if let Some(action) = action {
            (tray.on_action)(action);
        }
        return 0;
    }
    if message == tray.shell_restarted && message != 0 {
        tray.added.set(false);
        tray.ensure_icon();
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

fn context_menu(hwnd: HWND, x: i32, y: i32) -> Option<Action> {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        AppendMenuW(menu, MF_STRING, OPEN, w!("Open clockifyREA"));
        AppendMenuW(menu, MF_STRING, QUIT, w!("Quit clockifyREA"));
        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_NONOTIFY | TPM_RETURNCMD | TPM_RIGHTBUTTON,
            x,
            y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match selected {
            OPEN => Some(Action::Open),
            QUIT => Some(Action::Quit),
            _ => None,
        }
    }
}
