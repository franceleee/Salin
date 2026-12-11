//! [Claude] 1.0.23 (Franz): the Console tab, shown while developer mode is on.
//! It lists every line the console (console.rs) recorded this session: errors,
//! warnings and what each part of Salin did, with the time and the part.
//! The same lines are in the log file, which is written whether this tab is
//! shown or not.

use crate::console::{self, Level, Line, Part};
use crate::{controls, theme};
use eframe::egui::{self, Color32, RichText};
use std::collections::VecDeque;

/// Lines kept on the page (the log file keeps everything).
const KEEP: usize = 20_000;
const ERROR_COLOR: Color32 = Color32::from_rgb(235, 110, 110);
const WARNING_COLOR: Color32 = Color32::from_rgb(232, 196, 136);

/// Which lines the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    All,
    Problems,
    Errors,
}

impl Show {
    fn keeps(self, level: Level) -> bool {
        match self {
            Show::All => true,
            Show::Problems => level >= Level::Warning,
            Show::Errors => level == Level::Error,
        }
    }
}

pub struct ConsolePage {
    lines: VecDeque<Line>,
    /// The last line taken from the console.
    last: u64,
    pub show: Show,
    pub part: Option<Part>,
    pub search: String,
    pub follow: bool,
    notice: String,
    /// [Claude] 1.0.25 (Franz: knowing it copied correctly is a big deal):
    /// the last copy, checked by reading the clipboard back. (worked, what, when)
    copied: Option<(bool, String, std::time::Instant)>,
}

/// Shown this long after a copy that worked (a failed copy stays).
const COPIED_SHOWN: std::time::Duration = std::time::Duration::from_secs(6);
const COPIED_COLOR: Color32 = Color32::from_rgb(120, 200, 130);


impl Default for ConsolePage {
    fn default() -> Self {
        Self { lines: VecDeque::new(), last: 0, show: Show::All, part: None, search: String::new(), follow: true, notice: String::new(), copied: None }
    }
}

impl ConsolePage {
    /// Takes the lines recorded since the last frame.
    pub fn pull(&mut self) {
        let new = console::lines_after(self.last);
        if let Some(line) = new.last() {
            self.last = line.seq;
        }
        self.lines.extend(new);
        while self.lines.len() > KEEP {
            self.lines.pop_front();
        }
    }

    /// Errors on the page (for the tab's name).
    pub fn error_count(&self) -> usize {
        self.lines.iter().filter(|l| l.level == Level::Error).count()
    }

    /// The lines the filters let through.
    pub fn shown(&self) -> Vec<&Line> {
        let search = self.search.trim().to_lowercase();
        self.lines
            .iter()
            .filter(|l| self.show.keeps(l.level))
            .filter(|l| self.part.is_none_or(|p| p == l.part))
            .filter(|l| search.is_empty() || l.text.to_lowercase().contains(&search) || l.part.name().to_lowercase().contains(&search))
            .collect()
    }

    pub fn show_page(&mut self, ui: &mut egui::Ui) {
        self.pull();
        let errors = self.error_count();
        let warnings = self.lines.iter().filter(|l| l.level == Level::Warning).count();
        controls::section_title(ui, "Console");
        ui.label(
            RichText::new(format!(
                "Everything Salin recorded this session: {} line{}, {errors} error{}, {warnings} warning{}. The same lines are in the log file (kept {} days).",
                self.lines.len(),
                if self.lines.len() == 1 { "" } else { "s" },
                if errors == 1 { "" } else { "s" },
                if warnings == 1 { "" } else { "s" },
                console::KEEP_DAYS
            ))
            .size(11.0)
            .color(theme::muted()),
        );
        if let Some(problem) = console::file_problem() {
            ui.label(RichText::new(format!("The log file can't be written: {problem}")).size(11.0).color(WARNING_COLOR));
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let shows = [(Show::All, "Everything"), (Show::Problems, "Warnings and errors"), (Show::Errors, "Errors")];
            egui::ComboBox::from_id_salt("salin_console_show")
                .selected_text(shows.iter().find(|(s, _)| *s == self.show).map(|(_, t)| *t).unwrap_or("Everything"))
                .icon(controls::dropdown_icon)
                .show_ui(ui, |ui| {
                    for (choice, text) in shows {
                        ui.selectable_value(&mut self.show, choice, text);
                    }
                })
                .response
                .on_hover_text("Which lines to show.");
            egui::ComboBox::from_id_salt("salin_console_part")
                .selected_text(self.part.map(|p| p.name()).unwrap_or("Every part"))
                .icon(controls::dropdown_icon)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.part, None, "Every part");
                    for part in Part::ALL {
                        ui.selectable_value(&mut self.part, Some(part), part.name());
                    }
                })
                .response
                .on_hover_text("Only the lines from one part of Salin.");
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search").desired_width(160.0)).on_hover_text("Only lines with this text.");
            ui.checkbox(&mut self.follow, "Follow new lines").on_hover_text("Keeps the newest line in view.");
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copy").on_hover_text("Copies the lines shown (with the filters) to the clipboard.").clicked() {
                let _ = self.copy_shown();
            }
            if ui.button("Clear").on_hover_text("Empties this page. The log file keeps every line.").clicked() {
                self.lines.clear();
                self.notice = "Cleared (the log file still has every line)".to_owned();
            }
            if let Some(folder) = console::log_folder() {
                if ui.button("Open log folder").on_hover_text(format!("Opens {} in File Explorer.", folder.display())).clicked() {
                    self.notice = match std::process::Command::new("explorer").arg(&folder).spawn() {
                        Ok(_) => String::new(),
                        Err(error) => format!("File Explorer could not be opened: {error}"),
                    };
                }
            }
            // [Claude] 1.0.25: what was copied, in green, or why it wasn't, in red.
            if let Some((worked, what, at)) = &self.copied {
                if !*worked {
                    ui.label(RichText::new(format!("✗ {what}")).size(12.0).strong().color(ERROR_COLOR));
                } else if at.elapsed() < COPIED_SHOWN {
                    ui.label(RichText::new(format!("✓ {what}")).size(12.0).strong().color(COPIED_COLOR));
                    ui.ctx().request_repaint_after(COPIED_SHOWN.saturating_sub(at.elapsed()));
                }
            }
            if !self.notice.is_empty() {
                ui.label(RichText::new(&self.notice).size(11.0).color(theme::muted()));
            }
        });
        ui.add_space(4.0);
        let shown = self.shown();
        if shown.is_empty() {
            ui.label(RichText::new(if self.lines.is_empty() { "Nothing recorded yet." } else { "No line matches the filters." }).color(theme::muted()));
            return;
        }
        let font = egui::FontId::monospace(12.0);
        let row_height = ui.fonts(|f| f.row_height(&font)) + 2.0;
        let mut copied = None;
        let mut copy_all = false;
        egui::Frame::none().fill(theme::field_fill()).inner_margin(egui::Margin::same(6.0)).show(ui, |ui| {
            egui::ScrollArea::both()
                .id_salt("salin_console_lines")
                .auto_shrink([false, false])
                .stick_to_bottom(self.follow)
                .show_rows(ui, row_height, shown.len(), |ui, range| {
                    for line in &shown[range] {
                        let (level_color, text_color) = match line.level {
                            Level::Error => (ERROR_COLOR, ERROR_COLOR),
                            Level::Warning => (WARNING_COLOR, WARNING_COLOR),
                            Level::Info => (theme::muted(), Color32::from_gray(215)),
                        };
                        let mut job = egui::text::LayoutJob::default();
                        let mut add = |text: &str, color: Color32| job.append(text, 0.0, egui::TextFormat::simple(font.clone(), color));
                        add(&format!("{}  ", line.time), theme::muted());
                        add(&format!("{:<5}  ", line.level.name()), level_color);
                        add(&format!("[{}]  ", line.part.name()), theme::accent());
                        add(&line.text.replace('\n', "  ⏎  "), text_color);
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        let response = ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend).sense(egui::Sense::click()));
                        let response = response.on_hover_text(format!("{}\n\nClick to copy this line. Right-click for more.", line.text));
                        if response.clicked() {
                            copied = Some(line.formatted());
                        }
                        // [Claude] 1.0.25 (Franz): right-click copies too.
                        response.context_menu(|ui| {
                            if ui.button("Copy this line").clicked() {
                                copied = Some(line.formatted());
                                ui.close_menu();
                            }
                            if ui.button("Copy all lines shown").clicked() {
                                copy_all = true;
                                ui.close_menu();
                            }
                        });
                    }
                });
        });
        if let Some(text) = copied {
            self.copy(&text, "Copied 1 line".to_owned());
        }
        if copy_all {
            let _ = self.copy_shown();
        }
    }

    /// Copies the console lines shown (with the filters). Returns the
    /// confirmation ("✓ Copied 12 console lines" or "✗ Not copied: …").
    pub fn copy_shown(&mut self) -> String {
        let shown = self.shown();
        let count = shown.len();
        let text = shown.iter().map(|l| l.formatted()).collect::<Vec<_>>().join("\n");
        self.copy(&text, format!("Copied {count} console line{}", if count == 1 { "" } else { "s" }));
        match &self.copied {
            Some((true, what, _)) => format!("✓ {what}"),
            Some((false, what, _)) => format!("✗ {what}"),
            None => String::new(),
        }
    }

    fn copy(&mut self, text: &str, done: String) {
        self.copied = Some(match controls::copy_checked(text) {
            Ok(()) => (true, done, std::time::Instant::now()),
            Err(error) => (false, format!("Not copied: {error}"), std::time::Instant::now()),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_pick_the_lines() {
        let mut page = ConsolePage::default();
        let line = |seq: u64, level: Level, part: Part, text: &str| Line { seq, time: "12:00:00.000".to_owned(), level, part, text: text.to_owned() };
        page.lines.extend([
            line(1, Level::Info, Part::App, "Salin started"),
            line(2, Level::Warning, Part::Voice, "The output is not connected"),
            line(3, Level::Error, Part::Gemini, "Gemini closed the connection"),
        ]);
        assert_eq!(page.shown().len(), 3);
        page.show = Show::Problems;
        assert_eq!(page.shown().len(), 2);
        page.show = Show::Errors;
        assert_eq!(page.shown().len(), 1);
        page.show = Show::All;
        page.part = Some(Part::Voice);
        assert_eq!(page.shown()[0].seq, 2);
        page.part = None;
        page.search = "CONNECTION".to_owned();
        assert_eq!(page.shown()[0].seq, 3);
        page.search = "gemini".to_owned();
        assert_eq!(page.shown().len(), 1, "the part's name is searched too");
        assert_eq!(page.error_count(), 1);
    }

    #[test]
    fn page_draws_headless() {
        crate::console::warn(Part::Media, "console page test line");
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut page = ConsolePage::default();
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0))), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| page.show_page(ui));
            });
        }
        assert!(page.lines.iter().any(|l| l.text == "console page test line"));
    }
}
