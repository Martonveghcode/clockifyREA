use super::WebsiteActivity;
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::Path, ptr};
use windows::{
    core::Interface,
    Win32::{
        Foundation::{LRESULT, WPARAM},
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
        UI::Accessibility::{IAccessible, ObjectFromLresult, ROLE_SYSTEM_DOCUMENT},
    },
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, RECT},
    Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::WindowsAndMessaging::{
        EnumChildWindows, GetClassNameW, GetForegroundWindow, GetWindowRect,
        GetWindowThreadProcessId, IsWindow, IsWindowVisible, SendMessageTimeoutW, OBJID_CLIENT,
        SMTO_ABORTIFHUNG, SMTO_BLOCK, WM_GETOBJECT,
    },
};

#[derive(Default)]
pub(crate) struct Browser {
    process: Option<(u32, bool)>,
    last_window: Option<HWND>,
    com: Option<Com>,
}

impl Browser {
    pub(super) fn active_tab(&mut self) -> WebsiteActivity {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return self.outside_browser();
        }

        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        let is_gx = match self.process {
            Some((last_pid, is_gx)) if last_pid == pid => is_gx,
            _ => {
                let is_gx = pid != std::process::id() && is_opera_gx(pid);
                self.process = Some((pid, is_gx));
                is_gx
            }
        };
        if !is_gx {
            return self.outside_browser();
        }
        self.last_window = Some(hwnd);
        if self.com.is_none() {
            self.com = Com::new().ok();
        }
        if self.com.is_some() {
            if let Some(url) = selected_document_url(hwnd) {
                if unsafe { GetForegroundWindow() } == hwnd {
                    return WebsiteActivity::document(&url);
                }
            }
        }
        WebsiteActivity::Unobserved
    }

    fn outside_browser(&mut self) -> WebsiteActivity {
        if self
            .last_window
            .is_some_and(|window| unsafe { IsWindow(window) } == 0)
        {
            self.last_window = None;
            WebsiteActivity::Tab(None)
        } else {
            WebsiteActivity::Unobserved
        }
    }
}

fn is_opera_gx(pid: u32) -> bool {
    let mut path = vec![0u16; 32768];
    let mut length = path.len() as u32;
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return false;
    }
    let found = unsafe {
        let found = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
        CloseHandle(process);
        found
    };
    if found == 0 {
        return false;
    }
    path.truncate(length as usize);
    let name = OsString::from_wide(&path);
    if !Path::new(&name)
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("opera.exe"))
    {
        return false;
    }
    path.push(0);
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), ptr::null_mut()) };
    if size == 0 {
        return false;
    }
    let mut version = vec![0u32; (size as usize).div_ceil(4)];
    if unsafe { GetFileVersionInfoW(path.as_ptr(), 0, size, version.as_mut_ptr().cast()) } == 0 {
        return false;
    }
    let query = |key: &str| {
        let key: Vec<_> = key.encode_utf16().chain([0]).collect();
        let mut value = ptr::null_mut();
        let mut len = 0;
        let found =
            unsafe { VerQueryValueW(version.as_ptr().cast(), key.as_ptr(), &mut value, &mut len) };
        (found != 0 && !value.is_null()).then_some((value.cast::<u16>(), len as usize))
    };
    let Some((table, bytes)) = query(r"\VarFileInfo\Translation") else {
        return false;
    };
    unsafe { std::slice::from_raw_parts(table, bytes / 2) }
        .chunks_exact(2)
        .any(|translation| {
            let key = format!(
                r"\StringFileInfo\{:04x}{:04x}\ProductName",
                translation[0], translation[1]
            );
            query(&key).is_some_and(|(product, len)| {
                String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(product, len) })
                    .starts_with("Opera GX")
            })
        })
}

struct Com;

impl Com {
    fn new() -> windows::core::Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

#[derive(Default)]
struct Renderers {
    window: RECT,
    visible: Vec<(i64, HWND)>,
}

fn selected_document_url(window: HWND) -> Option<String> {
    let mut renderers = Renderers::default();
    unsafe {
        if GetWindowRect(window, &mut renderers.window) == 0 {
            return None;
        }
        EnumChildWindows(
            window,
            Some(find_renderer),
            &mut renderers as *mut Renderers as LPARAM,
        );
    }
    // GX also creates offscreen renderers for browser chrome. Prefer the largest
    // document contained by the foreground window, keeping Z order for ties.
    renderers
        .visible
        .sort_by_key(|&(area, _)| std::cmp::Reverse(area));
    renderers
        .visible
        .into_iter()
        .find_map(|(_, hwnd)| document_url(hwnd))
}

unsafe extern "system" fn find_renderer(hwnd: HWND, data: LPARAM) -> i32 {
    const RENDERER_CLASS: &str = "Chrome_RenderWidgetHostHWND";
    let mut class = [0u16; 32];
    let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) } as usize;
    if !class[..len]
        .iter()
        .copied()
        .eq(RENDERER_CLASS.encode_utf16())
        || unsafe { IsWindowVisible(hwnd) } == 0
    {
        return 1;
    }
    let renderers = unsafe { &mut *(data as *mut Renderers) };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) } != 0
        && rect.left >= renderers.window.left
        && rect.top >= renderers.window.top
        && rect.right <= renderers.window.right
        && rect.bottom <= renderers.window.bottom
        && rect.right > rect.left
        && rect.bottom > rect.top
    {
        let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
        renderers.visible.push((area, hwnd));
    }
    1
}

fn document_url(hwnd: HWND) -> Option<String> {
    let mut result = 0;
    let mut raw = ptr::null_mut();
    let document = unsafe {
        // Use the renderer root's committed document URL. Address-bar edits
        // and controls supplied by the web page are outside this lookup.
        if SendMessageTimeoutW(
            hwnd,
            WM_GETOBJECT,
            0,
            OBJID_CLIENT as LPARAM,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            500,
            &mut result,
        ) == 0
            || result == 0
        {
            return None;
        }
        ObjectFromLresult(
            LRESULT(result as isize),
            &IAccessible::IID,
            WPARAM(0),
            &mut raw,
        )
        .ok()?;
        if raw.is_null() {
            return None;
        }
        IAccessible::from_raw(raw)
    };
    let child_self = 0.into();
    let role = unsafe { document.get_accRole(&child_self).ok()? };
    if i32::try_from(&role).ok()? != ROLE_SYSTEM_DOCUMENT as i32 {
        return None;
    }
    let url = unsafe { document.get_accValue(&child_self).ok()? };
    (!url.is_empty()).then(|| url.to_string())
}
