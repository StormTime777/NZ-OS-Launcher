use super::app::open_folder;
use super::themes::Theme;
use crate::mclogs::upload_to_mclogs;
use crate::runner::CrashDetails;
use eframe::egui::{self, Color32, RichText, Rounding, Vec2};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

pub enum CrashViewAction {
    None,
    BackToSettings,
}

pub struct CrashViewState {
    details: CrashDetails,
    uploading: bool,
    upload_rx: Option<Receiver<Result<String, String>>>,
    mclogs_url: Option<String>,
    upload_error: Option<String>,
    copied: bool,
}

impl CrashViewState {
    pub fn new(details: CrashDetails) -> Self {
        Self {
            details,
            uploading: false,
            upload_rx: None,
            mclogs_url: None,
            upload_error: None,
            copied: false,
        }
    }

    pub fn render(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        theme: &Theme,
        game_dir: &Path,
    ) -> CrashViewAction {
        let mut action = CrashViewAction::None;

        if let Some(rx) = &self.upload_rx {
            if let Ok(res) = rx.try_recv() {
                self.uploading = false;
                self.upload_rx = None;
                match res {
                    Ok(url) => {
                        self.mclogs_url = Some(url);
                        self.upload_error = None;
                    }
                    Err(err) => {
                        self.upload_error = Some(err);
                    }
                }
            }
        }

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                RichText::new("[!]")
                    .size(16.5)
                    .strong()
                    .color(theme.warning),
            );
            ui.label(
                RichText::new("СБОЙ ЗАПУСКА MINECRAFT")
                    .size(16.5)
                    .strong()
                    .color(theme.title),
            );
        });

        ui.add_space(6.0);
        let (line_rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 2.0),
            egui::Sense::hover(),
        );
        if ui.is_rect_visible(line_rect) {
            ui.painter()
                .rect_filled(line_rect, Rounding::ZERO, theme.warning);
        }

        ui.add_space(10.0);

        let dim_border = Color32::from_rgb(72, 76, 84);
        let btn_bg = Color32::from_rgb(20, 21, 24);
        let btn_border = Color32::from_rgb(138, 144, 154);

        egui::Frame::none()
            .fill(theme.panel)
            .stroke(egui::Stroke::new(1.0_f32, dim_border))
            .rounding(Rounding::ZERO)
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .max_height(126.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.details.summary)
                                    .size(12.5)
                                    .color(theme.fg),
                            )
                            .wrap(),
                        );
                        if let Some(path) = &self.details.report_path {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("Файл:\n{}", path.display()))
                                        .size(11.5)
                                        .color(theme.secondary),
                                )
                                .wrap(),
                            );
                        }
                    });
            });

        ui.add_space(8.0);

        egui::Frame::none()
            .fill(theme.panel)
            .stroke(egui::Stroke::new(1.0_f32, dim_border))
            .rounding(Rounding::ZERO)
            .inner_margin(egui::Margin::symmetric(10.0, 8.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if self.uploading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Загрузка полного лога на MCLogs...")
                                .size(12.5)
                                .color(theme.fg),
                        );
                    });
                } else if let Some(url) = &self.mclogs_url {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("MCLogs:")
                                .size(12.5)
                                .strong()
                                .color(theme.secondary),
                        );
                        ui.hyperlink_to(
                            RichText::new(url.as_str())
                                .size(12.5)
                                .color(theme.title),
                            url.as_str(),
                        );

                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let copy_label = if self.copied {
                                    "[ Скопировано ]"
                                } else {
                                    "[ Копировать ]"
                                };
                                let copy_btn = egui::Button::new(
                                    RichText::new(copy_label)
                                        .size(12.0)
                                        .color(theme.title),
                                )
                                .fill(btn_bg)
                                .stroke(egui::Stroke::new(1.0_f32, btn_border))
                                .rounding(Rounding::ZERO)
                                .min_size(Vec2::new(0.0, 28.0));

                                if ui
                                    .add(copy_btn)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    ctx.copy_text(url.clone());
                                    self.copied = true;
                                }
                            },
                        );
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;

                        let upload_btn = egui::Button::new(
                            RichText::new("[ Загрузить на MCLogs ]")
                                .size(12.0)
                                .color(theme.title),
                        )
                        .fill(btn_bg)
                        .stroke(egui::Stroke::new(1.0_f32, btn_border))
                        .rounding(Rounding::ZERO)
                        .min_size(Vec2::new(0.0, 28.0));

                        let btn_w = 175.0;
                        let label_w = (ui.available_width() - btn_w - 12.0).max(80.0);

                        ui.allocate_ui_with_layout(
                            Vec2::new(label_w, 28.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("Скинуть лог другу или в поддержку?")
                                            .size(12.0)
                                            .color(theme.secondary),
                                    )
                                    .wrap(),
                                );
                            },
                        );

                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add(upload_btn)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.uploading = true;
                                    self.upload_error = None;
                                    self.copied = false;

                                    let (tx, rx) = mpsc::channel();
                                    let log_to_send = self.details.full_log.clone();
                                    let ctx_clone = ctx.clone();
                                    std::thread::spawn(move || {
                                        let res = upload_to_mclogs(&log_to_send)
                                            .map_err(|e| format!("{e:#}"));
                                        let _ = tx.send(res);
                                        ctx_clone.request_repaint();
                                    });
                                    self.upload_rx = Some(rx);
                                }
                            },
                        );
                    });
                }

                if let Some(err) = &self.upload_error {
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(err.as_str())
                                .size(11.5)
                                .color(theme.warning),
                        )
                        .wrap(),
                    );
                }
            });

        ui.add_space(10.0);

        ui.horizontal(|ui| {
            let folder_btn = egui::Button::new(
                RichText::new("[ Открыть папку game ]")
                    .size(12.0)
                    .color(theme.title),
            )
            .fill(btn_bg)
            .stroke(egui::Stroke::new(1.0_f32, btn_border))
            .rounding(Rounding::ZERO)
            .min_size(Vec2::new(0.0, 30.0));

            if ui
                .add(folder_btn)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                open_folder(game_dir);
            }

            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    let back_btn = egui::Button::new(
                        RichText::new("[ В настройки ]")
                            .size(12.0)
                            .color(theme.title),
                    )
                    .fill(btn_bg)
                    .stroke(egui::Stroke::new(1.0_f32, btn_border))
                    .rounding(Rounding::ZERO)
                    .min_size(Vec2::new(128.0, 30.0));

                    if ui
                        .add(back_btn)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        action = CrashViewAction::BackToSettings;
                    }
                },
            );
        });

        action
    }
}