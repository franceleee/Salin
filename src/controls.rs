//! Panel controls ported from Itsurang Bakal 1.2.16 (src/panel_layout.rs) so Salin's
//! rows look and behave the same: label, ‹ track ›, sunken number box (mouse wheel
//! once clicked), ↺ reset. Bakal's Guide/Search hooks are left out; tooltips use
//! plain hover text.

use eframe::egui::{self, Rect, Vec2};
use std::ops::RangeInclusive;

/// The width of every panel number box.
pub const ROW_BOX_WIDTH: f32 = 70.0;
const ROW_ARROW_WIDTH: f32 = 12.0;
const ROW_RESET_WIDTH: f32 = 12.0;
const ROW_GAP: f32 = 2.0;
const ROW_RIGHT_PART: f32 = ROW_GAP + ROW_ARROW_WIDTH + ROW_GAP + ROW_BOX_WIDTH + ROW_GAP + ROW_RESET_WIDTH;
const ROW_MIN_TRACK: f32 = 24.0;
const DROPDOWN_MIN_WIDTH: f32 = 48.0;
/// How far a touchpad must scroll (in points) to count as one wheel notch.
const WHEEL_POINTS_PER_NOTCH: f32 = 50.0;
/// Labels get a fixed column so every track starts at the same place.
const LABEL_WIDTH: f32 = 92.0;

fn decimal_places_for_step(step: f32) -> usize {
    let mut scaled = step.abs() as f64;
    for decimals in 0..=6 {
        if (scaled - scaled.round()).abs() <= 1.0e-6 {
            return decimals;
        }
        scaled *= 10.0;
    }
    6
}

fn slider_step_arrow(ui: &mut egui::Ui, increase: bool) -> bool {
    let glyph = if increase { "›" } else { "‹" };
    let tooltip = if increase { "Increase by one step" } else { "Decrease by one step" };
    ui.add_sized([ROW_ARROW_WIDTH, 18.0], egui::Button::new(egui::RichText::new(glyph).size(12.0)).frame(false))
        .on_hover_text(tooltip)
        .clicked()
}

/// Compact unframed reset button shared by every slider row.
pub fn slider_reset_button(ui: &mut egui::Ui, is_default: bool, tooltip: &str) -> bool {
    let glyph = if is_default {
        egui::RichText::new("↺").size(10.0).color(ui.visuals().weak_text_color().gamma_multiply(0.35))
    } else {
        egui::RichText::new("↺").size(10.0)
    };
    let response = ui.add_sized([ROW_RESET_WIDTH, 18.0], egui::Button::new(glyph).frame(false));
    if !is_default {
        response.on_hover_text(tooltip).clicked()
    } else {
        response.on_hover_text("Already at default");
        false
    }
}

/// The sunken look of a box you type in.
fn field_look(visuals: &mut egui::Visuals) {
    let fill = visuals.extreme_bg_color;
    for state in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active] {
        state.weak_bg_fill = fill;
    }
}

fn box_wheel_notches(ui: &egui::Ui, response: &egui::Response) -> i32 {
    if !response.has_focus() || !response.hovered() {
        return 0;
    }
    let rest_id = response.id.with("box_wheel_rest");
    let turned: f32 = ui.input(|input| {
        input
            .events
            .iter()
            .map(|event| match event {
                egui::Event::MouseWheel { unit, delta, modifiers } if !(modifiers.ctrl || modifiers.command) => match unit {
                    egui::MouseWheelUnit::Point => delta.y / WHEEL_POINTS_PER_NOTCH,
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y,
                },
                _ => 0.0,
            })
            .sum()
    });
    ui.ctx().input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
    let total = ui.data(|data| data.get_temp::<f32>(rest_id)).unwrap_or(0.0) + turned;
    let notches = total.trunc();
    ui.data_mut(|data| data.insert_temp(rest_id, total - notches));
    notches as i32
}

fn wheel_step_value(value: f64, notches: i32, step: f64, low: f64, high: f64) -> f64 {
    let step = if step > 0.0 { step } else { 1.0 };
    let (low, high) = if low <= high { (low, high) } else { (high, low) };
    let decimals = decimal_places_for_step(step as f32) as i32;
    let scale = 10.0_f64.powi(decimals);
    let next = ((value + notches as f64 * step) * scale).round() / scale;
    next.clamp(low, high)
}

fn number_box<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: RangeInclusive<N>,
    step: f64,
    build: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> egui::Response {
    let number = build(egui::DragValue::new(value).range(range.clone()));
    let mut response = ui
        .scope(|ui| {
            field_look(ui.visuals_mut());
            ui.add_sized(egui::vec2(ROW_BOX_WIDTH, 18.0), number)
        })
        .inner;
    let notches = box_wheel_notches(ui, &response);
    if notches != 0 {
        let next = wheel_step_value(value.to_f64(), notches, step, range.start().to_f64(), range.end().to_f64());
        let next = N::from_f64(next);
        if next != *value {
            *value = next;
            response.mark_changed();
        }
        ui.data_mut(|data| data.remove::<String>(response.id));
    }
    response
}

fn row_label(ui: &mut egui::Ui, label: &str, help: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(LABEL_WIDTH, 18.0), egui::Sense::hover());
    ui.painter().text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        egui::TextStyle::Body.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    if !help.is_empty() {
        response.on_hover_text(help);
    }
}

fn add_row_slider(ui: &mut egui::Ui, width: f32, slider: egui::Slider<'_>) -> egui::Response {
    ui.spacing_mut().slider_width = width;
    ui.add_sized([width, 18.0], slider)
}

fn track_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() - ROW_RIGHT_PART).max(ROW_MIN_TRACK)
}

/// Bakal's float slider row: label, ‹ track ›, number box, ↺.
pub fn slider_f32(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: f32,
    label: &str,
    suffix: &str,
    help: &str,
    default_value: f32,
) -> bool {
    let minimum = *range.start();
    let maximum = *range.end();
    let step = if step > 0.0 { step } else { ((maximum - minimum) / 100.0).max(f32::EPSILON) };
    let decimals = decimal_places_for_step(step);
    let scale = 10.0_f32.powi(decimals as i32);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        row_label(ui, label, help);
        if slider_step_arrow(ui, false) {
            let next = (((*value - step).max(minimum) * scale).round() / scale).min(maximum);
            if next != *value {
                *value = next;
                changed = true;
            }
        }
        let width = track_width(ui);
        let response = add_row_slider(ui, width, egui::Slider::new(value, range.clone()).step_by(step as f64).show_value(false));
        changed |= response.changed();
        if !help.is_empty() {
            response.on_hover_text(help);
        }
        if slider_step_arrow(ui, true) {
            let next = (((*value + step).min(maximum) * scale).round() / scale).max(minimum);
            if next != *value {
                *value = next;
                changed = true;
            }
        }
        let boxed = number_box(ui, value, range.clone(), step as f64, |number| {
            number.speed(step as f64).fixed_decimals(decimals).suffix(suffix)
        });
        changed |= boxed.changed();
        let is_default = (*value - default_value).abs() < 1.0e-5;
        if slider_reset_button(ui, is_default, &format!("Reset to default ({default_value}{suffix})")) {
            *value = default_value;
            changed = true;
        }
    });
    changed
}

/// Bakal's whole-number slider row with ↺.
pub fn slider_u32(
    ui: &mut egui::Ui,
    value: &mut u32,
    range: RangeInclusive<u32>,
    step: u32,
    label: &str,
    suffix: &str,
    help: &str,
    default_value: u32,
) -> bool {
    let minimum = *range.start();
    let maximum = *range.end();
    let step = step.max(1);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        row_label(ui, label, help);
        if slider_step_arrow(ui, false) {
            let next = value.saturating_sub(step).max(minimum);
            if next != *value {
                *value = next;
                changed = true;
            }
        }
        let width = track_width(ui);
        let response = add_row_slider(ui, width, egui::Slider::new(value, range.clone()).step_by(step as f64).show_value(false));
        changed |= response.changed();
        if !help.is_empty() {
            response.on_hover_text(help);
        }
        if slider_step_arrow(ui, true) {
            let next = value.saturating_add(step).min(maximum);
            if next != *value {
                *value = next;
                changed = true;
            }
        }
        let boxed = number_box(ui, value, range.clone(), step as f64, |number| number.speed(step as f64).suffix(suffix));
        changed |= boxed.changed();
        if slider_reset_button(ui, *value == default_value, &format!("Reset to default ({default_value}{suffix})")) {
            *value = default_value;
            changed = true;
        }
    });
    changed
}

/// A percentage row over a 0..=255 alpha or a 0..=1 factor, shown as 0–100 %.
pub fn slider_percent(ui: &mut egui::Ui, value: &mut f32, label: &str, help: &str, default_value: f32) -> bool {
    slider_percent_upto(ui, value, 1.0, label, help, default_value)
}

/// [Claude] 1.0.24: a percent slider from 0 to `max` (2.0: 200 %).
pub fn slider_percent_upto(ui: &mut egui::Ui, value: &mut f32, max: f32, label: &str, help: &str, default_value: f32) -> bool {
    let mut percent = (*value * 100.0).round();
    let changed = slider_f32(ui, &mut percent, 0.0..=(max * 100.0).round(), 1.0, label, " %", help, (default_value * 100.0).round());
    if changed {
        *value = (percent / 100.0).clamp(0.0, max);
    }
    changed
}

/// Bakal's dropdown ▾ part, split from the shown choice by a faint line.
pub fn dropdown_icon(ui: &egui::Ui, rect: Rect, visuals: &egui::style::WidgetVisuals, _is_open: bool, above_or_below: egui::AboveOrBelow) {
    let painter = ui.painter();
    let color = visuals.fg_stroke.color;
    let line_x = rect.left() - 2.0;
    painter.line_segment(
        [egui::pos2(line_x, rect.center().y - 7.0), egui::pos2(line_x, rect.center().y + 7.0)],
        egui::Stroke::new(1.0_f32, color.gamma_multiply(0.45)),
    );
    let center = rect.center() + egui::vec2(1.5, 0.0);
    let (half_width, half_height) = (4.0, 2.25);
    let tip = match above_or_below {
        egui::AboveOrBelow::Below => half_height,
        egui::AboveOrBelow::Above => -half_height,
    };
    painter.add(egui::Shape::line(
        vec![center + egui::vec2(-half_width, -tip), center + egui::vec2(0.0, tip), center + egui::vec2(half_width, -tip)],
        egui::Stroke::new(1.6_f32, color),
    ));
}

/// Fraction of a row a dropdown's name may take before the dropdown column stops moving right.
const DROPDOWN_NAME_CAP: f32 = 0.4;

/// [Claude] 1.0.16 (Franz, 2026-12-06): a dropdown sits right after its name, never stranded
/// at the far edge (this replaces the old "dropdown at the right edge" rule). The goal is
/// neat, consistent, symmetrical:
/// 1. every dropdown in a section starts at the same x, one gap after the longest name there
///    (`DROPDOWN_NAME_CAP` of the row at most; a longer name is cut with "…", the full name
///    is in the tooltip), so they form a straight column;
/// 2. it is as wide as its longest choice (min `ROW_BOX_WIDTH`, max the room left), so its
///    list is not panel-wide;
/// 3. only when it would then end within one number box (`ROW_BOX_WIDTH`) of the right edge
///    does it stretch to that edge, lining up with the boxes and sliders; otherwise it keeps
///    its own width.
/// Draws the name, moves to the column, and returns the width for the ComboBox. The column is
/// measured one frame late (the widest name of the previous frame), so the first frame may
/// repaint once.
fn dropdown_beside_name<'a>(ui: &mut egui::Ui, label: &str, help: &str, choices: impl IntoIterator<Item = &'a str>) -> f32 {
    let row = ui.max_rect();
    let font_id = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().text_color();
    let full = ui.fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), font_id.clone(), color).size().x).ceil();
    let name_width = dropdown_name_width(full, row.width());
    let (rect, response) = ui.allocate_exact_size(egui::vec2(name_width, 18.0), egui::Sense::hover());
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font_id, color);
    job.wrap = egui::text::TextWrapping { max_width: name_width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = ui.painter().layout_job(job);
    let top_left = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(top_left, galley, color);
    let cut = full > name_width + 0.5;
    if cut || !help.is_empty() {
        let tip = match (cut, help.is_empty()) {
            (true, true) => label.to_owned(),
            (true, false) => format!("{label}\n{help}"),
            _ => help.to_owned(),
        };
        response.on_hover_text(tip);
    }
    let pad = dropdown_column_pad(ui, row, name_width);
    ui.add_space(pad + 4.0);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let widest = ui.fonts(|fonts| {
        choices
            .into_iter()
            .map(|text| fonts.layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE).size().x)
            .fold(0.0_f32, f32::max)
    });
    let spacing = ui.spacing();
    let chrome = 2.0 * spacing.button_padding.x + spacing.icon_spacing + spacing.icon_width;
    let room = ui.available_size_before_wrap().x;
    let wanted = (widest + chrome).ceil().max(ROW_BOX_WIDTH).min(room).max(DROPDOWN_MIN_WIDTH);
    // Rule 3: stretch to the right edge only when it would end within one number box of it.
    dropdown_stretch_width(wanted, room)
}

/// A name's width: its own, but at most `DROPDOWN_NAME_CAP` of the row.
fn dropdown_name_width(full: f32, row_width: f32) -> f32 {
    full.min(row_width * DROPDOWN_NAME_CAP)
}

/// Rule 3: stretch to the right edge only when the dropdown would end within one number box
/// (`ROW_BOX_WIDTH`, exactly one included) of it; otherwise keep its own width.
fn dropdown_stretch_width(wanted: f32, room: f32) -> f32 {
    if room - wanted <= ROW_BOX_WIDTH {
        room.max(DROPDOWN_MIN_WIDTH)
    } else {
        wanted
    }
}

/// How far right a name's dropdown moves to reach the column set by the widest name (`column`).
fn dropdown_pad_to_column(column: f32, name_width: f32) -> f32 {
    (column.max(name_width) - name_width).max(0.0)
}

/// How far a name's dropdown moves right so every dropdown of its section lines up. Rows with
/// the same left edge and width form one section; the widest name (up to the cap) of the last
/// frame sets the column.
fn dropdown_column_pad(ui: &egui::Ui, row: Rect, name_width: f32) -> f32 {
    let id = egui::Id::new(("salin_dropdown_column", row.left().round() as i32, row.width().round() as i32));
    let frame = ui.ctx().cumulative_pass_nr();
    // (frame, widest so far this frame, widest of the frame before)
    let (seen, building, shown) = ui.ctx().data_mut(|d| d.get_temp::<(u64, f32, f32)>(id)).unwrap_or((frame, 0.0, 0.0));
    let (building, shown) = if seen == frame { (building, shown) } else { (0.0, building) };
    let building = building.max(name_width);
    ui.ctx().data_mut(|d| d.insert_temp(id, (frame, building, shown)));
    if building > shown + 0.5 {
        ui.ctx().request_repaint();
    }
    dropdown_pad_to_column(shown, name_width)
}

/// Label, then a dropdown right after it (see `dropdown_beside_name`). Returns true when the
/// choice changed.
pub fn dropdown_row<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    help: &str,
    value: &mut T,
    choices: &[(T, String)],
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        let width = dropdown_beside_name(ui, label, help, choices.iter().map(|(_, text)| text.as_str()));
        let shown = choices.iter().find(|(choice, _)| choice == value).map(|(_, text)| text.clone()).unwrap_or_default();
        let combo = egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .width(width)
            .truncate()
            .icon(dropdown_icon)
            .show_ui(ui, |ui| {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (choice, text) in choices {
                        if ui.selectable_label(choice == value, text).clicked() && choice != value {
                            *value = choice.clone();
                            changed = true;
                        }
                    }
                });
            });
        // [Claude] 1.0.13 (Franz): the dropdown itself explains itself too.
        if !help.is_empty() {
            combo.response.on_hover_text(help);
        }
    });
    changed
}

/// Label on the left, a colour swatch on the right edge (opens a colour picker).
pub fn color_row(ui: &mut egui::Ui, label: &str, help: &str, rgb: &mut [u8; 3], default_value: [u8; 3]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        row_label(ui, label, help);
        let room = ui.available_size_before_wrap().x;
        let gap = room - ROW_BOX_WIDTH - ROW_GAP - ROW_RESET_WIDTH;
        if gap > 0.0 {
            ui.add_space(gap);
        }
        ui.scope(|ui| {
            ui.spacing_mut().interact_size = egui::vec2(ROW_BOX_WIDTH, 18.0);
            changed |= egui::color_picker::color_edit_button_srgb(ui, rgb).on_hover_text(help).changed();
        });
        if slider_reset_button(ui, *rgb == default_value, "Reset to default colour") {
            *rgb = default_value;
            changed = true;
        }
    });
    changed
}

/// Bakal's section divider.
pub fn section_divider(ui: &mut egui::Ui) {
    ui.add_space(3.0);
    let width = ui.available_size_before_wrap().x.max(1.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 2.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let color = ui.visuals().widgets.noninteractive.fg_stroke.color.gamma_multiply(0.6);
        ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.5_f32, color));
    }
    ui.add_space(3.0);
}

/// Small muted section title.
pub fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).size(11.0).strong().color(crate::theme::muted()));
}

/// [Claude] 1.0.25 (Franz: knowing it copied correctly is a big deal): puts
/// `text` on the clipboard, then reads it back to be sure it is there.
pub fn copy_checked(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    clipboard.set_text(text.to_owned()).map_err(|e| e.to_string())?;
    match clipboard.get_text() {
        Ok(back) if back.replace("\r\n", "\n") == text.replace("\r\n", "\n") => Ok(()),
        Ok(_) => Err("the clipboard holds something else (another program may have changed it)".to_owned()),
        Err(error) => Err(format!("could not read the clipboard back: {error}")),
    }
}

/// The confirmation shown after a copy: "✓ Copied …" or "✗ Not copied: …".
pub fn copy_notice(result: Result<(), String>, done: &str) -> String {
    match result {
        Ok(()) => format!("✓ {done}"),
        Err(error) => format!("✗ Not copied: {error}"),
    }
}

/// Green for "✓ …", red for "✗ …", else muted.
pub fn notice_color(text: &str) -> egui::Color32 {
    if text.starts_with('✓') {
        egui::Color32::from_rgb(120, 200, 130)
    } else if text.starts_with('✗') {
        egui::Color32::from_rgb(238, 120, 110)
    } else {
        crate::theme::muted()
    }
}

/// [Claude] 1.0.25 (Franz): a section title whose explanation is its tooltip
/// (instead of a paragraph under the section).
pub fn section_title_tip(ui: &mut egui::Ui, title: &str, tip: &str) {
    ui.label(egui::RichText::new(title).size(11.0).strong().color(crate::theme::muted())).on_hover_text(tip);
}

/// [Claude] 1.0.25 (Franz): `dropdown_row` with a small button at the right
/// end of the row (e.g. refresh the list). Returns (choice changed, button clicked).
pub fn dropdown_row_button<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    help: &str,
    value: &mut T,
    choices: &[(T, String)],
    button: &str,
    button_help: &str,
) -> (bool, bool) {
    let mut changed = false;
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            clicked = ui.small_button(button).on_hover_text(button_help).clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                changed = dropdown_row(ui, id, label, help, value, choices);
            });
        });
    });
    (changed, clicked)
}

/// [Claude] 1.0.3: a name typed in place (double-click or F2). Some(true):
/// keep it (Enter, or a click somewhere else); Some(false): Esc; None: still
/// typing. Only one name is typed at a time.
pub fn rename_box(ui: &mut egui::Ui, rect: Option<Rect>, text: &mut String) -> Option<bool> {
    let edit = egui::TextEdit::singleline(text).id_salt("salin_rename_box").font(egui::FontId::proportional(12.0)).desired_width(rect.map_or(180.0, |r| r.width()));
    let response = match rect {
        Some(r) => ui.put(r, edit),
        None => ui.add(edit),
    };
    let started = response.id.with("salin_rename_started");
    if ui.ctx().data(|d| d.get_temp::<bool>(started)).is_none() {
        ui.ctx().data_mut(|d| d.insert_temp(started, true));
        response.request_focus();
        return None;
    }
    let done = if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        Some(false)
    } else if response.lost_focus() || !response.has_focus() {
        Some(true)
    } else {
        None
    };
    if done.is_some() {
        ui.ctx().data_mut(|d| d.remove_temp::<bool>(started));
    }
    done
}

/// [Claude] 1.0.3: the gap between columns of sections.
pub const COLUMN_GAP: f32 = 18.0;

/// [Claude] 1.0.3: how many columns of at least `min_width` fit (1 to 4, and
/// never more than there are sections).
pub fn column_count(width: f32, min_width: f32, count: usize) -> usize {
    (((width + COLUMN_GAP) / (min_width + COLUMN_GAP)).floor() as usize).clamp(1, 4).min(count.max(1))
}

/// [Claude] 1.0.3: where each column starts when `heights` (in order) are
/// split into `columns` runs, so the tallest column is as short as it can be.
/// Sections keep their order: down the first column, then the next.
pub fn split_columns(heights: &[f32], columns: usize) -> Vec<usize> {
    let n = heights.len();
    let columns = columns.clamp(1, n.max(1));
    let sum = |a: usize, b: usize| heights[a..b].iter().sum::<f32>();
    // best[k][i]: the tallest column when the first i sections fill k columns.
    let mut best = vec![vec![f32::INFINITY; n + 1]; columns + 1];
    let mut from = vec![vec![0usize; n + 1]; columns + 1];
    best[0][0] = 0.0;
    for k in 1..=columns {
        for i in 1..=n {
            for j in (k - 1)..i {
                let tallest = best[k - 1][j].max(sum(j, i));
                if tallest < best[k][i] {
                    best[k][i] = tallest;
                    from[k][i] = j;
                }
            }
        }
    }
    let mut starts = vec![0; columns];
    let mut i = n;
    for k in (1..=columns).rev() {
        starts[k - 1] = from[k][i];
        i = from[k][i];
    }
    starts
}

/// [Claude] 1.0.3 (Franz: panels must scale like a desktop app, not a phone):
/// lays a page's sections out in as many columns as fit, each at least
/// `min_width` wide; one column in a narrow panel. `section(ui, i)` draws
/// section i. The columns are balanced by the heights drawn last time.
pub fn flow_sections(ui: &mut egui::Ui, id: impl std::hash::Hash, count: usize, min_width: f32, mut section: impl FnMut(&mut egui::Ui, usize)) {
    if count == 0 {
        return;
    }
    let width = ui.available_width();
    let columns = column_count(width, min_width, count);
    if columns == 1 {
        for i in 0..count {
            if i > 0 {
                section_divider(ui);
            }
            section(ui, i);
        }
        return;
    }
    let id = egui::Id::new(("salin_flow_sections", id));
    let heights: Vec<f32> = (0..count).map(|i| ui.ctx().data(|d| d.get_temp::<f32>(id.with(i))).unwrap_or(120.0)).collect();
    let starts = split_columns(&heights, columns);
    let column_width = ((width - COLUMN_GAP * (columns - 1) as f32) / columns as f32).floor();
    let mut measured = heights.clone();
    let height = ui.available_height().max(0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = COLUMN_GAP;
        for c in 0..columns {
            let first = starts[c];
            let end = starts.get(c + 1).copied().unwrap_or(count);
            ui.allocate_ui_with_layout(Vec2::new(column_width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(column_width);
                for i in first..end {
                    if i > first {
                        section_divider(ui);
                    }
                    let top = ui.cursor().top();
                    section(ui, i);
                    measured[i] = ui.cursor().top() - top;
                }
            });
        }
    });
    let mut moved = false;
    for i in 0..count {
        if (measured[i] - heights[i]).abs() > 1.0 {
            moved = true;
            ui.ctx().data_mut(|d| d.insert_temp(id.with(i), measured[i]));
        }
    }
    if moved {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_flow_into_balanced_columns() {
        assert_eq!(column_count(300.0, 300.0, 5), 1);
        assert_eq!(column_count(1000.0, 300.0, 5), 3);
        assert_eq!(column_count(1000.0, 300.0, 2), 2, "never more columns than sections");
        assert_eq!(column_count(5000.0, 300.0, 9), 4);
        assert_eq!(split_columns(&[100.0, 100.0, 100.0, 100.0], 2), vec![0, 2]);
        assert_eq!(split_columns(&[300.0, 50.0, 50.0, 50.0, 50.0], 2), vec![0, 1]);
        assert_eq!(split_columns(&[10.0, 10.0, 200.0], 3), vec![0, 1, 2]);
        assert_eq!(split_columns(&[10.0], 3), vec![0]);
    }

    #[test]
    fn wheel_steps_round_and_clamp() {
        assert_eq!(wheel_step_value(0.5, 1, 0.1, 0.0, 1.0), 0.6);
        assert_eq!(wheel_step_value(0.95, 3, 0.1, 0.0, 1.0), 1.0);
        assert_eq!(wheel_step_value(10.0, -20, 1.0, 0.0, 100.0), 0.0);
    }

    #[test]
    fn dropdown_keeps_its_own_width_when_far_from_the_edge() {
        assert_eq!(dropdown_stretch_width(100.0, 300.0), 100.0);
        // just beyond one number box from the edge
        assert_eq!(dropdown_stretch_width(100.0, 100.0 + ROW_BOX_WIDTH + 0.5), 100.0);
    }

    #[test]
    fn dropdown_stretches_when_within_one_box_of_the_edge() {
        // exactly one box from the edge counts as within
        assert_eq!(dropdown_stretch_width(100.0, 100.0 + ROW_BOX_WIDTH), 100.0 + ROW_BOX_WIDTH);
        assert_eq!(dropdown_stretch_width(150.0, 200.0), 200.0);
        // room narrower than the wanted width (or than the minimum) never goes below the minimum
        assert_eq!(dropdown_stretch_width(120.0, 90.0), 90.0);
        assert_eq!(dropdown_stretch_width(120.0, 20.0), DROPDOWN_MIN_WIDTH);
    }

    #[test]
    fn dropdown_column_pad_lines_shorter_names_up() {
        assert_eq!(dropdown_pad_to_column(80.0, 50.0), 30.0);
        assert_eq!(dropdown_pad_to_column(80.0, 80.0), 0.0);
        // the widest name itself (or a first frame with no column yet) is never pushed left or right
        assert_eq!(dropdown_pad_to_column(40.0, 50.0), 0.0);
        assert_eq!(dropdown_pad_to_column(0.0, 50.0), 0.0);
    }

    #[test]
    fn dropdown_name_is_capped_at_forty_percent_of_the_row() {
        assert_eq!(dropdown_name_width(60.0, 300.0), 60.0);
        assert_eq!(dropdown_name_width(200.0, 300.0), 120.0);
        assert!((dropdown_name_width(500.0, 250.0) - 100.0).abs() < 1e-4);
    }
}
