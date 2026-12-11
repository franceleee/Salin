//! [Claude] 1.0.22 (Franz): a video or sound file dragged from File Explorer
//! onto the window opens on the Media page, the same as Media > Open….
//! While files are dragged over the window it dims and says what a drop
//! will do; after a drop, the warning line at the top says why nothing was
//! opened, or what was left out. Which file opens is decided in
//! crate::file_drop.

use super::*;
use crate::file_drop::{self, Dropped, Place, Plan};

impl SalinApp {
    /// Where a drop lands now.
    fn drop_place(&self) -> Place {
        if self.model_setup.is_some() {
            Place::Popup("Install the speech model")
        } else if self.gemini_setup.is_some() {
            Place::Popup("Set up Gemini")
        } else if !self.full_app {
            Place::Simple
        } else if self.tab == MainTab::Media {
            Place::Media
        } else {
            Place::OtherPage
        }
    }

    /// Takes the files dropped this frame (call before the page is drawn, so
    /// a switch to Media shows at once). The first time, checks that Windows
    /// can deliver drops to this window at all.
    pub(in crate::app) fn take_dropped_files(&mut self, ctx: &egui::Context) {
        if !self.drop_checked {
            self.drop_checked = true;
            if let Some(why) = file_drop::explorer_drop_problem() {
                self.warning = Some(format!("Dragging files from File Explorer onto Salin can't work: {why} Use Open… on the Media page instead."));
            }
        }
        let (on_disk, without_file) = ctx.input(|i| {
            let on_disk: Vec<PathBuf> = i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect();
            let without = i.raw.dropped_files.len() - on_disk.len();
            (on_disk, without)
        });
        if on_disk.is_empty() && without_file == 0 {
            return;
        }
        let items: Vec<Dropped> = on_disk.into_iter().map(|path| Dropped { is_folder: path.is_dir(), path }).collect();
        match file_drop::plan(&items, without_file, self.drop_place()) {
            Plan::Open { path, show_media, skipped } => {
                if show_media {
                    self.tab = MainTab::Media;
                }
                // The Media page's own line says "Reading the file's sound…",
                // then "Opened <name>" or why it could not be opened.
                self.voice_page.open_path(path);
                if let Some(note) = skipped {
                    self.warning = Some(note);
                }
            }
            Plan::Refuse(why) => self.warning = Some(why),
        }
    }

    /// While files are dragged over the window: the window dims and a box in
    /// the middle says what a drop will do.
    pub(in crate::app) fn drop_hover_overlay(&self, ctx: &egui::Context) {
        let hovered: Vec<Option<PathBuf>> = ctx.input(|i| i.raw.hovered_files.iter().map(|f| f.path.clone()).collect());
        if hovered.is_empty() {
            return;
        }
        let (title, detail) = file_drop::hover_text(self.drop_place(), &hovered);
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("salin_file_drop")));
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(160));
        painter.rect_stroke(screen.shrink(6.0), 0.0, Stroke::new(2.0_f32, theme::accent()));
        let wrap = (screen.width() - 80.0).clamp(200.0, 560.0);
        let title = painter.layout(title, FontId::proportional(20.0), Color32::WHITE, wrap);
        let detail = painter.layout(detail, FontId::proportional(12.0), theme::muted(), wrap);
        let size = Vec2::new(title.size().x.max(detail.size().x), title.size().y + 6.0 + detail.size().y) + Vec2::new(36.0, 28.0);
        let card = egui::Rect::from_center_size(screen.center(), size);
        painter.rect_filled(card, 0.0, theme::panel_fill());
        painter.rect_stroke(card, 0.0, Stroke::new(1.0_f32, theme::accent()));
        let top = card.top() + 14.0;
        painter.galley(egui::pos2(card.center().x - title.size().x / 2.0, top), title.clone(), Color32::WHITE);
        painter.galley(egui::pos2(card.center().x - detail.size().x / 2.0, top + title.size().y + 6.0), detail, theme::muted());
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drop_files(ctx: &egui::Context, app: &mut SalinApp, files: &[&std::path::Path], time: f64) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            time: Some(time),
            dropped_files: files.iter().map(|p| egui::DroppedFile { path: Some(p.to_path_buf()), ..Default::default() }).collect(),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.take_dropped_files(ctx));
    }

    /// A drop on Live switches to Media and starts reading the file, the
    /// same as Open…; a wrong type, Simple mode and a popup only say why.
    #[test]
    fn dropped_files_open_on_media_or_say_why_not() {
        let dir = std::env::temp_dir().join(format!("salin-drop-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        let video = dir.join("clip.mp4");
        std::fs::write(&video, b"not really a video").unwrap();
        let picture = dir.join("photo.jpg");
        std::fs::write(&picture, b"not really a picture").unwrap();
        let mut app = SalinApp::new(dir.clone());
        let ctx = egui::Context::default();

        // Simple mode: nothing opens, the warning says how.
        assert!(!app.full_app);
        drop_files(&ctx, &mut app, &[&video], 0.1);
        assert!(app.warning.as_deref().is_some_and(|w| w.contains("Open the full app")), "{:?}", app.warning);
        assert!(app.voice_page.message.is_none(), "nothing was opened");

        // The full app on Live: Media is shown and the file is being read.
        app.full_app = true;
        app.tab = MainTab::Live;
        app.warning = None;
        drop_files(&ctx, &mut app, &[&picture, &video], 0.2);
        assert_eq!(app.tab, MainTab::Media);
        assert!(app.voice_page.message.as_ref().is_some_and(|(m, _)| m.contains("Reading")), "{:?}", app.voice_page.message);
        assert!(app.warning.as_deref().is_some_and(|w| w.contains("Only clip.mp4")), "{:?}", app.warning);

        // A picture alone: refused, with the types.
        app.warning = None;
        drop_files(&ctx, &mut app, &[&picture], 0.3);
        assert!(app.warning.as_deref().is_some_and(|w| w.contains("photo.jpg") && w.contains(".mp4")), "{:?}", app.warning);

        // A popup open over the window.
        app.gemini_setup = Some(gemini_setup::GeminiSetup::new(true));
        drop_files(&ctx, &mut app, &[&video], 0.4);
        assert!(app.warning.as_deref().is_some_and(|w| w.contains("Set up Gemini")), "{:?}", app.warning);
        app.gemini_setup = None;

        // The hover box draws on every page without panicking.
        for (full, tab) in [(false, MainTab::Live), (true, MainTab::Live), (true, MainTab::Media), (true, MainTab::Guide)] {
            app.full_app = full;
            app.tab = tab;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(760.0, 480.0))),
                hovered_files: vec![egui::HoveredFile::default()],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.drop_hover_overlay(ctx));
        }
        app.voice_page.cleanup();
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
