#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use std::sync::mpsc::{self, Receiver};
mod voice;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Home, Assistant, Calculator, Auction, Maps, Guide }

struct StalzoneApp {
    page: Page,
    amount: String,
    players: String,
    note: String,
    voice_busy: bool,
    voice_status: String,
    voice_rx: Option<Receiver<Result<String, String>>>,
}

impl Default for StalzoneApp {
    fn default() -> Self {
        Self { page: Page::Home, amount: "150000".into(), players: "3".into(), note: String::new(), voice_busy: false, voice_status: "Микрофон готов к запуску".into(), voice_rx: None }
    }
}

impl eframe::App for StalzoneApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.voice_busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let voice_result = self.voice_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = voice_result {
                self.voice_busy = false;
                self.voice_rx = None;
                match result {
                    Ok(transcript) => {
                        self.voice_status = format!("Распознано: {transcript}");
                        match crate::voice::parse_intent(&transcript) {
                            crate::voice::VoiceIntent::SplitLoot { amount, players } => {
                                self.amount = amount.to_string();
                                self.players = players.to_string();
                                if let Some((each, remainder)) = crate::voice::split_evenly(amount, players) {
                                    self.note = format!("Каждому по {each}. Остаток: {remainder}.");
                                    self.page = Page::Calculator;
                                }
                            }
                            crate::voice::VoiceIntent::Help => {
                                self.note = "Я могу делить добычу. Скажи: «СТАЛ, раздели 800000 на двоих».".into();
                            }
                            crate::voice::VoiceIntent::Unknown => {
                                self.note = format!("Услышал: {transcript}. Пока не знаю эту команду.");
                            }
                        }
                    }
                    Err(error) => self.voice_status = error,
                }
        }
        let dark = egui::Color32::from_rgb(13, 16, 20);
        let panel = egui::Color32::from_rgb(22, 27, 33);
        let red = egui::Color32::from_rgb(220, 55, 62);
        let muted = egui::Color32::from_rgb(145, 155, 165);
        ctx.set_visuals(egui::Visuals::dark());
        ctx.style_mut(|s| {
            s.visuals.window_fill = dark;
            s.visuals.panel_fill = dark;
            s.visuals.widgets.noninteractive.bg_fill = panel;
            s.visuals.selection.bg_fill = red;
            s.spacing.item_spacing = egui::vec2(12.0, 12.0);
        });

        egui::SidePanel::left("navigation").exact_width(218.0).frame(egui::Frame::none().fill(panel).inner_margin(18.0)).show(ctx, |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("◈").size(30.0).color(red).strong());
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("STALZONE").size(20.0).strong());
                    ui.label(egui::RichText::new("COMPANION").size(10.0).color(muted).strong());
                });
            });
            ui.add_space(32.0);
            ui.label(egui::RichText::new("РАЗДЕЛЫ").size(10.0).color(muted).strong());
            ui.add_space(8.0);
            for (page, icon, title) in [
                (Page::Home, "⌂", "Обзор"),
                (Page::Assistant, "◉", "Помощник"),
                (Page::Calculator, "％", "Делёж добычи"),
                (Page::Auction, "⇄", "Аукцион"),
                (Page::Maps, "⌖", "Карты"),
                (Page::Guide, "▤", "База знаний"),
            ] {
                let selected = self.page == page;
                let fill = if selected { egui::Color32::from_rgb(54, 29, 34) } else { panel };
                let response = ui.add_sized([ui.available_width(), 42.0], egui::Button::new(
                    egui::RichText::new(format!("{icon}    {title}")).size(14.0)
                        .color(if selected { egui::Color32::WHITE } else { muted })
                ).fill(fill).stroke(egui::Stroke::NONE));
                if response.clicked() { self.page = page; }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.label(egui::RichText::new("EARLY BUILD  •  v0.1.0").size(10.0).color(muted));
                ui.label(egui::RichText::new("Локальное приложение").size(11.0).color(muted));
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::none().fill(dark).inner_margin(egui::Margin::same(28.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(match self.page {
                    Page::Home => "ТВОЙ ПОМОЩНИК В ЗОНЕ",
                    Page::Assistant => "ГОЛОСОВОЙ И ТЕКСТОВЫЙ ПОМОЩНИК",
                    Page::Calculator => "РАСПРЕДЕЛЕНИЕ ДОБЫЧИ",
                    Page::Auction => "МОНИТОРИНГ АУКЦИОНА",
                    Page::Maps => "КАРТЫ ЛОКАЦИЙ",
                    Page::Guide => "БАЗА ЗНАНИЙ",
                }).size(11.0).color(red).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("●  СИСТЕМА ГОТОВА").size(10.0).color(egui::Color32::from_rgb(105, 190, 130)));
                });
            });
            ui.add_space(18.0);
            match self.page {
                Page::Home => self.home(ui, panel, red, muted),
                Page::Assistant => self.assistant(ui, panel, muted),
                Page::Calculator => self.calculator(ui, panel, red, muted),
                Page::Auction => self.placeholder(ui, panel, "Данные аукциона пока не подключены", "Для реального мониторинга нужен проверенный источник рыночных данных. Приложение не будет выдумывать цены или выдавать фиктивные котировки."),
                Page::Maps => self.placeholder(ui, panel, "Интерактивная карта готовится", "Добавим северные и южные локации, фильтры и маркеры. Нужны проверенные данные карты STALZONE, чтобы не показывать неверные маршруты."),
                Page::Guide => self.placeholder(ui, panel, "Полевой справочник", "Здесь появятся стартовые советы, экипировка, экономика, опасности локаций и ответы для новичков."),
            }
        });
    }
}

impl StalzoneApp {
    fn card(ui: &mut egui::Ui, panel: egui::Color32, title: &str, body: &str) {
        egui::Frame::none().fill(panel).rounding(egui::Rounding::same(12.0)).inner_margin(18.0).show(ui, |ui| {
            ui.set_min_width(180.0);
            ui.label(egui::RichText::new(title).size(15.0).strong());
            ui.add_space(7.0);
            ui.label(egui::RichText::new(body).size(12.0).color(egui::Color32::from_rgb(155, 165, 175)));
        });
    }

    fn home(&mut self, ui: &mut egui::Ui, panel: egui::Color32, red: egui::Color32, muted: egui::Color32) {
        ui.heading(egui::RichText::new("Добро пожаловать в Зону.").size(30.0).strong());
        ui.label(egui::RichText::new("Инструменты отряда — в одном окне. Без лишних переходов.").color(muted));
        ui.add_space(24.0);
        ui.columns(2, |cols| {
            Self::card(&mut cols[0], panel, "◉  Помощник", "Подсказки новичкам и быстрые ответы по игре.");
            Self::card(&mut cols[1], panel, "％  Делёж добычи", "Раздели выручку между участниками отряда.");
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            Self::card(&mut cols[0], panel, "⇄  Аукцион", "Подключение источника цен — следующий этап.");
            Self::card(&mut cols[1], panel, "⌖  Карты", "Северные и южные локации — следующий этап.");
        });
        ui.add_space(22.0);
        ui.label(egui::RichText::new("БЫСТРЫЙ СТАРТ").size(11.0).color(red).strong());
        ui.label("Начни с калькулятора: введи общую сумму продажи и количество игроков.");
    }

    fn assistant(&mut self, ui: &mut egui::Ui, panel: egui::Color32, muted: egui::Color32) {
        Self::card(ui, panel, "STAL — напарник отряда", "Нажми кнопку записи, произнеси команду, и встроенная модель Whisper распознает русскую речь локально. Интернет и языковые пакеты Windows не нужны.");
        ui.add_space(12.0);
        let button_text = if self.voice_busy { "●  СЛУШАЮ  ·  ДО 5 СЕКУНД" } else { "🎙  НАЖМИ И СКАЖИ КОМАНДУ" };
        if ui.add_enabled(!self.voice_busy, egui::Button::new(button_text).min_size(egui::vec2(280.0, 48.0))).clicked() {
            let model_path = std::env::current_exe().ok()
                .and_then(|p| p.parent().map(|d| d.join("models").join("ggml-tiny.bin")))
                .unwrap_or_else(|| std::path::PathBuf::from("models/ggml-tiny.bin"));
            let (tx, rx) = mpsc::channel();
            self.voice_rx = Some(rx);
            self.voice_busy = true;
            self.voice_status = "Запись началась. Говори сейчас…".into();
            std::thread::spawn(move || {
                let result = crate::voice::record_and_transcribe(&model_path, 5);
                let _ = tx.send(result);
            });
        }
        ui.label(egui::RichText::new(&self.voice_status).size(12.0).color(muted));
        ui.add_space(14.0);
        ui.label(egui::RichText::new("КОМАНДЫ ДЛЯ ПРОВЕРКИ").color(muted).size(11.0).strong());
        ui.label("Введи фразу так, как её должен распознать микрофон:");
        ui.text_edit_singleline(&mut self.note);
        if ui.button("Обработать команду").clicked() && !self.note.trim().is_empty() {
            match crate::voice::parse_intent(&self.note) {
                crate::voice::VoiceIntent::SplitLoot { amount, players } => {
                    if let Some((each, remainder)) = crate::voice::split_evenly(amount, players) {
                        self.note = format!("Результат: каждому по {each}. Остаток: {remainder}.");
                        self.page = Page::Calculator;
                        self.amount = amount.to_string();
                        self.players = players.to_string();
                    }
                }
                crate::voice::VoiceIntent::Help => {
                    self.note = "Я умею делить добычу голосовой командой. Например: «СТАЛ, раздели 800000 на двоих».".into();
                }
                crate::voice::VoiceIntent::Unknown => {
                    self.note = "Команду не понял. Попробуй: «СТАЛ, раздели 800000 на двоих».".into();
                }
            }
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new("МИКРОФОН И РЕЧЬ").color(muted).size(11.0).strong());
        ui.label("Голосовой ввод уже подключён. Голосовой ответ и активация по имени STAL — следующие этапы разработки.");
        ui.add_space(8.0);
        ui.label(egui::RichText::new("План: встроенная русская модель распознавания + системный аудиовывод. Все ресурсы будут упакованы в установщик приложения.").size(11.0).color(muted));
    }

    fn calculator(&mut self, ui: &mut egui::Ui, panel: egui::Color32, red: egui::Color32, muted: egui::Color32) {
        ui.label(egui::RichText::new("Узнай, сколько получает каждый участник.").color(muted));
        ui.add_space(14.0);
        egui::Frame::none().fill(panel).rounding(egui::Rounding::same(14.0)).inner_margin(22.0).show(ui, |ui| {
            ui.set_max_width(520.0);
            ui.label("ОБЩАЯ СУММА ПОСЛЕ ПРОДАЖИ");
            ui.add(egui::TextEdit::singleline(&mut self.amount).hint_text("Например: 150000").desired_width(f32::INFINITY));
            ui.add_space(12.0);
            ui.label("КОЛИЧЕСТВО ИГРОКОВ");
            ui.add(egui::TextEdit::singleline(&mut self.players).hint_text("2 или 3").desired_width(120.0));
            ui.add_space(18.0);
            let amount = self.amount.trim().replace(' ', "").parse::<u64>();
            let players = self.players.trim().parse::<u64>();
            match (amount, players) {
                (Ok(total), Ok(count)) if count > 0 && count <= 20 => {
                    let each = total / count;
                    let remainder = total % count;
                    ui.label(egui::RichText::new(format!("{each}")).size(32.0).strong().color(red));
                    ui.label(format!("На каждого игрока • остаток: {remainder}"));
                    if remainder > 0 {
                        ui.label(egui::RichText::new("Остаток можно оставить в общем фонде или распределить вручную.").size(11.0).color(muted));
                    }
                }
                _ => { ui.label(egui::RichText::new("Введи целую сумму и количество игроков от 1 до 20.").color(red)); }
            }
        });
    }

    fn placeholder(&self, ui: &mut egui::Ui, panel: egui::Color32, title: &str, body: &str) {
        Self::card(ui, panel, title, body);
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("STALZONE Companion")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native("STALZONE Companion", options, Box::new(|_cc| Ok(Box::new(StalzoneApp::default()))))
}
