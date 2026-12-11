//! [Claude] 1.0.13 (Franz): Set up Gemini, a popup that walks the person
//! through getting a Gemini key, one step at a time: what Gemini is (a Google
//! account is needed), getting the key from Google AI Studio, pasting it by
//! clicking an empty box, and checking it with Google. The key is then kept
//! in Windows Credential Manager (gemini_key.rs).
//! [Claude] 1.0.15 (Franz): the first step asks whether the person has a
//! Google account: Log in or Create one, and either way Google goes on to the
//! API key page. That step is the one place that says the sound goes to
//! Google, said once and plainly.

use super::simple::popup;
use super::*;
use crate::gemini_key;

const STEPS: [&str; 4] = ["Your Google account", "Get your key", "Paste your key", "Check the key"];

type Checked = Arc<Mutex<Option<Result<String, String>>>>;

pub(in crate::app) struct GeminiSetup {
    pub(in crate::app) step: usize,
    pub(in crate::app) key: String,
    /// A line under the paste box: (text, is a problem).
    note: Option<(String, bool)>,
    checking: Option<Checked>,
    pub(in crate::app) result: Option<Result<String, String>>,
    /// Saving the key failed with this.
    save_problem: Option<String>,
    /// Picking Gemini opened the setup: Done makes Gemini the engine.
    use_after: bool,
}

impl GeminiSetup {
    pub(in crate::app) fn new(use_after: bool) -> Self {
        Self { step: 0, key: String::new(), note: None, checking: None, result: None, save_problem: None, use_after }
    }

    fn start_check(&mut self) {
        let shared: Checked = Arc::new(Mutex::new(None));
        let out = shared.clone();
        let key = self.key.clone();
        self.result = None;
        self.save_problem = None;
        let spawned = thread::Builder::new().name("salin-gemini-key-check".to_owned()).spawn(move || {
            let result = gemini_key::check(&key);
            if let Ok(mut slot) = out.lock() {
                *slot = Some(result);
            }
        });
        match spawned {
            Ok(_) => self.checking = Some(shared),
            Err(error) => self.result = Some(Err(format!("Salin couldn't start the check: {error}"))),
        }
        self.step = 3;
    }

    /// Takes the check's answer when it has come; a working key is saved.
    fn poll_check(&mut self) {
        let Some(shared) = &self.checking else { return };
        let done = shared.lock().ok().and_then(|mut slot| slot.take());
        if let Some(result) = done {
            self.checking = None;
            // [Claude] 1.0.23: the check's answer goes to the console (the key never does).
            match &result {
                Ok(_) => crate::console::info(crate::console::Part::Gemini, "Google accepted the Gemini key"),
                Err(problem) => crate::console::warn(crate::console::Part::Gemini, format!("Set up Gemini: {problem}")),
            }
            if result.is_ok() {
                if let Err(problem) = gemini_key::save(&self.key) {
                    crate::console::error(crate::console::Part::Gemini, format!("The Gemini key could not be saved: {problem}"));
                    self.save_problem = Some(problem);
                }
            }
            self.result = Some(result);
        }
    }
}

enum SetupAction {
    None,
    Close,
    Done,
}

/// A button that opens a web page. Some(result of opening it) when clicked.
fn link_button(ui: &mut egui::Ui, text: &str, url: &str, tip: &str) -> Option<Result<(), String>> {
    let button = egui::Button::new(RichText::new(text.to_owned()).strong().color(Color32::from_rgb(20, 21, 24))).fill(theme::accent()).min_size(Vec2::new(90.0, 26.0));
    if ui.add(button).on_hover_text(format!("{tip}\n{url}")).clicked() {
        return Some(gemini_key::open_page(url));
    }
    None
}

fn step_line(ui: &mut egui::Ui, n: usize, text: &str) {
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(format!("{n}.")).strong().color(theme::accent()));
        ui.add(egui::Label::new(text).wrap());
    });
}

const PROBLEM: Color32 = Color32::from_rgb(238, 164, 156);
const GOOD: Color32 = Color32::from_rgb(145, 190, 150);

impl SalinApp {
    /// Under Engine: where the Gemini key comes from, and the buttons to set
    /// it up, change it or remove it.
    /// [Claude] 1.0.19 (Franz): `manage`: the full app, where a set-up key can
    /// be changed or removed. Once there is a key, Simple mode shows nothing.
    /// [Claude] 1.0.25 (Franz): `manage` is now only Live > App > Audio and
    /// models; under Engine (full app and Simple mode) a set-up key shows nothing.
    pub(in crate::app) fn gemini_key_row(&mut self, ui: &mut egui::Ui, manage: bool) {
        let source = gemini_key::source();
        if !manage && !matches!(source, gemini_key::Source::None) {
            return;
        }
        match source {
            gemini_key::Source::Saved => {
                let shown = gemini_key::saved().map(|k| gemini_key::masked(&k)).unwrap_or_default();
                ui.label(RichText::new(format!("Gemini key: saved on this PC ({shown}).")).size(10.0).color(theme::muted()))
                    .on_hover_text("Kept in Windows Credential Manager for your Windows account. Salin never shows, logs or uploads it except to Google.");
                ui.horizontal(|ui| {
                    if ui.button("Change key…").on_hover_text("Walks you through pasting a new key.").clicked() {
                        self.gemini_setup = Some(gemini_setup::GeminiSetup::new(false));
                    }
                    if ui.button("Remove key").on_hover_text("Deletes the saved key from this PC. Gemini can't run until a key is set up again.").clicked() {
                        match gemini_key::remove() {
                            Ok(()) => self.status = "Gemini key removed from this PC".to_owned(),
                            Err(error) => self.error_about(crate::console::Part::Gemini, format!("The Gemini key was not removed: {error}")),
                        }
                    }
                });
            }
            gemini_key::Source::Variable => {
                ui.label(RichText::new(format!("Gemini key: from the {} variable.", gemini::KEY_VARIABLE)).size(10.0).color(theme::muted()))
                    .on_hover_text("A key saved with Set up Gemini would be used instead of the variable.");
                if ui.button("Change key…").on_hover_text("Saves a key in Salin instead, step by step.").clicked() {
                    self.gemini_setup = Some(gemini_setup::GeminiSetup::new(false));
                }
            }
            gemini_key::Source::None => {
                if ui.button("Set up Gemini…").on_hover_text("Gemini needs a key from Google. This walks you through getting one and pasting it here, step by step.").clicked() {
                    self.gemini_setup = Some(gemini_setup::GeminiSetup::new(true));
                }
            }
        }
    }

    pub(in crate::app) fn gemini_setup_window(&mut self, ctx: &egui::Context) {
        let Some(mut setup) = self.gemini_setup.take() else { return };
        setup.poll_check();
        if setup.checking.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let mut action = SetupAction::None;
        let mut link_problem = None;
        popup(ctx, "salin_gemini_setup", "Set up Gemini", |ui| {
            ui.label(RichText::new(format!("Step {} of {} · {}", setup.step + 1, STEPS.len(), STEPS[setup.step])).size(10.0).color(theme::muted()))
                .on_hover_text("Where you are in the setup.");
            ui.add_space(4.0);
            match setup.step {
                0 => {
                    ui.label(RichText::new("Gemini Live Translate").size(15.0).strong());
                    ui.add_space(4.0);
                    ui.add(egui::Label::new("Gemini is Google's live translation. It is fast on PCs without an NVIDIA graphics card (about a second a line). It runs in Google's cloud, so the sound Salin translates is sent to Google while it runs.").wrap());
                    ui.add_space(4.0);
                    ui.add(egui::Label::new("Gemini needs a free key from Google, made with a Google account.").wrap());
                    ui.add_space(8.0);
                    ui.label(RichText::new("Do you have a Google account?").strong());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if let Some(result) = link_button(ui, "Log in to my Google account", gemini_key::LOGIN_PAGE, "Opens Google's sign-in page in your browser. After you log in, Google takes you to the page where the key is made.") {
                            link_problem = result.err();
                            setup.step = 1;
                        }
                        if let Some(result) = link_button(ui, "Create a Google account", gemini_key::ACCOUNT_PAGE, "Opens Google's free sign-up page in your browser. When the account is made, Google takes you to the page where the key is made.") {
                            link_problem = result.err();
                            setup.step = 1;
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").on_hover_text("Closes the setup. Nothing is changed.").clicked() {
                            action = SetupAction::Close;
                        }
                    });
                }
                1 => {
                    ui.label(RichText::new("Get your key from Google").size(15.0).strong());
                    ui.add_space(4.0);
                    step_line(ui, 1, "In your browser, log in or finish making your account. Google then opens the page where the key is made (Google AI Studio).");
                    step_line(ui, 2, "Click Create API key. If Google asks you to pick a project, the one it suggests is fine.");
                    step_line(ui, 3, "Your key appears. Click the copy button next to it.");
                    step_line(ui, 4, "Come back here and press Next.");
                    ui.add_space(6.0);
                    if let Some(result) = link_button(ui, "Open the key page again", gemini_key::KEY_PAGE, "Opens Google AI Studio's key page in your browser, if the page was closed or didn't open.") {
                        link_problem = result.err();
                    }
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(RichText::new("Google sets the key's limits and any charges; AI Studio shows them. Keep the key private, like a password.").size(10.0).color(theme::muted())).wrap());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Back").on_hover_text("Back to logging in or making a Google account.").clicked() {
                            setup.step = 0;
                        }
                        if ui.button("Next").on_hover_text("Next: paste the key you copied.").clicked() {
                            setup.step = 2;
                        }
                        if ui.button("Cancel").on_hover_text("Closes the setup. Nothing is changed.").clicked() {
                            action = SetupAction::Close;
                        }
                    });
                }
                2 => {
                    ui.label(RichText::new("Paste your key").size(15.0).strong());
                    ui.add_space(4.0);
                    ui.add(egui::Label::new("Click in the empty box below. Salin pastes the key you copied.").wrap());
                    ui.add_space(6.0);
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
                    let hovered = response.hovered();
                    let stroke = Stroke::new(if hovered { 2.0_f32 } else { 1.0_f32 }, if hovered { theme::accent() } else { Color32::from_rgb(90, 96, 108) });
                    ui.painter().rect(rect, 4.0, theme::field_fill(), stroke);
                    let (text, color) = if setup.key.is_empty() {
                        ("Click here to paste your key".to_owned(), theme::muted())
                    } else {
                        (gemini_key::masked(&setup.key), ui.visuals().text_color())
                    };
                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(14.0), color);
                    if hovered {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                    }
                    if response.on_hover_text("Click to paste the key you copied from Google AI Studio.").clicked() {
                        let copied = arboard::Clipboard::new().and_then(|mut c| c.get_text());
                        setup.note = Some(match copied {
                            Ok(text) => match gemini_key::from_clipboard(&text) {
                                Ok(key) => {
                                    setup.key = key;
                                    ("Key pasted. Press Check the key.".to_owned(), false)
                                }
                                Err(problem) => (problem, true),
                            },
                            Err(arboard::Error::ContentNotAvailable) => (gemini_key::from_clipboard("").unwrap_err(), true),
                            Err(error) => (format!("Salin couldn't read what you copied: {error}. Copy the key again, then click the box again."), true),
                        });
                    }
                    if let Some((text, problem)) = &setup.note {
                        ui.add(egui::Label::new(RichText::new(text).size(11.0).color(if *problem { PROBLEM } else { theme::muted() })).wrap());
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Back").on_hover_text("Back to how to get the key.").clicked() {
                            setup.step = 1;
                        }
                        if !setup.key.is_empty() && ui.button("Clear").on_hover_text("Empties the box.").clicked() {
                            setup.key.clear();
                            setup.note = None;
                        }
                        let check = egui::Button::new(RichText::new("Check the key").strong().color(Color32::from_rgb(20, 21, 24))).fill(theme::accent()).min_size(Vec2::new(90.0, 26.0));
                        if ui.add_enabled(!setup.key.is_empty(), check).on_hover_text("Asks Google whether the key works, then saves it on this PC.").on_disabled_hover_text("Paste your key first: click the box above.").clicked() {
                            setup.start_check();
                        }
                        if ui.button("Cancel").on_hover_text("Closes the setup. Nothing is saved.").clicked() {
                            action = SetupAction::Close;
                        }
                    });
                }
                _ => {
                    ui.label(RichText::new("Check the key").size(15.0).strong());
                    ui.add_space(4.0);
                    match &setup.result {
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Asking Google whether the key works…");
                            })
                            .response
                            .on_hover_text("This takes a few seconds.");
                        }
                        Some(Ok(message)) => {
                            ui.add(egui::Label::new(RichText::new(format!("✔ {message}")).strong().color(GOOD)).wrap());
                            match &setup.save_problem {
                                None => {
                                    ui.add(egui::Label::new("The key is saved on this PC, for your Windows account only (Windows Credential Manager). Salin uses Gemini from the next Start.").wrap());
                                }
                                Some(problem) => {
                                    ui.add(egui::Label::new(RichText::new(format!("But the key could not be saved: {problem}. Salin can use it until you close Salin.")).color(PROBLEM)).wrap());
                                }
                            }
                            ui.add_space(8.0);
                            if ui.button("Done").on_hover_text(if setup.use_after { "Closes the setup and picks Gemini as the engine." } else { "Closes the setup." }).clicked() {
                                action = SetupAction::Done;
                            }
                        }
                        Some(Err(problem)) => {
                            ui.add(egui::Label::new(RichText::new(problem).color(PROBLEM)).wrap());
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if ui.button("Back").on_hover_text("Back to the paste box, to paste the key again.").clicked() {
                                    setup.step = 2;
                                    setup.result = None;
                                }
                                if ui.button("Try again").on_hover_text("Asks Google again with the same key.").clicked() {
                                    setup.start_check();
                                }
                                if ui.button("Cancel").on_hover_text("Closes the setup. Nothing is saved.").clicked() {
                                    action = SetupAction::Close;
                                }
                            });
                        }
                    }
                }
            }
        });
        if let Some(problem) = link_problem {
            self.warning = Some(problem);
        }
        match action {
            SetupAction::None => self.gemini_setup = Some(setup),
            SetupAction::Close => {}
            SetupAction::Done => {
                if setup.save_problem.is_some() {
                    // Not saved: keep it for this session through the variable Gemini reads.
                    // SAFETY: set_var is called on the window's thread while no
                    // other thread reads the environment for the key.
                    unsafe { std::env::set_var(gemini::KEY_VARIABLE, &setup.key) };
                }
                if setup.use_after && !self.running && !self.starting {
                    self.engine = EngineChoice::Gemini;
                }
                self.status = "Gemini is set up".to_owned();
            }
        }
    }
}
