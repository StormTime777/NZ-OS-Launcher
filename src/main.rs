#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod downloader;
mod installer;
mod mclogs;
mod runner;
mod settings;
mod ui;

use anyhow::Result;
use eframe::egui;
use runner::CrashDetails;
use settings::{LauncherPaths, LauncherSettings};
use std::fs;
use std::io::Write;
use std::sync::Arc;

pub const ICON_16_BYTES: &[u8] = include_bytes!("../icon16x16.png");
pub const ICON_32_BYTES: &[u8] = include_bytes!("../icon32x32.png");

fn main() {
    let paths = match LauncherPaths::new() {
        Ok(p) => p,
        Err(e) => {
            show_error_box(&format!("{e:?}"));
            return;
        }
    };

    if let Err(e) = run(&paths) {
        log_and_show_error(&paths, &format!("{e:?}"));
    }
}

pub fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_32_BYTES).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn run(paths: &LauncherPaths) -> Result<()> {
    paths.initialize()?;
    let mut settings = paths.load_settings()?;

    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--watch-crash") {
        if let Some(pid_str) = args.get(pos + 1) {
            if let Ok(pid) = pid_str.parse::<u32>() {
                watch_game_and_show_crash(paths, pid)?;
                return Ok(());
            }
        }
    }

    let force_gui = args.iter().any(|a| a.eq_ignore_ascii_case("--gui"));
    let no_gui = settings.no_gui && !force_gui;

    if no_gui {
        run_headless(paths, &mut settings)?;
    } else {
        launch_gui(paths, settings, None)?;
    }

    Ok(())
}

fn launch_gui(
    paths: &LauncherPaths,
    settings: LauncherSettings,
    initial_crash: Option<CrashDetails>,
) -> Result<()> {
    let initial_size = if initial_crash.is_some() {
        [520.0, 390.0]
    } else {
        [554.0, 650.0]
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("// Terminal")
        .with_decorations(false)
        .with_inner_size(initial_size)
        .with_resizable(false)
        .with_maximize_button(false);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    let app = if let Some(details) = initial_crash {
        ui::LauncherApp::new_crash(paths.clone(), settings, details)
    } else {
        ui::LauncherApp::new(paths.clone(), settings)
    };

    eframe::run_native(
        "// Terminal",
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            apply_window_icon(cc);

            ui::setup_fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("Ошибка запуска GUI: {e}"))?;

    Ok(())
}

#[cfg(windows)]
fn watch_game_and_show_crash(paths: &LauncherPaths, pid: u32) -> Result<()> {
    use std::ffi::c_void;

    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const INFINITE: u32 = 0xFFFF_FFFF;
    const STILL_ACTIVE: u32 = 259;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn GetExitCodeProcess(handle: *mut c_void, exit_code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    let launch_time = std::time::SystemTime::now();
    let mut exit_code: Option<i32> = None;

    unsafe {
        let handle = OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, INFINITE);
            let mut code: u32 = 0;
            if GetExitCodeProcess(handle, &mut code) != 0 && code != STILL_ACTIVE {
                exit_code = Some(code as i32);
            }
            CloseHandle(handle);
        }
    }

    let has_crash_file = runner::find_recent_crash_report(&paths.game, launch_time).is_some()
        || runner::find_recent_hs_err(&paths.game, launch_time).is_some();

    if !has_crash_file && runner::is_graceful_shutdown(&paths.game) {
        return Ok(());
    }

    if exit_code == Some(0) && !has_crash_file {
        return Ok(());
    }

    let details = runner::diagnose_crash(paths, launch_time, exit_code);
    let settings = paths.load_settings()?;
    launch_gui(paths, settings, Some(details))
}

#[cfg(not(windows))]
fn watch_game_and_show_crash(_paths: &LauncherPaths, _pid: u32) -> Result<()> {
    Ok(())
}

fn run_headless(paths: &LauncherPaths, settings: &mut LauncherSettings) -> Result<()> {
    if settings.username.trim().is_empty() {
        anyhow::bail!("Не указан игровой ник.");
    }

    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        installer::install_minecraft(paths, None).await?;

        let should_download = !settings.build_url.is_empty()
            && !settings
                .build_url
                .eq_ignore_ascii_case(&settings.installed_build_url);

        if should_download {
            downloader::download_and_install_pack(paths, &settings.build_url, false, None).await?;
            settings.installed_build_url = settings.build_url.clone();
            paths.save_settings(settings)?;
        }

        installer::ensure_optifine(paths, None).await?;
        anyhow::Ok(())
    })?;

    if let runner::LaunchOutcome::Crashed(details) = runner::launch_minecraft(
        paths,
        &settings.username,
        settings.ram_gb,
        &settings.java_args,
        settings.use_ely_by,
        None,
    )? {
        anyhow::bail!("{}", details.summary);
    }
    Ok(())
}

pub fn append_error_log(
    paths: &LauncherPaths,
    full_error: &str,
) -> std::result::Result<(), std::io::Error> {
    fs::create_dir_all(&paths.game)?;
    let log_path = paths.game.join("launcher_error.log");
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    writeln!(
        f,
        "[{}]\n{}\n----------------------------------------",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        full_error
    )?;
    Ok(())
}

pub fn log_and_show_error(paths: &LauncherPaths, full_error: &str) {
    let mut message = full_error.to_string();

    if let Err(log_err) = append_error_log(paths, full_error) {
        message.push_str(&format!("\n\nНе удалось записать лог:\n{log_err}"));
    }

    show_error_box(&message);
}

fn show_error_box(msg: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Ошибка NZ-OS Launcher")
        .set_description(msg)
        .show();
}

#[cfg(windows)]
pub fn apply_window_icon<H: raw_window_handle::HasWindowHandle>(window: &H) {
    use raw_window_handle::RawWindowHandle;
    use std::sync::atomic::{AtomicIsize, Ordering};

    static PREV_SMALL: AtomicIsize = AtomicIsize::new(0);
    static PREV_BIG: AtomicIsize = AtomicIsize::new(0);

    #[link(name = "user32")]
    extern "system" {
        fn CreateIconFromResourceEx(
            presbits: *const u8,
            dwressize: u32,
            ficon: i32,
            dwver: u32,
            cxdesired: i32,
            cydesired: i32,
            flags: u32,
        ) -> isize;
        fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn DestroyIcon(hicon: isize) -> i32;
    }

    fn create_hicon_from_png(png_bytes: &[u8], size: i32) -> isize {
        unsafe {
            CreateIconFromResourceEx(
                png_bytes.as_ptr(),
                png_bytes.len() as u32,
                1,
                0x00030000,
                size,
                size,
                0,
            )
        }
    }

    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;

    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get();
            let hicon_small = create_hicon_from_png(ICON_16_BYTES, 16);
            let hicon_big = create_hicon_from_png(ICON_32_BYTES, 32);

            unsafe {
                if hicon_small != 0 {
                    SendMessageW(hwnd, WM_SETICON, ICON_SMALL, hicon_small);
                    let old = PREV_SMALL.swap(hicon_small, Ordering::Relaxed);
                    if old != 0 {
                        DestroyIcon(old);
                    }
                }
                if hicon_big != 0 {
                    SendMessageW(hwnd, WM_SETICON, ICON_BIG, hicon_big);
                    let old = PREV_BIG.swap(hicon_big, Ordering::Relaxed);
                    if old != 0 {
                        DestroyIcon(old);
                    }
                }
            }
        }
    }
}