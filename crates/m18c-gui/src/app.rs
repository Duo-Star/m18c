use eframe::egui;
use m18c_ui::{Palette, ThemeMode, chip, filled_button, outlined_button, widgets};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nav {
    Search,
    Library,
    Downloads,
    Settings,
}

impl Nav {
    const ALL: [Self; 4] = [Self::Search, Self::Library, Self::Downloads, Self::Settings];

    const fn label(self) -> &'static str {
        match self {
            Self::Search => "Search",
            Self::Library => "Library",
            Self::Downloads => "Downloads",
            Self::Settings => "Settings",
        }
    }
}

pub struct M18cApp {
    mode: ThemeMode,
    applied_mode: ThemeMode,
    nav: Nav,
    search: String,
    prefetch: u32,
    notifications: bool,
}

impl M18cApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mode = ThemeMode::Dark;
        m18c_ui::apply(&cc.egui_ctx, mode);
        Self {
            mode,
            applied_mode: mode,
            nav: Nav::Search,
            search: String::new(),
            prefetch: 3,
            notifications: true,
        }
    }

    fn top_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("top_bar").show(root, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("m18c");
                ui.label(
                    egui::RichText::new("Phase 0 · design system spike")
                        .size(12.0)
                        .weak(),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.mode.is_dark() {
                        "Light theme"
                    } else {
                        "Dark theme"
                    };
                    if ui.button(label).clicked() {
                        self.mode = self.mode.toggled();
                    }
                    ui.label(egui::RichText::new(format!("v{}", m18c_app::domain::VERSION)).weak());
                });
            });
            ui.add_space(6.0);
        });
    }

    fn nav(&mut self, root: &mut egui::Ui) {
        egui::Panel::left("nav")
            .exact_size(190.0)
            .resizable(false)
            .show(root, |ui| {
                ui.add_space(8.0);
                for item in Nav::ALL {
                    let selected = self.nav == item;
                    if ui
                        .add_sized(
                            [ui.available_width(), 40.0],
                            egui::Button::new(item.label()).selected(selected),
                        )
                        .clicked()
                    {
                        self.nav = item;
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Desktop · Android").size(11.0).weak());
                    ui.label(
                        egui::RichText::new("No WebView · egui 0.38")
                            .size(11.0)
                            .weak(),
                    );
                });
            });
    }

    fn central(&mut self, root: &mut egui::Ui) {
        egui::CentralPanel::default().show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(4.0);
                ui.heading(format!("{} · Phase 0", self.nav.label()));
                ui.label(
                    "This window validates the windowing, Material 3 tokens and \
                     the shared core wiring. Real screens land in Phase 5.",
                );
                ui.add_space(12.0);

                let palette = Palette::for_mode(self.mode);
                m18c_ui::card(ui, |ui| {
                    ui.heading("Material 3 color roles");
                    ui.add_space(4.0);
                    widgets::palette_row(ui, palette);
                });

                ui.add_space(12.0);
                m18c_ui::card(ui, |ui| {
                    ui.heading("Controls");
                    ui.add_space(4.0);

                    ui.horizontal_wrapped(|ui| {
                        if filled_button(ui, "Primary").clicked() {
                            tracing::info!("primary button clicked");
                        }
                        if outlined_button(ui, "Outlined").clicked() {
                            tracing::info!("outlined button clicked");
                        }
                        chip(ui, "Chip");
                        chip(ui, "Touch target 48dp");
                    });

                    ui.add_space(8.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("Search comics…")
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.add(
                        egui::Slider::new(&mut self.prefetch, 1..=8).text("Reader prefetch pages"),
                    );

                    ui.add_space(8.0);
                    ui.checkbox(&mut self.notifications, "Download notifications");

                    ui.add_space(8.0);
                    ui.add(
                        egui::ProgressBar::new(0.72)
                            .show_percentage()
                            .text("Chapter download"),
                    );
                });

                ui.add_space(12.0);
                m18c_ui::card(ui, |ui| {
                    ui.heading("Architecture");
                    for line in [
                        "m18c-domain — pure types, no I/O",
                        "m18c-core — ports and state machines",
                        "m18c-infra — reqwest / fs / platform adapters",
                        "m18c-app — shared application services",
                        "m18c-ui — Material 3 tokens and widgets",
                        "m18c-gui / m18c-cli — thin frontends",
                    ] {
                        ui.label(format!("• {line}"));
                    }
                });

                ui.add_space(12.0);
                m18c_ui::card(ui, |ui| {
                    ui.heading("Phase 0 checklist");
                    for line in [
                        "Workspace and layer rules",
                        "Desktop window",
                        "Android build target",
                        "Material 3 spike",
                        "CI: fmt / clippy / test / layers",
                    ] {
                        ui.label(format!("☐ {line}"));
                    }
                });

                ui.add_space(16.0);
                ui.label(egui::RichText::new(m18c_app::banner()).size(11.0).weak());
            });
        });
    }
}

impl eframe::App for M18cApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.mode != self.applied_mode {
            m18c_ui::apply(&ctx, self.mode);
            self.applied_mode = self.mode;
        }

        self.top_bar(ui);
        self.nav(ui);
        self.central(ui);
    }
}
