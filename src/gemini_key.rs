//! [Claude] 1.0.13 (Franz): the Gemini API key, set up from inside Salin.
//!
//! The key the person pastes in the Gemini setup is kept in Windows
//! Credential Manager (a generic credential for this Windows account,
//! protected by Windows), not in settings.json. A `GEMINI_API_KEY`
//! environment variable still works; a saved key is used first. The key is
//! never written to settings, logs or messages.

use std::sync::Mutex;
use std::time::Duration;

/// The name the key has in Windows Credential Manager.
pub const CREDENTIAL_NAME: &str = "Salin/Gemini API key";
/// Where the key is made (Google AI Studio's API key page).
pub const KEY_PAGE: &str = "https://aistudio.google.com/apikey";
/// [Claude] 1.0.15 (Franz): logging in to an existing Google account; Google
/// then goes on to the API key page.
pub const LOGIN_PAGE: &str = "https://accounts.google.com/ServiceLogin?continue=https%3A%2F%2Faistudio.google.com%2Fapikey";
/// Making a new Google account; Google then goes on to the API key page.
pub const ACCOUNT_PAGE: &str = "https://accounts.google.com/signup?continue=https%3A%2F%2Faistudio.google.com%2Fapikey";

/// Where the key in use comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Saved,
    Variable,
    None,
}

/// The saved key, read from Credential Manager once and kept here.
/// None: not read yet.
static SAVED: Mutex<Option<Option<String>>> = Mutex::new(None);
/// A problem reading Credential Manager, shown once by the window.
static LOAD_PROBLEM: Mutex<Option<String>> = Mutex::new(None);

/// The saved key, if there is one.
pub fn saved() -> Option<String> {
    let Ok(mut cache) = SAVED.lock() else { return None };
    if cache.is_none() {
        let loaded = match store::read() {
            Ok(key) => key,
            Err(error) => {
                if let Ok(mut problem) = LOAD_PROBLEM.lock() {
                    *problem = Some(format!("The saved Gemini key could not be read: {error}"));
                }
                None
            }
        };
        *cache = Some(loaded);
    }
    cache.clone().flatten()
}

/// A problem met reading the saved key (taken once).
pub fn take_load_problem() -> Option<String> {
    LOAD_PROBLEM.lock().ok().and_then(|mut p| p.take())
}

/// The key from the environment variable, if set.
pub fn variable() -> Option<String> {
    std::env::var(crate::gemini::KEY_VARIABLE).ok().map(|k| k.trim().to_owned()).filter(|k| !k.is_empty())
}

/// The key Gemini uses: the saved one, else the variable.
pub fn key() -> Option<String> {
    saved().or_else(variable)
}

pub fn source() -> Source {
    if saved().is_some() {
        Source::Saved
    } else if variable().is_some() {
        Source::Variable
    } else {
        Source::None
    }
}

/// Saves the key in Credential Manager (replacing any saved one).
pub fn save(key: &str) -> Result<(), String> {
    store::write(key)?;
    if let Ok(mut cache) = SAVED.lock() {
        *cache = Some(Some(key.to_owned()));
    }
    Ok(())
}

/// Removes the saved key (the variable, if set, is not touched).
pub fn remove() -> Result<(), String> {
    store::delete()?;
    if let Ok(mut cache) = SAVED.lock() {
        *cache = Some(None);
    }
    Ok(())
}

/// What was copied, as a key, or why it cannot be one. [Claude] 1.0.21
/// (Franz): the shape of a key is not checked (Google's keys are "AIza…" and
/// now "AQ.…" with a dot, and will change again); only what can never be a
/// key is turned away: nothing, words with spaces, a web address, or a size
/// no key has. Google's own check, made next, decides if the key works.
pub fn from_clipboard(text: &str) -> Result<String, String> {
    let key = text.trim().trim_matches('"').trim();
    if key.is_empty() {
        return Err("Nothing is copied yet. On Google's page, click the copy button next to your key, then click this box again.".to_owned());
    }
    if key.chars().any(char::is_whitespace) || !(20..=300).contains(&key.len()) || !key.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '/' | ':' | '\\' | '"' | '\'' | '<' | '>')) {
        return Err("What you copied doesn't look like a key. On Google's page, click the copy button next to your key, then click this box again.".to_owned());
    }
    Ok(key.to_owned())
}

/// The key with all but its first four and last four characters hidden.
pub fn masked(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "•".repeat(chars.len());
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}{}{tail}", "•".repeat(12))
}

/// Asks Google whether the key works (lists the models it may use). Ok holds
/// a line for the person; Err says why it did not work. Blocks up to 20 s.
pub fn check(key: &str) -> Result<String, String> {
    // [Claude] 1.0.23: the key is hidden in the console and the log file.
    crate::console::hide_secret(key);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| scrub(format!("Salin could not get ready to contact Google: {e}"), key))?;
    let response = client
        .get("https://generativelanguage.googleapis.com/v1beta/models?pageSize=1")
        .header("x-goog-api-key", key)
        .send()
        .map_err(|e| scrub(format!("Salin couldn't reach Google. Check that this PC is online, then press Try again. ({e})"), key))?;
    let status = response.status().as_u16();
    let body = response.text().unwrap_or_default();
    let message = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.pointer("/error/message").and_then(|m| m.as_str()).map(str::to_owned))
        .unwrap_or_default();
    let message = scrub(message, key);
    match status {
        200 => Ok("The key works.".to_owned()),
        429 => Ok("The key works, but Google says it is over its limit right now. Gemini may refuse to start until the limit resets.".to_owned()),
        400 | 401 | 403 if body.contains("API_KEY_INVALID") || message.to_ascii_lowercase().contains("api key not valid") => {
            Err("Google says this key is not valid. Copy the whole key again from Google AI Studio, then paste it again.".to_owned())
        }
        _ => Err(if message.is_empty() { format!("Google did not accept the key (answer {status}).") } else { format!("Google did not accept the key (answer {status}): {message}") }),
    }
}

/// Removes the key from a message before it is shown anywhere.
fn scrub(message: String, key: &str) -> String {
    if key.is_empty() { message } else { message.replace(key, "***") }
}

#[cfg(windows)]
mod store {
    use super::CREDENTIAL_NAME;
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME, GetLastError};
    use windows_sys::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn read() -> Result<Option<String>, String> {
        let target = wide(CREDENTIAL_NAME);
        let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: target is a NUL-terminated UTF-16 string; on success
        // Windows gives a credential that is freed with CredFree below.
        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            return if code == ERROR_NOT_FOUND { Ok(None) } else { Err(format!("Windows Credential Manager error {code}")) };
        }
        // SAFETY: CredReadW succeeded, so credential points to a valid
        // CREDENTIALW whose blob has CredentialBlobSize bytes.
        let bytes = unsafe {
            let c = &*credential;
            if c.CredentialBlob.is_null() { Vec::new() } else { std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec() }
        };
        unsafe { CredFree(credential as *const std::ffi::c_void) };
        let key = String::from_utf8(bytes).map_err(|_| "the saved key is not readable text".to_owned())?;
        let key = key.trim().to_owned();
        Ok((!key.is_empty()).then_some(key))
    }

    pub fn write(key: &str) -> Result<(), String> {
        let mut target = wide(CREDENTIAL_NAME);
        let mut user = wide("Salin");
        let mut blob = key.as_bytes().to_vec();
        let credential = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            Comment: std::ptr::null_mut(),
            LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: user.as_mut_ptr(),
        };
        // SAFETY: every pointer in credential points into buffers that live
        // until this call returns.
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            let code = unsafe { GetLastError() };
            return Err(format!("Windows Credential Manager could not save the key (error {code})"));
        }
        Ok(())
    }

    pub fn delete() -> Result<(), String> {
        let target = wide(CREDENTIAL_NAME);
        // SAFETY: target is a NUL-terminated UTF-16 string.
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
            let code = unsafe { GetLastError() };
            if code != ERROR_NOT_FOUND {
                return Err(format!("Windows Credential Manager could not remove the key (error {code})"));
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod store {
    pub fn read() -> Result<Option<String>, String> {
        Ok(None)
    }
    pub fn write(_: &str) -> Result<(), String> {
        Err("saving the key needs Windows".to_owned())
    }
    pub fn delete() -> Result<(), String> {
        Ok(())
    }
}

/// Opens a web page in the default browser.
pub fn open_page(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        let file: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: both strings are NUL-terminated UTF-16 and outlive the call.
        let result = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
        if result as isize <= 32 {
            return Err(format!("Windows could not open the browser (error {}). Open {url} yourself.", result as isize));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err(format!("Open {url} in your browser."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_key_is_checked_for_its_shape() {
        let key = "AIzaSyD-abcdefghijklmnopqrstuvwxyz_0123";
        assert_eq!(from_clipboard(&format!("  {key}\r\n")).unwrap(), key);
        assert_eq!(from_clipboard(&format!("\"{key}\"")).unwrap(), key);
        assert!(from_clipboard("").is_err());
        assert!(from_clipboard("   ").is_err());
        assert!(from_clipboard("Create API key").is_err(), "words with spaces are not a key");
        assert!(from_clipboard("short").is_err());
        assert!(from_clipboard("https://aistudio.google.com/apikey").is_err());
    }

    #[test]
    fn a_key_in_the_newer_format_with_a_dot_is_accepted() {
        // Built from pieces so that no whole key-like text sits in the source (GitHub's secret scan flags it).
        let key = format!("{}.{}", "AQ", "a1_-".repeat(12));
        assert_eq!(from_clipboard(&key).unwrap(), key);
        assert_eq!(from_clipboard(&format!(" {key}\r\n")).unwrap(), key);
        assert_eq!(from_clipboard(&format!("\"{key}\"")).unwrap(), key);
        assert!(from_clipboard("AQ.abc def ghijklmnopqrstuvwxyz0123").is_err(), "a space is never in a key");
    }

    #[test]
    fn the_key_is_never_shown_whole() {
        let key = "AIzaSyD-abcdefghijklmnopqrstuvwxyz_0123";
        let shown = masked(key);
        assert!(shown.starts_with("AIza") && shown.ends_with("0123"));
        assert!(!shown.contains("abcdefgh"));
        assert_eq!(masked("abc"), "•••");
        assert_eq!(scrub(format!("bad key {key} here"), key), "bad key *** here");
    }
}
