//! kivotos desktop shell.
//!
//! Boots the embedded HTTP server (axum) on a background Tokio runtime,
//! prints the LAN URL + QR, and opens a `tao` + `wry` window pointed at
//! the local server. Also creates a small tray menu with Open / Quit.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use kivotos_core::{Config, db::Database, logging};
use kivotos_server::AppState;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::window::{Icon as WindowIcon, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon as TrayIconImage, TrayIcon, TrayIconBuilder};
use wry::WebViewBuilder;

#[derive(Debug, Clone)]
enum UserEvent {
    Tray(MenuEvent),
}

fn main() -> Result<()> {
    let cfg = Config::from_env().context("loading config")?;
    logging::init(&cfg.log_level);

    let db = Database::open(&cfg.db_path()).context("opening database")?;
    let db = Arc::new(db);
    let state = AppState::new(db, cfg.clone());

    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), cfg.port);
    let _server_handle = spawn_server(state, addr)?;

    if !wait_for_server(cfg.port, Duration::from_secs(8)) {
        anyhow::bail!("server did not become ready in time");
    }

    print_banner(cfg.port);

    // Headless self-test mode used by CI/smoke checks.
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        println!("kivotos self-test: server healthy on port {}", cfg.port);
        return Ok(());
    }

    run_gui(cfg.port)
}

fn spawn_server(state: AppState, addr: SocketAddr) -> Result<std::thread::JoinHandle<()>> {
    let handle = std::thread::Builder::new()
        .name("kivotos-server".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!(?e, "failed to build tokio runtime");
                    std::process::exit(1);
                }
            };
            rt.block_on(async {
                if let Err(e) = kivotos_server::serve(state, addr).await {
                    tracing::error!(?e, "server exited with error");
                    std::process::exit(1);
                }
            });
        })
        .context("spawn server thread")?;
    Ok(handle)
}

fn run_gui(port: u16) -> Result<()> {
    let local_url = format!("http://localhost:{port}");

    let event_loop: EventLoop<UserEvent> = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("kivotos")
        .with_window_icon(generate_window_icon().ok())
        .with_inner_size(tao::dpi::LogicalSize::new(1280, 800))
        .build(&event_loop)
        .context("build window")?;

    let _webview = WebViewBuilder::new()
        .with_url(&local_url)
        .build(&window)
        .context("build webview")?;

    let tray_runtime = install_tray(&event_loop.create_proxy())?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                tracing::info!("kivotos webview ready");
            }
            Event::UserEvent(UserEvent::Tray(menu_event)) => {
                if menu_event.id == tray_runtime.open_id {
                    window.set_minimized(false);
                    window.set_visible(true);
                    window.set_focus();
                } else if menu_event.id == tray_runtime.quit_id {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                // Default: close exits the app.
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });

    #[allow(unreachable_code)]
    Ok(())
}

struct TrayRuntime {
    _tray: TrayIcon,
    _menu: Menu,
    _open_item: MenuItem,
    _quit_item: MenuItem,
    open_id: MenuId,
    quit_id: MenuId,
}

fn install_tray(proxy: &EventLoopProxy<UserEvent>) -> Result<TrayRuntime> {
    let menu = Menu::new();
    let open_item = MenuItem::with_id("open", "Open", true, None);
    let quit_item = MenuItem::with_id("quit", "Quit", true, None);
    menu.append(&open_item)?;
    menu.append(&quit_item)?;

    let open_id = open_item.id().clone();
    let quit_id = quit_item.id().clone();

    let icon = generate_tray_icon()?;
    let tray = TrayIconBuilder::new()
        .with_tooltip("kivotos")
        .with_menu(Box::new(menu.clone()))
        .with_icon(icon)
        .build()
        .context("build tray icon")?;

    let proxy_clone = proxy.clone();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy_clone.send_event(UserEvent::Tray(event));
    }));

    Ok(TrayRuntime {
        _tray: tray,
        _menu: menu,
        _open_item: open_item,
        _quit_item: quit_item,
        open_id,
        quit_id,
    })
}

fn generate_window_icon() -> Result<WindowIcon> {
    let size = 32u32;
    let rgba = render_brand_icon_rgba(size);
    WindowIcon::from_rgba(rgba, size, size).context("create window icon rgba")
}

fn generate_tray_icon() -> Result<TrayIconImage> {
    let size = 32u32;
    let rgba = render_brand_icon_rgba(size);
    TrayIconImage::from_rgba(rgba, size, size).context("create tray icon rgba")
}

/// Rasterizes the kivotos brand mark (coral `#f58a6c` rounded square with
/// `#1c0f0c` single-stroke vault + K glyph) at `size x size` using 4x4 SSAA.
fn render_brand_icon_rgba(size: u32) -> Vec<u8> {
    const BG: [f32; 3] = [245.0, 138.0, 108.0]; // #f58a6c (coral)
    const INK: [f32; 3] = [28.0, 15.0, 12.0]; // #1c0f0c
    const HALF_STROKE: f32 = 1.85 * 0.5;

    fn sdf_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
        let dx = (px - cx).abs() - (hx - r);
        let dy = (py - cy).abs() - (hy - r);
        let out_d = dx.max(0.0).hypot(dy.max(0.0));
        let in_d = dx.max(dy).min(0.0);
        out_d + in_d - r
    }

    fn dist_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let vx = bx - ax;
        let vy = by - ay;
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 0.0 {
            (((px - ax) * vx + (py - ay) * vy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = ax + t * vx;
        let cy = ay + t * vy;
        (px - cx).hypot(py - cy)
    }

    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let scale = 24.0 / (size as f32);

    for y in 0..size {
        for x in 0..size {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;

            for sy in 0..4 {
                for sx in 0..4 {
                    let px = (x as f32 + (sx as f32 + 0.5) * 0.25) * scale;
                    let py = (y as f32 + (sy as f32 + 0.5) * 0.25) * scale;

                    // Outer coral rounded square: [0..24] with rx=5.5
                    if sdf_rounded_box(px, py, 12.0, 12.0, 12.0, 12.0, 5.5) > 0.0 {
                        continue;
                    }

                    // Vault frame: x=4.75..19.25, y=4.75..19.25, rx=2.25
                    let d_frame = sdf_rounded_box(px, py, 12.0, 12.0, 7.25, 7.25, 2.25).abs();
                    // Geometric K inside vault
                    let d_spine = dist_segment(px, py, 9.5, 8.25, 9.5, 15.75);
                    let d_upper = dist_segment(px, py, 14.75, 8.25, 9.75, 12.0);
                    let d_lower = dist_segment(px, py, 9.75, 12.0, 14.75, 15.75);
                    let d_ink = d_frame.min(d_spine).min(d_upper).min(d_lower);

                    let c = if d_ink <= HALF_STROKE { INK } else { BG };
                    acc_r += c[0];
                    acc_g += c[1];
                    acc_b += c[2];
                    acc_a += 1.0;
                }
            }

            let cov = acc_a / 16.0;
            if acc_a > 0.0 {
                rgba.push((acc_r / acc_a).round() as u8);
                rgba.push((acc_g / acc_a).round() as u8);
                rgba.push((acc_b / acc_a).round() as u8);
                rgba.push((cov * 255.0).round() as u8);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }

    rgba
}

fn wait_for_server(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if health_probe(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    false
}

fn health_probe(port: u16) -> bool {
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(200)) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    let req = b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    if stream.write_all(req).is_err() {
        return false;
    }
    let mut buf = String::new();
    if stream.read_to_string(&mut buf).is_err() {
        return false;
    }
    buf.contains("200 OK")
}

fn print_banner(port: u16) {
    let lan_urls = lan_ipv4_urls(port);
    println!();
    println!("╔════════════════════════════════════════════════════╗");
    println!("║  kivotos — local ROM vault                         ║");
    println!("╠════════════════════════════════════════════════════╣");
    println!(
        "║  Host:    http://localhost:{:<25}║",
        format!("{}", port)
    );
    for url in &lan_urls {
        println!("║  LAN:     {:<40}║", url);
    }
    println!("╚════════════════════════════════════════════════════╝");

    // Print a QR code for the primary LAN URL (if any).
    if let Some(url) = lan_urls.first() {
        match qrcode::QrCode::new(url.as_bytes()) {
            Ok(qr) => {
                println!();
                for line in qr
                    .render::<qrcode::render::unicode::Dense1x2>()
                    .quiet_zone(true)
                    .build()
                    .lines()
                {
                    println!("  {line}");
                }
                println!();
            }
            Err(e) => tracing::warn!(?e, "failed to render QR"),
        }
    } else {
        println!("\n  (no non-loopback IPv4 detected; LAN access disabled)\n");
    }
}

fn lan_ipv4_urls(port: u16) -> Vec<String> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    {
        out.extend(lan_urls_windows(port));
    }
    #[cfg(not(target_os = "windows"))]
    {
        out.extend(lan_urls_posix(port));
    }
    out
}

#[cfg(target_os = "windows")]
fn lan_urls_windows(port: u16) -> Vec<String> {
    use std::process::Command;
    let out = match Command::new("ipconfig").output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => return vec![],
    };
    let mut urls = vec![];
    for line in out.lines() {
        let l = line.trim();
        // ipconfig prints lines like "IPv4 Address. . . . . . . . . . : 192.168.1.5"
        if l.to_ascii_lowercase().starts_with("ipv4 address") {
            if let Some(after) = l.split(':').nth(1) {
                let ip_str = after.trim();
                if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                    if !ip.is_loopback() {
                        urls.push(format!("http://{}:{}", ip, port));
                    }
                }
            }
        }
    }
    urls
}

#[cfg(not(target_os = "windows"))]
fn lan_urls_posix(port: u16) -> Vec<String> {
    use std::process::Command;
    // Best-effort `ip` (Linux) or `ifconfig` (macOS/BSD).
    let out = Command::new("sh")
        .arg("-c")
        .arg("ip -4 -o addr show scope global 2>/dev/null | awk '{print $4}' || ifconfig 2>/dev/null | grep 'inet ' | awk '{print $2}'")
        .output();
    let txt = match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => return vec![],
    };
    let mut urls = vec![];
    for line in txt.lines() {
        let ip_str = line.trim().split('/').next().unwrap_or("");
        if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
            if !ip.is_loopback() {
                urls.push(format!("http://{}:{}", ip, port));
            }
        }
    }
    urls
}
