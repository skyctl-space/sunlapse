//! What the window looked like when it was closed, in a file next to the settings. What is in it is the window's own business; without the
//! file, or with a damaged one, it begins as new.

use anyhow::Result;
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::Mutex;

/// Takes over changes (`null` removes something) and gives everything that is remembered.
pub fn remember(settings: &Path, changes: Option<&Map<String, Value>>) -> Result<Value> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let file = settings.with_file_name("state.json");
    let mut all: Map<String, Value> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let Some(changes) = changes else { return Ok(all.into()) };
    for (k, v) in changes {
        if v.is_null() {
            all.remove(k);
        } else {
            all.insert(k.clone(), v.clone());
        }
    }
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = file.with_extension("part");
    std::fs::write(&part, serde_json::to_vec_pretty(&all)?)?;
    std::fs::rename(part, file)?;
    Ok(all.into())
}
