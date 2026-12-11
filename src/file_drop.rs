//! [Claude] 1.0.22 (Franz): files dragged from File Explorer onto Salin's
//! window. Which dropped file is opened, and what Salin says about the rest,
//! is worked out here without the window, so it can be tested. The app opens
//! the file with the same steps as Media > Open….

use std::path::{Path, PathBuf};

/// The types Open… lists under "Video and audio". A dropped file opens only
/// when it is one of these.
pub const MEDIA_EXTENSIONS: [&str; 17] = ["mp4", "mkv", "webm", "mov", "avi", "m4v", "ts", "flv", "wmv", "mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "wma"];

/// Where the drop landed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// The Media page: the file opens there.
    Media,
    /// Another page of the full app (Live, Guide): Salin shows Media and
    /// opens the file there, because Media is the only page with a player.
    OtherPage,
    /// Simple mode, which has no player.
    Simple,
    /// A popup (its name) is open over the window.
    Popup(&'static str),
}

/// One dropped item that is on disk.
#[derive(Clone, Debug)]
pub struct Dropped {
    pub path: PathBuf,
    pub is_folder: bool,
}

#[derive(Debug, PartialEq)]
pub enum Plan {
    /// Open this file. `show_media`: switch to the Media page first.
    /// `skipped`: a note about the other items that were dropped.
    Open { path: PathBuf, show_media: bool, skipped: Option<String> },
    /// Nothing is opened, for this reason.
    Refuse(String),
}

/// A file Salin can open (by its extension, any case).
pub fn is_media(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| MEDIA_EXTENSIONS.iter().any(|m| m.eq_ignore_ascii_case(e)))
}

/// ".mp4, .mkv, … and .wma", for messages.
pub fn accepted_types() -> String {
    let dotted: Vec<String> = MEDIA_EXTENSIONS.iter().map(|e| format!(".{e}")).collect();
    let (last, rest) = dotted.split_last().expect("the list is not empty");
    format!("{} and {last}", rest.join(", "))
}

fn name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// What to do with a drop: `items` are the dropped things that are on disk,
/// `without_file` how many came with no file (a link or text from a web page).
pub fn plan(items: &[Dropped], without_file: usize, place: Place) -> Plan {
    let total = items.len() + without_file;
    if items.is_empty() {
        return Plan::Refuse("What was dropped is not a file on this PC (for example a link or a picture from a web page), so nothing was opened. Save it as a file first, then drop the file.".to_owned());
    }
    let Some(file) = items.iter().find(|i| !i.is_folder && is_media(&i.path)) else {
        let types = accepted_types();
        return Plan::Refuse(match items {
            [one] if total == 1 && one.is_folder => format!("{} is a folder, so nothing was opened. Salin opens one video or sound file at a time: drop a file from the folder.", name(&one.path)),
            [one] if total == 1 => format!("{} was not opened: Salin opens video and sound files ({types}).", name(&one.path)),
            _ => format!("None of the {total} dropped items was opened: Salin opens video and sound files ({types})."),
        });
    };
    let file_name = name(&file.path);
    match place {
        Place::Popup(popup) => Plan::Refuse(format!("{file_name} was not opened: finish or close {popup} first, then drop the file again.")),
        Place::Simple => Plan::Refuse(format!("{file_name} was not opened: video and sound files open on the Media page of the full app. Press Open the full app (at the bottom of this page), then drop the file again.")),
        Place::Media | Place::OtherPage => Plan::Open {
            path: file.path.clone(),
            show_media: place == Place::OtherPage,
            skipped: (total > 1).then(|| format!("{total} items were dropped. Only {file_name} was opened: Salin opens one file at a time.")),
        },
    }
}

/// The two lines shown while files are dragged over the window. Windows often
/// gives no names until the drop; when it does and none of them can be opened,
/// that is said straight away.
pub fn hover_text(place: Place, hovered: &[Option<PathBuf>]) -> (String, String) {
    let known: Vec<&PathBuf> = hovered.iter().flatten().collect();
    if !known.is_empty() && known.len() == hovered.len() && !known.iter().any(|p| is_media(p)) {
        return ("Salin can't open this".to_owned(), format!("It opens video and sound files: {}.", accepted_types()));
    }
    match place {
        Place::Media => ("Drop a video or sound file to open it".to_owned(), "It opens here, the same as Open….".to_owned()),
        Place::OtherPage => ("Drop a video or sound file to open it".to_owned(), "Salin shows the Media page and opens it there.".to_owned()),
        Place::Simple => ("Video and sound files open in the full app".to_owned(), "Press Open the full app first, then drop the file.".to_owned()),
        Place::Popup(popup) => (format!("Finish or close {popup} first"), "Then drop the file again.".to_owned()),
    }
}

/// [Claude] 1.0.22: Windows sends a drop from File Explorer only to a window
/// whose thread started OLE (the window library does that when the window
/// opens). If something started COM in its multi-thread mode on that thread
/// first, no drop ever arrives and nothing says so. Returns why, or None
/// when drops can arrive. Call it from the window's thread.
#[cfg(windows)]
pub fn explorer_drop_problem() -> Option<String> {
    use windows_sys::Win32::System::Com::{APTTYPE_MTA, CoGetApartmentType};
    let (mut kind, mut qualifier) = (0, 0);
    // SAFETY: both pointers are valid for the call; it only reads this thread's COM state.
    let result = unsafe { CoGetApartmentType(&mut kind, &mut qualifier) };
    if result < 0 {
        Some(format!("Windows did not start drag and drop for this window (COM code {:#010x}).", result as u32))
    } else if kind == APTTYPE_MTA {
        Some("another part of Salin started Windows' multi-thread mode on the window's thread first, which turns drag and drop off.".to_owned())
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn explorer_drop_problem() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> Dropped {
        Dropped { path: PathBuf::from(path), is_folder: false }
    }

    #[test]
    fn media_types_are_found_by_extension_in_any_case() {
        assert!(is_media(Path::new("C:/Videos/show.MP4")));
        assert!(is_media(Path::new("song.flac")));
        assert!(!is_media(Path::new("notes.txt")));
        assert!(!is_media(Path::new("no extension")));
        assert!(!is_media(Path::new("C:/Videos/mp4")), "a name without a dot has no extension");
        assert!(accepted_types().starts_with(".mp4, .mkv"));
        assert!(accepted_types().ends_with(" and .wma"));
    }

    #[test]
    fn one_video_opens_where_it_was_dropped() {
        let plan = plan(&[file("C:/v/a.mkv")], 0, Place::Media);
        assert_eq!(plan, Plan::Open { path: PathBuf::from("C:/v/a.mkv"), show_media: false, skipped: None });
    }

    #[test]
    fn another_page_switches_to_media() {
        match plan(&[file("C:/v/a.mp3")], 0, Place::OtherPage) {
            Plan::Open { show_media, skipped, .. } => {
                assert!(show_media);
                assert_eq!(skipped, None);
            }
            other => panic!("expected Open, got {other:?}"),
        }
    }

    #[test]
    fn several_items_open_the_first_media_file_and_say_so() {
        let items = [file("C:/v/readme.txt"), Dropped { path: PathBuf::from("C:/v/clips.mp4"), is_folder: true }, file("C:/v/b.wav"), file("C:/v/c.mp4")];
        match plan(&items, 1, Place::Media) {
            Plan::Open { path, skipped, .. } => {
                assert_eq!(path, PathBuf::from("C:/v/b.wav"), "the folder named like a video is passed over");
                let note = skipped.expect("a note about the rest");
                assert!(note.contains("5 items") && note.contains("b.wav"), "{note}");
            }
            other => panic!("expected Open, got {other:?}"),
        }
    }

    #[test]
    fn other_types_are_refused_with_the_types_salin_opens() {
        let Plan::Refuse(why) = plan(&[file("C:/p/photo.jpg")], 0, Place::Media) else { panic!("a picture must not open") };
        assert!(why.contains("photo.jpg") && why.contains(".mp4") && why.contains(".wma"), "{why}");
        let Plan::Refuse(why) = plan(&[file("a.txt"), file("b.pdf")], 0, Place::OtherPage) else { panic!() };
        assert!(why.contains("None of the 2"), "{why}");
        let Plan::Refuse(why) = plan(&[Dropped { path: PathBuf::from("C:/Videos"), is_folder: true }], 0, Place::Media) else { panic!() };
        assert!(why.contains("Videos is a folder"), "{why}");
        let Plan::Refuse(why) = plan(&[], 1, Place::Media) else { panic!() };
        assert!(why.contains("not a file on this PC"), "{why}");
    }

    #[test]
    fn simple_mode_and_popups_say_what_to_do_instead() {
        let Plan::Refuse(why) = plan(&[file("C:/v/a.mp4")], 0, Place::Simple) else { panic!("Simple mode has no player") };
        assert!(why.contains("Open the full app"), "{why}");
        let Plan::Refuse(why) = plan(&[file("C:/v/a.mp4")], 0, Place::Popup("Set up Gemini")) else { panic!() };
        assert!(why.contains("Set up Gemini"), "{why}");
        // The wrong type is said first, wherever the drop lands.
        let Plan::Refuse(why) = plan(&[file("a.txt")], 0, Place::Simple) else { panic!() };
        assert!(why.contains(".mp4"), "{why}");
    }

    #[test]
    fn hover_text_follows_the_page_and_known_names() {
        assert_eq!(hover_text(Place::Media, &[None]).0, "Drop a video or sound file to open it");
        assert!(hover_text(Place::OtherPage, &[None]).1.contains("Media page"));
        assert!(hover_text(Place::Simple, &[]).0.contains("full app"));
        assert!(hover_text(Place::Popup("Install model"), &[None]).0.contains("Install model"));
        assert_eq!(hover_text(Place::Media, &[Some(PathBuf::from("a.jpg"))]).0, "Salin can't open this");
        assert_eq!(hover_text(Place::Media, &[Some(PathBuf::from("a.jpg")), Some(PathBuf::from("b.mp4"))]).0, "Drop a video or sound file to open it");
    }
}
