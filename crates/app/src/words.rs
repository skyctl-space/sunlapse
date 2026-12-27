//! The words of the menu and of the system's dialogs in the language of the window (ADR 0043). They are English here; the window knows the
//! others, and sends them when it opens.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use tauri::{AppHandle, State};

#[derive(Default)]
pub struct Words {
    /// For each English text the one to show.
    own: Mutex<HashMap<String, String>>,
    /// The English texts of the menu, in its order: what is in it now may be in another language.
    #[cfg(target_os = "macos")]
    menu: Mutex<Vec<String>>,
}

impl Words {
    pub fn of(&self, english: &str) -> String {
        self.own.lock().unwrap_or_else(PoisonError::into_inner).get(english).map_or(english, String::as_str).to_string()
    }
}

#[tauri::command(async)]
#[cfg_attr(not(target_os = "macos"), expect(unused_variables))]
pub fn words(app: AppHandle, state: State<Words>, words: HashMap<String, String>) -> Result<(), String> {
    *state.own.lock().unwrap_or_else(PoisonError::into_inner) = words;
    #[cfg(target_os = "macos")]
    if let Some(m) = app.menu() {
        let mut english = state.menu.lock().unwrap_or_else(PoisonError::into_inner);
        let mut at = 0;
        name(m.items().map_err(|e| e.to_string())?, &mut english, &mut at, &state).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Gives the items of a menu, and those of the menus in it, their texts.
#[cfg(target_os = "macos")]
fn name(items: Vec<tauri::menu::MenuItemKind<tauri::Wry>>, english: &mut Vec<String>, at: &mut usize, words: &Words) -> tauri::Result<()> {
    use tauri::menu::MenuItemKind::{MenuItem, Predefined, Submenu};
    for i in items {
        let now = match &i {
            MenuItem(m) => m.text()?,
            Submenu(m) => m.text()?,
            Predefined(m) => m.text()?,
            _ => String::new(),
        };
        if english.len() == *at {
            english.push(now.replace('&', ""));
        }
        let text = words.of(&english[*at]);
        *at += 1;
        match &i {
            // a line between items has no text
            _ if text.is_empty() || text == now => {}
            MenuItem(m) => m.set_text(&text)?,
            Submenu(m) => m.set_text(&text)?,
            Predefined(m) => m.set_text(&text)?,
            _ => {}
        }
        if let Submenu(m) = &i {
            name(m.items()?, english, at, words)?;
        }
    }
    Ok(())
}
