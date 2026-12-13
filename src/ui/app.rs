use super::crash_view::{CrashViewAction, CrashViewState};
use super::settings_view::{render_settings_view, SettingsAction, SettingsViewState};
use super::skin_preview::SkinPreview;
use super::themes::Theme;
use super::widgets::titlebar_button;
use crate::downloader::download_and_install_pack;
use crate::installer::{ensure_optifine, install_minecraft, ProgressUpdate};
use crate::runner::{launch_minecraft, CrashDetails, LaunchOutcome};
use crate::settings::{LauncherPaths, LauncherSettings, RamRecommendation};
use eframe::egui::{self, Color32, RichText, Rounding, Vec2};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;
use sysinfo::System;

const OS_LABEL: &str = "NZ-OS";
const SETTINGS_SIZE: Vec2 = Vec2::new(554.0, 630.0);
const PROGRESS_SIZE: Vec2 = Vec2::new(420.0, 162.0);
const CRASH_SIZE: Vec2 = Vec2::new(520.0, 390.0);
const TITLEBAR_HEIGHT: f32 = 32.0;

const FONT_MC_REGULAR: &[u8] = include_bytes!("../../MinecraftDefault.ttf");
const FONT_MC_BOLD: &[u8] = include_bytes!("../../MinecraftDefault-Bold.ttf");
const FONT_MC_ITALIC: &[u8] = include_bytes!("../../MinecraftDefault-Italic.ttf");
const FONT_MC_BOLD_ITALIC: &[u8] = include_bytes!("../../MinecraftDefault-BoldItalic.ttf");

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let tweak = egui::FontTweak {
        scale: 1.32,
        y_offset_factor: 0.0,
        y_offset: 0.0,
        baseline_offset_factor: 0.0,
    };

    let mut reg = egui::FontData::from_static(FONT_MC_REGULAR);
    reg.tweak = tweak;
    let mut bold = egui::FontData::from_static(FONT_MC_BOLD);
    bold.tweak = tweak;
    let mut italic = egui::FontData::from_static(FONT_MC_ITALIC);
    italic.tweak = tweak;
    let mut bold_italic = egui::FontData::from_static(FONT_MC_BOLD_ITALIC);
    bold_italic.tweak = tweak;

    fonts.font_data.insert("mc_regular".to_owned(), reg);
    fonts.font_data.insert("mc_bold".to_owned(), bold);
    fonts.font_data.insert("mc_italic".to_owned(), italic);
    fonts
        .font_data
        .insert("mc_bold_italic".to_owned(), bold_italic);

    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        family.insert(0, "mc_regular".to_owned());
        family.insert(1, "mc_bold".to_owned());
    }
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "mc_regular".to_owned());
        family.insert(1, "mc_bold".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn load_icon_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(name, color_image, egui::TextureOptions::NEAREST))
}

pub(super) fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
}

pub(super) fn open_log_file(paths: &LauncherPaths) {
    if !paths.log_file.exists() {
        paths.write_log("Лог-файл открыт пользователем.");
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("notepad")
            .arg(&paths.log_file)
            .spawn();
    }
}

fn resize_and_center(ctx: &egui::Context, target_size: Vec2) {
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target_size));

    let pos = ctx.input(|i| {
        let vp = i.viewport();
        if let Some(mon) = vp.monitor_size {
            Some(egui::Pos2::new(
                ((mon.x - target_size.x) * 0.5).max(0.0),
                ((mon.y - target_size.y) * 0.5).max(0.0),
            ))
        } else if let Some(rect) = vp.outer_rect {
            let c = rect.center();
            Some(egui::Pos2::new(
                (c.x - target_size.x * 0.5).max(0.0),
                (c.y - target_size.y * 0.5).max(0.0),
            ))
        } else {
            None
        }
    });

    if let Some(p) = pos {
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(p));
    }
}

fn draw_retro_segmented_bar(ui: &mut egui::Ui, percent: u8) {
    let width = ui.available_width();
    let height = 24.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    let white = Color32::from_rgb(238, 240, 244);
    let black = Color32::from_rgb(8, 8, 10);

    painter.rect_filled(rect, Rounding::ZERO, black);
    painter.rect_stroke(rect, Rounding::ZERO, egui::Stroke::new(1.5_f32, white));

    let inner = rect.shrink(4.0);
    let step = 6.0_f32;
    let bar_w = 3.5_f32;
    let total_bars = ((inner.width() + (step - bar_w)) / step).floor().max(1.0) as usize;
    let filled_bars = ((total_bars as f32) * (percent.min(100) as f32 / 100.0)).round() as usize;

    for i in 0..filled_bars {
        let x0 = inner.min.x + (i as f32) * step;
        let x1 = (x0 + bar_w).min(inner.max.x);
        if x1 > x0 {
            let seg = egui::Rect::from_min_max(
                egui::Pos2::new(x0, inner.min.y),
                egui::Pos2::new(x1, inner.max.y),
            );
            painter.rect_filled(seg, Rounding::ZERO, white);
        }
    }
}

enum WorkerEvent {
    Progress(ProgressUpdate),
    GameStarted,
    Done,
    Crashed(CrashDetails),
    Error(String),
}

enum Screen {
    Settings,
    Installing {
        percent: u8,
        status: String,
        rx: Receiver<WorkerEvent>,
    },
    Crash(CrashViewState),
}

pub struct LauncherApp {
    paths: LauncherPaths,
    settings: LauncherSettings,
    force_update: bool,
    max_system_ram: u32,
    ram_rec: RamRecommendation,
    warning: Option<String>,
    icon_nz: Option<egui::TextureHandle>,
    icons_loaded: bool,
    skin_preview: SkinPreview,
    hidden_in_background: bool,
    screen: Screen,
}

impl LauncherApp {
    pub fn new(paths: LauncherPaths, settings: LauncherSettings) -> Self {
        let mut sys = System::new();
        sys.refresh_memory();
        let total_gb = ((sys.total_memory() / (1024 * 1024 * 1024)) as u32).clamp(1, 32);
        let ram_rec = paths.recommend_ram(total_gb);

        let mut settings = settings;
        if settings.auto_ram {
            settings.ram_gb = ram_rec.recommended_gb;
        }
        settings.ram_gb = settings.ram_gb.clamp(1, total_gb);

        let skin_preview = SkinPreview::new(settings.use_ely_by, &settings.username);

        Self {
            paths,
            settings,
            force_update: false,
            max_system_ram: total_gb,
            ram_rec,
            warning: None,
            icon_nz: None,
            icons_loaded: false,
            skin_preview,
            hidden_in_background: false,
            screen: Screen::Settings,
        }
    }

    fn return_to_settings(&mut self, ctx: &egui::Context) {
        self.hidden_in_background = false;
        self.ram_rec = self.paths.recommend_ram(self.max_system_ram);
        if let Ok(saved) = self.paths.load_settings() {
            self.settings.ram_gb = saved.ram_gb.clamp(1, self.max_system_ram);
            self.settings.auto_ram = saved.auto_ram;
        }
        resize_and_center(ctx, SETTINGS_SIZE);
        self.screen = Screen::Settings;
    }

    fn show_crash_screen(&mut self, ctx: &egui::Context, details: CrashDetails) {
        self.hidden_in_background = false;
        let _ = crate::append_error_log(&self.paths, &details.summary);
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        resize_and_center(ctx, CRASH_SIZE);

        self.screen = Screen::Crash(CrashViewState::new(details));
    }

    fn render_custom_titlebar(&self, ctx: &egui::Context, theme: &Theme) {
        egui::TopBottomPanel::top("custom_titlebar")
            .exact_height(TITLEBAR_HEIGHT)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(theme.header)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.max_rect();
                let btn_w = 38.0;
                let drag_rect = egui::Rect::from_min_max(
                    bar_rect.min,
                    egui::Pos2::new(bar_rect.max.x - btn_w * 2.0, bar_rect.max.y),
                );
                let drag_resp = ui.interact(
                    drag_rect,
                    ui.id().with("titlebar_drag"),
                    egui::Sense::click_and_drag(),
                );
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(12.0);

                        if let Some(tex) = &self.icon_nz {
                            let (icon_box, _) = ui.allocate_exact_size(
                                Vec2::new(16.0, TITLEBAR_HEIGHT),
                                egui::Sense::hover(),
                            );
                            let img_rect =
                                egui::Rect::from_center_size(icon_box.center(), Vec2::splat(16.0));
                            egui::Image::new(tex).paint_at(ui, img_rect);
                            ui.add_space(8.0);
                        }

                        ui.label(
                            RichText::new("// Terminal")
                                .size(13.0)
                                .color(theme.title),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if titlebar_button(
                                ui,
                                Vec2::new(btn_w, TITLEBAR_HEIGHT),
                                theme,
                                true,
                            )
                            .on_hover_text("Закрыть")
                            .clicked()
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                std::process::exit(0);
                            }

                            if titlebar_button(
                                ui,
                                Vec2::new(btn_w, TITLEBAR_HEIGHT),
                                theme,
                                false,
                            )
                            .on_hover_text("Свернуть")
                            .clicked()
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                            }
                        });
                    });
                });
            });
    }

    fn reinstall_core_and_launch(&mut self, ctx: &egui::Context) {
        self.paths
            .write_log("Запущена переустановка ядра (versions, libraries, natives)...");

        for dir in [&self.paths.versions, &self.paths.libraries, &self.paths.natives] {
            if dir.exists() {
                if let Err(e) = std::fs::remove_dir_all(dir) {
                    self.warning = Some(format!(
                        "Не удалось очистить {}: {e}",
                        dir.file_name().unwrap_or_default().to_string_lossy()
                    ));
                    return;
                }
            }
        }

        if let Err(e) = self.paths.initialize() {
            self.warning = Some(format!("Ошибка подготовки директорий: {e}"));
            return;
        }

        self.start_launch(ctx);
    }

    fn start_launch(&mut self, ctx: &egui::Context) {
        self.settings.username = self.settings.username.trim().to_string();
        self.settings.build_url = self.settings.build_url.trim().trim_matches('"').to_string();
        self.settings.java_args = self.settings.java_args.trim().to_string();

        if self.settings.username.is_empty() {
            self.warning = Some("Введи игровой ник.".to_string());
            return;
        }
        self.warning = None;

        if self.settings.auto_ram {
            self.ram_rec = self.paths.recommend_ram(self.max_system_ram);
            self.settings.ram_gb = self.ram_rec.recommended_gb;
        }

        if let Err(e) = self.paths.save_settings(&self.settings) {
            self.warning = Some(format!("Ошибка сохранения настроек: {e}"));
            return;
        }

        let (tx, rx) = mpsc::channel::<WorkerEvent>();
        let paths = self.paths.clone();
        let mut settings = self.settings.clone();
        let force_update = self.force_update;
        let max_system_ram = self.max_system_ram;
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let rt = match tokio::runtime::Runtime::new() {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(e.to_string()));
                    ctx_clone.request_repaint();
                    return;
                }
            };

            let tx_cb = tx.clone();
            let ctx_cb = ctx_clone.clone();
            let cb = Arc::new(move |upd: ProgressUpdate| {
                let _ = tx_cb.send(WorkerEvent::Progress(upd));
                ctx_cb.request_repaint();
            });

            let result = rt.block_on(async {
                install_minecraft(&paths, Some(cb.clone())).await?;

                let should_download = !settings.build_url.is_empty()
                    && (force_update
                        || !settings
                            .build_url
                            .eq_ignore_ascii_case(&settings.installed_build_url));

                if should_download {
                    download_and_install_pack(
                        &paths,
                        &settings.build_url,
                        force_update,
                        Some(cb.clone()),
                    )
                    .await?;
                    settings.installed_build_url = settings.build_url.clone();
                    if settings.auto_ram {
                        let rec = paths.recommend_ram(max_system_ram);
                        settings.ram_gb = rec.recommended_gb;
                    }
                    paths.save_settings(&settings)?;
                }

                ensure_optifine(&paths, Some(cb.clone())).await?;

                cb(ProgressUpdate {
                    percent: 100,
                    status: "Запуск Minecraft...".to_string(),
                });

                let tx_started = tx.clone();
                let ctx_started = ctx_clone.clone();
                let on_spawned = Box::new(move || {
                    let _ = tx_started.send(WorkerEvent::GameStarted);
                    ctx_started.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    ctx_started.request_repaint();
                });

                launch_minecraft(
                    &paths,
                    &settings.username,
                    settings.ram_gb,
                    &settings.java_args,
                    settings.use_ely_by,
                    Some(on_spawned),
                )
            });

            match result {
                Ok(LaunchOutcome::Clean) => {
                    let _ = tx.send(WorkerEvent::Done);
                    std::process::exit(0);
                }
                Ok(LaunchOutcome::Crashed(details)) => {
                    let _ = tx.send(WorkerEvent::Crashed(details));
                    ctx_clone.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx_clone.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx_clone.request_repaint();
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Error(format!("{e:?}")));
                    ctx_clone.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx_clone.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx_clone.request_repaint();
                }
            }
        });

        resize_and_center(ctx, PROGRESS_SIZE);

        self.hidden_in_background = false;
        self.screen = Screen::Installing {
            percent: 0,
            status: "Подготовка...".to_string(),
            rx,
        };
    }

    fn poll_background_worker(&mut self, ctx: &egui::Context) -> bool {
        let mut crashed: Option<CrashDetails> = None;
        let mut error_msg: Option<String> = None;

        if let Screen::Installing { rx, .. } = &mut self.screen {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    WorkerEvent::Done => std::process::exit(0),
                    WorkerEvent::Crashed(details) => crashed = Some(details),
                    WorkerEvent::Error(err) => error_msg = Some(err),
                    _ => {}
                }
            }
        }

        if let Some(details) = crashed {
            self.show_crash_screen(ctx, details);
            false
        } else if let Some(err) = error_msg {
            self.hidden_in_background = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            crate::log_and_show_error(&self.paths, &err);
            self.return_to_settings(ctx);
            false
        } else {
            std::thread::sleep(Duration::from_millis(250));
            ctx.request_repaint_after(Duration::from_millis(250));
            true
        }
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            std::process::exit(0);
        }

        if self.hidden_in_background && self.poll_background_worker(ctx) {
            return;
        }

        if !self.icons_loaded {
            self.icon_nz = load_icon_texture(ctx, "launcher_icon_nz_os", crate::ICON_NZ_OS_BYTES);
            self.icons_loaded = true;
        }

        self.skin_preview
            .update(ctx, self.settings.use_ely_by, &self.settings.username);

        let theme = Theme::nz_os();
        theme.apply(ctx);

        self.render_custom_titlebar(ctx, &theme);

        if matches!(self.screen, Screen::Settings) {
            egui::TopBottomPanel::top("header")
                .show_separator_line(false)
                .frame(
                    egui::Frame::none()
                        .fill(theme.header)
                        .inner_margin(egui::Margin {
                            left: 24.0,
                            right: 24.0,
                            top: 8.0,
                            bottom: 15.0,
                        }),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Настройки игры")
                                .size(20.0)
                                .strong()
                                .color(theme.title),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Max), |ui| {
                            ui.label(
                                RichText::new(OS_LABEL)
                                    .size(13.0)
                                    .strong()
                                    .color(theme.secondary),
                            );
                        });
                    });
                });
        }

        let panel_fill = if matches!(self.screen, Screen::Installing { .. }) {
            theme.terminal_bg
        } else {
            theme.bg
        };

        let panel_margin = match self.screen {
            Screen::Settings => egui::Margin::same(24.0),
            Screen::Installing { .. } | Screen::Crash(_) => egui::Margin::symmetric(22.0, 16.0),
        };

        let mut settings_action = SettingsAction::None;
        let mut go_back_to_settings = false;
        let mut pending_crash: Option<CrashDetails> = None;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(panel_fill).inner_margin(panel_margin))
            .show(ctx, |ui| match &mut self.screen {
                Screen::Settings => {
                    settings_action = render_settings_view(
                        ui,
                        &theme,
                        SettingsViewState {
                            paths: &self.paths,
                            settings: &mut self.settings,
                            force_update: &mut self.force_update,
                            max_system_ram: self.max_system_ram,
                            ram_rec: &mut self.ram_rec,
                            warning: self.warning.as_deref(),
                            skin_preview: &self.skin_preview,
                        },
                    );
                }

                Screen::Installing {
                    percent,
                    status,
                    rx,
                } => {
                    let mut finished = false;
                    let mut error_msg = None;

                    while let Ok(ev) = rx.try_recv() {
                        match ev {
                            WorkerEvent::Progress(upd) => {
                                *percent = upd.percent;
                                *status = upd.status;
                            }
                            WorkerEvent::GameStarted => {
                                self.hidden_in_background = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            }
                            WorkerEvent::Done => finished = true,
                            WorkerEvent::Crashed(details) => pending_crash = Some(details),
                            WorkerEvent::Error(err) => error_msg = Some(err),
                        }
                    }

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(OS_LABEL)
                                .size(12.0)
                                .strong()
                                .color(theme.secondary),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(format!("{}%", *percent))
                                        .size(12.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                            },
                        );
                    });
                    ui.add_space(10.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(status.as_str())
                                .size(14.5)
                                .strong()
                                .color(Color32::WHITE),
                        );
                    });
                    ui.add_space(12.0);
                    draw_retro_segmented_bar(ui, *percent);

                    if finished {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        std::process::exit(0);
                    } else if let Some(err) = error_msg {
                        self.hidden_in_background = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        crate::log_and_show_error(&self.paths, &err);
                        go_back_to_settings = true;
                    }
                }

                Screen::Crash(crash_state) => {
                    if matches!(
                        crash_state.render(ui, ctx, &theme, &self.paths.game),
                        CrashViewAction::BackToSettings
                    ) {
                        go_back_to_settings = true;
                    }
                }
            });

        match settings_action {
            SettingsAction::None => {}
            SettingsAction::Launch => self.start_launch(ctx),
            SettingsAction::ReinstallCore => self.reinstall_core_and_launch(ctx),
        }

        if let Some(details) = pending_crash {
            self.show_crash_screen(ctx, details);
        } else if go_back_to_settings {
            self.return_to_settings(ctx);
        }

        let border_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("window_border"),
        ));
        border_painter.rect_stroke(
            ctx.screen_rect(),
            Rounding::ZERO,
            egui::Stroke::new(1.5_f32, theme.border),
        );
    }
}