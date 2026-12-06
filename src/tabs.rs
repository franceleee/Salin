//! [Claude] 1.0.11 (Franz): one page at a time. The window has three tabs
//! (Live, Media, Guide); the one in front fills the window. There are no
//! panels, dividers or tabs to move. This replaces the 1.0.3–1.0.10 dock.

use crate::theme;
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};

pub const TAB_ROW: f32 = 30.0;

const TAB_FILL: Color32 = Color32::from_rgb(30, 33, 41);
const TAB_ON: Color32 = Color32::from_rgb(38, 42, 52);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MainTab {
    /// Live translation: transcript, translate, engine, overlay and app settings.
    #[default]
    Live,
    /// The VoiceID player with People, Speakers, Map, Matching and Songs under it.
    Media,
    Guide,
}

pub const ALL_TABS: [MainTab; 3] = [MainTab::Live, MainTab::Media, MainTab::Guide];

impl MainTab {
    pub fn name(self) -> &'static str {
        match self {
            MainTab::Live => "Live",
            MainTab::Media => "Media",
            MainTab::Guide => "Guide",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            MainTab::Live => "Live translation: the transcript, language, engine, music, speaker names, the subtitle overlay and Salin's settings.",
            MainTab::Media => "The VoiceID player and timeline, with People, Speakers, Map, Matching and Songs under it.",
            MainTab::Guide => "What every button and setting does.",
        }
    }

    /// Ctrl+1, Ctrl+2, Ctrl+3.
    fn key(self) -> egui::Key {
        match self {
            MainTab::Live => egui::Key::Num1,
            MainTab::Media => egui::Key::Num2,
            MainTab::Guide => egui::Key::Num3,
        }
    }
}

/// The tab row across the top of the page. Returns true when the tab changed.
pub fn tab_row(ui: &mut egui::Ui, tab: &mut MainTab) -> bool {
    let before = *tab;
    for t in ALL_TABS {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, t.key())) {
            *tab = t;
        }
    }
    let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), TAB_ROW));
    ui.painter().rect_filled(row, 0.0, theme::grip_fill());
    let font = egui::FontId::proportional(14.0);
    let mut x = row.left() + 6.0;
    for (n, t) in ALL_TABS.into_iter().enumerate() {
        let w = ui.fonts(|f| f.layout_no_wrap(t.name().to_owned(), font.clone(), Color32::WHITE).size().x) + 36.0;
        let rect = egui::Rect::from_min_size(egui::pos2(x, row.top() + 2.0), egui::vec2(w, TAB_ROW - 2.0));
        let r = ui.interact(rect, egui::Id::new(("salin_main_tab", t)), egui::Sense::click());
        let on = *tab == t;
        let fill = if on { TAB_ON } else if r.hovered() { Color32::from_rgb(34, 37, 46) } else { TAB_FILL };
        ui.painter().rect_filled(rect, 0.0, fill);
        if on {
            ui.painter().rect_filled(egui::Rect::from_min_size(rect.left_top(), egui::vec2(w, 2.0)), 0.0, theme::accent());
        }
        let color = if on { Color32::WHITE } else { theme::muted() };
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, t.name(), font.clone(), color);
        if r.on_hover_text(format!("{}  (Ctrl+{})\n{}", t.name(), n + 1, t.tip())).clicked() {
            *tab = t;
        }
        x += w + 2.0;
    }
    ui.allocate_rect(row, egui::Sense::hover());
    *tab != before
}

/// A small row of choices (Media's People / Speakers / … switch).
pub fn switch_row<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, choices: &[(T, &str, &str)]) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (choice, name, tip) in choices {
            let on = *value == *choice;
            let text = RichText::new(*name).size(13.0).color(if on { Color32::WHITE } else { theme::muted() });
            let button = egui::Button::new(text).fill(if on { TAB_ON } else { TAB_FILL }).min_size(egui::vec2(84.0, 24.0));
            if ui.add(button).on_hover_text(*tip).clicked() && !on {
                *value = *choice;
                changed = true;
            }
        }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_switch_by_click_and_keys_and_save() {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut tab = MainTab::Live;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0));
        let key = egui::Event::Key { key: egui::Key::Num2, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events: vec![key], ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(tab_row(ui, &mut tab));
            });
        });
        assert_eq!(tab, MainTab::Media);
        let json = serde_json::to_string(&MainTab::Guide).unwrap();
        assert_eq!(json, "\"guide\"");
        assert_eq!(serde_json::from_str::<MainTab>(&json).unwrap(), MainTab::Guide);
    }
}
