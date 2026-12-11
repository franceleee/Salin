//! [Claude] 1.0.11 (Franz): one page at a time. The window has three tabs
//! (Live, Media, Guide); the one in front fills the window. There are no
//! panels, dividers or tabs to move. This replaces the 1.0.3–1.0.10 dock.
//!
//! [Claude] 1.0.12 (Franz): that single column is now the Narrow layout. The
//! Wide layout (the default) shows two panels side by side on Live (captions
//! left, settings right) and Media (player left, the rest right), split by a
//! divider that can be dragged; ↺ on it puts it back. Guide stays one panel.

use crate::theme;
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};

pub const TAB_ROW: f32 = 30.0;

/// [Claude] 1.0.12: narrower than this, Wide shows one column like Narrow.
pub const WIDE_MIN_WIDTH: f32 = 900.0;
/// The divider's default place: the left panel's share of the width.
pub const LIVE_SPLIT: f32 = 0.45;
pub const MEDIA_SPLIT: f32 = 0.6;
/// The divider's width, and the narrowest a panel can be dragged to.
const GUTTER: f32 = 12.0;
const MIN_PANEL: f32 = 300.0;

/// [Claude] 1.0.12 (Franz): two panels side by side, or one column.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageLayout {
    #[default]
    Wide,
    Narrow,
}

/// Whether a page this wide shows two panels.
pub fn is_wide(layout: PageLayout, width: f32) -> bool {
    layout == PageLayout::Wide && width >= WIDE_MIN_WIDTH
}

/// The left panel's share, kept so neither panel is narrower than MIN_PANEL
/// (or half of the room, when there is less).
pub fn clamp_split(fraction: f32, usable: f32) -> f32 {
    let usable = usable.max(1.0);
    let least = (MIN_PANEL.min(usable / 2.0) / usable).clamp(0.0, 0.5);
    if fraction.is_finite() { fraction.clamp(least, 1.0 - least) } else { 0.5 }
}

/// [Claude] 1.0.12: splits `rect` into a left and a right panel at
/// `fraction` of its width. The divider between them can be dragged;
/// ↺ at its top (Bakal's reset button) or a double-click on it puts back
/// `default`.
pub fn split(ui: &mut egui::Ui, rect: egui::Rect, id: impl std::hash::Hash, fraction: &mut f32, default: f32) -> (egui::Rect, egui::Rect) {
    let usable = (rect.width() - GUTTER).max(1.0);
    *fraction = clamp_split(*fraction, usable);
    let x = (rect.left() + usable * *fraction).round();
    let gutter = egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(x + GUTTER, rect.bottom()));
    let reset_rect = egui::Rect::from_min_size(egui::pos2(gutter.left(), gutter.top() + 2.0), egui::vec2(GUTTER, 18.0));
    let drag_rect = egui::Rect::from_min_max(egui::pos2(gutter.left(), reset_rect.bottom() + 2.0), gutter.max);
    let id = egui::Id::new(("salin_split", id));
    let response = ui.interact(drag_rect, id, egui::Sense::click_and_drag());
    if response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            *fraction = clamp_split((pointer.x - GUTTER / 2.0 - rect.left()) / usable, usable);
        }
    }
    if response.double_clicked() {
        *fraction = clamp_split(default, usable);
    }
    let active = response.hovered() || response.dragged();
    let response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    response.on_hover_text("Drag to resize the panels. Double-click or ↺ puts the divider back.");
    let line_width = if active { 3.0 } else { 1.0 };
    let line = egui::Rect::from_center_size(egui::pos2(gutter.center().x, (drag_rect.top() + drag_rect.bottom()) / 2.0), egui::vec2(line_width, drag_rect.height()));
    ui.painter().rect_filled(line, 0.0, if active { theme::accent() } else { TAB_ON });
    let at_default = (*fraction - clamp_split(default, usable)).abs() < 0.002;
    let reset = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(reset_rect).id_salt((id, "reset")), |ui| {
        crate::controls::slider_reset_button(ui, at_default, "Put the divider back where it started")
    });
    if reset.inner {
        *fraction = clamp_split(default, usable);
    }
    let left = egui::Rect::from_min_max(rect.min, egui::pos2(gutter.left(), rect.bottom()));
    let right = egui::Rect::from_min_max(egui::pos2(gutter.right(), rect.top()), rect.max);
    (left, right)
}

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
    /// [Claude] 1.0.23 (Franz): what Salin recorded (errors, warnings, what
    /// each part did). Only shown while developer mode is on.
    Console,
}

pub const ALL_TABS: [MainTab; 4] = [MainTab::Live, MainTab::Media, MainTab::Guide, MainTab::Console];

/// [Claude] 1.0.23: the tabs in the row; Console only in developer mode.
pub fn shown_tabs(developer_mode: bool) -> &'static [MainTab] {
    if developer_mode { &ALL_TABS } else { &ALL_TABS[..3] }
}

impl MainTab {
    pub fn name(self) -> &'static str {
        match self {
            MainTab::Live => "Live",
            MainTab::Media => "Media",
            MainTab::Guide => "Guide",
            MainTab::Console => "Console",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            MainTab::Live => "Live translation: the transcript, language, engine, music, speaker names, the subtitle overlay and Salin's settings.",
            MainTab::Media => "The VoiceID player and timeline, with People, Speakers, Map, Matching and Songs under it.",
            MainTab::Guide => "What every button and setting does.",
            MainTab::Console => "Developer mode: every error, warning and step Salin recorded this session, with the time and the part it came from. The same lines are in the log file.",
        }
    }

    /// Ctrl+1, Ctrl+2, Ctrl+3, Ctrl+4.
    fn key(self) -> egui::Key {
        match self {
            MainTab::Live => egui::Key::Num1,
            MainTab::Media => egui::Key::Num2,
            MainTab::Guide => egui::Key::Num3,
            MainTab::Console => egui::Key::Num4,
        }
    }
}

/// The tab row across the top of the page. Returns true when the tab changed.
/// [Claude] 1.0.23: `shown` is the tabs to show (see `shown_tabs`); a name
/// can carry a count, e.g. "Console (2)".
pub fn tab_row(ui: &mut egui::Ui, tab: &mut MainTab, shown: &[MainTab], label: impl Fn(MainTab) -> String) -> bool {
    let before = *tab;
    for &t in shown {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, t.key())) {
            *tab = t;
        }
    }
    let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), TAB_ROW));
    ui.painter().rect_filled(row, 0.0, theme::grip_fill());
    let font = egui::FontId::proportional(14.0);
    let mut x = row.left() + 6.0;
    for (n, &t) in shown.iter().enumerate() {
        let name = label(t);
        let w = ui.fonts(|f| f.layout_no_wrap(name.clone(), font.clone(), Color32::WHITE).size().x) + 36.0;
        let rect = egui::Rect::from_min_size(egui::pos2(x, row.top() + 2.0), egui::vec2(w, TAB_ROW - 2.0));
        let r = ui.interact(rect, egui::Id::new(("salin_main_tab", t)), egui::Sense::click());
        let on = *tab == t;
        let fill = if on { TAB_ON } else if r.hovered() { Color32::from_rgb(34, 37, 46) } else { TAB_FILL };
        ui.painter().rect_filled(rect, 0.0, fill);
        if on {
            ui.painter().rect_filled(egui::Rect::from_min_size(rect.left_top(), egui::vec2(w, 2.0)), 0.0, theme::accent());
        }
        let color = if on { Color32::WHITE } else { theme::muted() };
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &name, font.clone(), color);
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
                assert!(tab_row(ui, &mut tab, shown_tabs(false), |t| t.name().to_owned()));
            });
        });
        assert_eq!(tab, MainTab::Media);
        let json = serde_json::to_string(&MainTab::Guide).unwrap();
        assert_eq!(json, "\"guide\"");
        assert_eq!(serde_json::from_str::<MainTab>(&json).unwrap(), MainTab::Guide);
        // [Claude] 1.0.23: Ctrl+4 is the Console only while it is shown.
        let key4 = egui::Event::Key { key: egui::Key::Num4, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
        for (developer, expected) in [(false, MainTab::Media), (true, MainTab::Console)] {
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events: vec![key4.clone()], ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    tab_row(ui, &mut tab, shown_tabs(developer), |t| t.name().to_owned());
                });
            });
            assert_eq!(tab, expected);
        }
        assert_eq!(serde_json::to_string(&MainTab::Console).unwrap(), "\"console\"");
    }

    /// [Claude] 1.0.12: Wide needs room; the divider keeps both panels usable.
    #[test]
    fn wide_layout_and_divider_limits() {
        assert!(is_wide(PageLayout::Wide, 1280.0));
        assert!(!is_wide(PageLayout::Wide, 760.0));
        assert!(!is_wide(PageLayout::Narrow, 1920.0));
        let usable = 1000.0;
        assert_eq!(clamp_split(0.45, usable), 0.45);
        assert!((clamp_split(0.0, usable) - 0.3).abs() < 1e-6);
        assert!((clamp_split(1.0, usable) - 0.7).abs() < 1e-6);
        assert_eq!(clamp_split(f32::NAN, usable), 0.5);
        assert_eq!(clamp_split(0.1, 400.0), 0.5);
        assert_eq!(serde_json::to_string(&PageLayout::Narrow).unwrap(), "\"narrow\"");
    }

    /// Dragging the divider moves it; a double-click puts it back.
    #[test]
    fn divider_drags_and_resets() {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1212.0, 600.0));
        let mut fraction = LIVE_SPLIT;
        let frame = |events: Vec<egui::Event>, time: f64, fraction: &mut f32| {
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events, time: Some(time), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                    let (left, right) = split(ui, screen, "test", fraction, LIVE_SPLIT);
                    assert!(left.right() < right.left());
                });
            });
        };
        let x = 1200.0 * LIVE_SPLIT + 6.0;
        let at = |x: f32| egui::pos2(x, 300.0);
        let press = |x: f32, pressed: bool| egui::Event::PointerButton { pos: at(x), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(vec![egui::Event::PointerMoved(at(x))], 0.0, &mut fraction);
        frame(vec![press(x, true)], 0.1, &mut fraction);
        frame(vec![egui::Event::PointerMoved(at(x + 60.0))], 0.2, &mut fraction);
        frame(vec![egui::Event::PointerMoved(at(x + 120.0))], 0.3, &mut fraction);
        frame(vec![press(x + 120.0, false)], 0.4, &mut fraction);
        assert!((fraction - (LIVE_SPLIT + 0.1)).abs() < 0.01, "dragged to {fraction}");
        let x = 1200.0 * fraction + 6.0;
        frame(vec![egui::Event::PointerMoved(at(x))], 1.0, &mut fraction);
        frame(vec![press(x, true), press(x, false)], 1.05, &mut fraction);
        frame(vec![press(x, true), press(x, false)], 1.15, &mut fraction);
        frame(vec![], 1.2, &mut fraction);
        assert!((fraction - LIVE_SPLIT).abs() < 1e-6, "double-click left it at {fraction}");
    }
}
