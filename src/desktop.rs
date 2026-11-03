use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::{
    fs::{File, OpenOptions},
    path::Path,
    sync::mpsc,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
impl Bounds {
    pub fn json(self) -> Value {
        json!({"x":self.x,"y":self.y,"width":self.width,"height":self.height})
    }
    pub fn parse(v: &Value) -> Result<Self> {
        let get = |key: &str| {
            v[key]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(|| anyhow::anyhow!("Invalid window bounds"))
        };
        let b = Self {
            x: get("x")?,
            y: get("y")?,
            width: get("width")?,
            height: get("height")?,
        };
        if b.width <= 0
            || b.height <= 0
            || b.width > 30000
            || b.height > 30000
            || b.x.unsigned_abs() > 100000
            || b.y.unsigned_abs() > 100000
        {
            bail!("Invalid window bounds");
        }
        Ok(b)
    }
}
#[derive(Clone, Copy)]
pub struct Monitor {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub primary: bool,
}
pub fn launch_bounds(screens: &[Monitor], compact: bool) -> Bounds {
    let fallback = Monitor {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 720,
        primary: true,
    };
    let s = screens
        .iter()
        .filter(|s| s.bottom - s.top > s.right - s.left)
        .max_by_key(|s| s.left)
        .or_else(|| screens.iter().find(|s| s.primary))
        .or(screens.first())
        .unwrap_or(&fallback);
    let (w, h) = if compact { (400, 620) } else { (1160, 820) };
    let width = w.min((s.right - s.left - 12).max(1));
    let height = h.min((s.bottom - s.top - 24).max(1));
    Bounds {
        x: s.left + 6,
        y: s.bottom - height - 16,
        width,
        height,
    }
}
pub fn resized_bounds(b: Bounds, dx: i32, dy: i32, edge: &str) -> Result<Bounds> {
    if !["n", "s", "e", "w", "ne", "nw", "se", "sw"].contains(&edge) {
        bail!("Invalid resize edge");
    }
    let (dx, dy) = (dx.clamp(-10000, 10000), dy.clamp(-10000, 10000));
    let mut r = b;
    if edge.contains('e') || edge.contains('w') {
        r.width = (b.width + if edge.contains('w') { -dx } else { dx }).max(320);
        if edge.contains('w') {
            r.x = b.x + b.width - r.width;
        }
    }
    if edge.contains('n') || edge.contains('s') {
        r.height = (b.height + if edge.contains('n') { -dy } else { dy }).max(380);
        if edge.contains('n') {
            r.y = b.y + b.height - r.height;
        }
    }
    Ok(r)
}
pub fn instance_lock(dir: &Path) -> Result<Option<File>> {
    std::fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("desktop-rust.lock"))?;
    match fs2::FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(Some(file)),
        Err(e) if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub struct Command {
    pub action: String,
    pub payload: Value,
    pub reply: mpsc::SyncSender<std::result::Result<Value, String>>,
}
pub type Bridge = std::sync::Arc<dyn Fn(Command) -> bool + Send + Sync>;
pub fn call(bridge: &Bridge, action: &str, payload: Value) -> Result<Value> {
    let (tx, rx) = mpsc::sync_channel(1);
    if !bridge(Command {
        action: action.to_owned(),
        payload,
        reply: tx,
    }) {
        bail!("Desktop window is closed");
    }
    rx.recv_timeout(Duration::from_secs(3))?
        .map_err(anyhow::Error::msg)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use tao::{
        dpi::{PhysicalPosition, PhysicalSize},
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::{Window, WindowBuilder},
    };
    use windows_sys::Win32::{
        Foundation::{LPARAM, RECT},
        Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
    };

    pub fn monitors() -> Vec<Monitor> {
        unsafe extern "system" fn collect(
            handle: HMONITOR,
            _: HDC,
            _: *mut RECT,
            data: LPARAM,
        ) -> windows_sys::core::BOOL {
            let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if unsafe { GetMonitorInfoW(handle, &mut info) } != 0 {
                let out = unsafe { &mut *(data as *mut Vec<Monitor>) };
                let r = info.rcWork;
                out.push(Monitor {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                    primary: info.dwFlags & 1 != 0,
                });
            }
            1
        }
        let mut out = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(collect),
                &mut out as *mut _ as LPARAM,
            );
        }
        out
    }
    fn bounds(w: &Window) -> Bounds {
        let p = w.outer_position().unwrap_or(PhysicalPosition::new(0, 0));
        let s = w.outer_size();
        Bounds {
            x: p.x,
            y: p.y,
            width: s.width as i32,
            height: s.height as i32,
        }
    }
    fn set_bounds(w: &Window, b: Bounds) {
        w.set_outer_position(PhysicalPosition::new(b.x, b.y));
        w.set_inner_size(PhysicalSize::new(b.width as u32, b.height as u32));
    }

    pub fn run(url: String, db: std::path::PathBuf, source: std::path::PathBuf) -> Result<()> {
        let event_loop = EventLoopBuilder::<Command>::with_user_event().build();
        let proxy = event_loop.create_proxy();
        let b = launch_bounds(&monitors(), true);
        let icon =
            image::load_from_memory(include_bytes!("../assets/clockifyREA.png"))?.into_rgba8();
        let (iw, ih) = icon.dimensions();
        let window = WindowBuilder::new()
            .with_title("clockifyREA")
            .with_decorations(false)
            .with_inner_size(PhysicalSize::new(b.width as u32, b.height as u32))
            .with_min_inner_size(PhysicalSize::new(320, 380))
            .with_position(PhysicalPosition::new(b.x, b.y))
            .with_window_icon(Some(tao::window::Icon::from_rgba(icon.into_raw(), iw, ih)?))
            .build(&event_loop)?;
        set_bounds(&window, b);
        let bridge: Bridge = std::sync::Arc::new(move |c| proxy.send_event(c).is_ok());
        let port = url.rsplit(':').next().unwrap_or("8765").parse()?;
        // Listen before WebView2 starts navigating to the embedded interface.
        let _server = crate::server::start(port, &db, Some(bridge), source.clone())?;
        let origin = url.clone();
        let _webview = wry::WebViewBuilder::new()
            .with_url(&url)
            .with_background_color((245, 246, 247, 255))
            .with_navigation_handler(move |next| {
                next == origin || next.starts_with(&(origin.clone() + "/"))
            })
            .with_new_window_req_handler(|url, _| {
                let _ = webbrowser::open(&url);
                wry::NewWindowResponse::Deny
            })
            .build(&window)?;
        let mut animation: Option<(Bounds, Bounds, std::time::Instant)> = None;
        let mut close_at: Option<std::time::Instant> = None;
        event_loop.run(move |event, _, flow| {
            *flow = if animation.is_some() || close_at.is_some() {
                ControlFlow::WaitUntil(std::time::Instant::now() + Duration::from_millis(12))
            } else {
                ControlFlow::Wait
            };
            match event {
                Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
                Event::UserEvent(c) => {
                    // Native dragging can run a nested OS event loop; release the HTTP worker first.
                    if c.action == "/api/window/drag" {
                        let _ = c.reply.send(Ok(json!({"ok": true})));
                        let _ = window.drag_window();
                        return;
                    }
                    let result = (|| -> Result<Value> {
                        match c.action.as_str() {
                            "/api/window" => return Ok(json!({
                                "desktop":true, "bounds":bounds(&window).json(),
                                "frame":{"caption":false,"client_width":window.inner_size().width,"client_height":window.inner_size().height}
                            })),
                            "/api/activate" => {
                                animation = None;
                                window.set_minimized(false);
                                set_bounds(&window, launch_bounds(&monitors(), true));
                                window.set_visible(true);
                                window.set_focus();
                            }
                            "/api/window/toggle" => {
                                let start = bounds(&window);
                                window.set_minimized(false);
                                let target = launch_bounds(&monitors(), start.width > 600);
                                animation = Some((start, target, std::time::Instant::now()));
                            }
                            "/api/window/resize" => {
                                animation = None;
                                let start = Bounds::parse(&c.payload["start"])?;
                                let delta = |key: &str| c.payload[key].as_i64().unwrap_or(0).clamp(-10000, 10000) as i32;
                                set_bounds(&window, resized_bounds(start, delta("dx"), delta("dy"), c.payload["edge"].as_str().unwrap_or(""))?);
                            }
                            "/api/window/minimize" => window.set_minimized(true),
                            // Let the HTTP response reach the caller before stopping the process.
                            "/api/window/close" => close_at = Some(std::time::Instant::now() + Duration::from_millis(100)),
                            "/api/update/open" => { webbrowser::open(source.to_string_lossy().as_ref())?; }
                            _ => bail!("Unknown desktop control"),
                        }
                        Ok(json!({"ok":true, "bounds":bounds(&window).json()}))
                    })();
                    let _ = c.reply.send(result.map_err(|e| e.to_string()));
                }
                Event::MainEventsCleared => {
                    if close_at.is_some_and(|time| std::time::Instant::now() >= time) {
                        *flow = ControlFlow::Exit;
                    }
                    if let Some((start, target, time)) = animation {
                        let t = (time.elapsed().as_secs_f64() / 0.288).min(1.0);
                        let eased = 1.0 - (1.0 - t).powi(3);
                        let interpolate = |a: i32, b: i32| (a as f64 + (b-a) as f64 * eased).round() as i32;
                        set_bounds(&window, Bounds {
                            x:interpolate(start.x,target.x), y:interpolate(start.y,target.y),
                            width:interpolate(start.width,target.width), height:interpolate(start.height,target.height)
                        });
                        if t >= 1.0 { animation = None; }
                    }
                }
                _ => {}
            }
        });
    }
}
#[cfg(windows)]
pub use windows::run;
