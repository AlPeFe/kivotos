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
use tao::window::WindowBuilder;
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
    let state = AppState { db, cfg: cfg.clone() };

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

fn generate_tray_icon() -> Result<TrayIconImage> {
    // Tiny 16x16 gradient icon generated at runtime.
    let w = 16u32;
    let h = 16u32;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let r = (40 + (x * 8)) as u8;
            let g = (100 + (y * 7)) as u8;
            let b = 180u8;
            let a = 255u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    TrayIconImage::from_rgba(rgba, w, h).context("create tray icon rgba")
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
