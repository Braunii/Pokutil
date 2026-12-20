//! Local persistence under `~/.local/share/pokutil`.

use crate::model::{Config, Games, Teams};
use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

pub fn root() -> PathBuf {
    directories::ProjectDirs::from("", "", "pokutil")
        .map(|d| d.data_dir().to_path_buf())
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().join(".local/share/pokutil")))
        .unwrap_or_else(|| PathBuf::from(".pokutil"))
}

pub fn data_dir() -> PathBuf {
    root().join("data")
}
pub fn images_dir() -> PathBuf {
    root().join("images")
}
pub fn cache_dir() -> PathBuf {
    root().join("cache")
}
pub fn image_path(name: &str) -> PathBuf {
    images_dir().join(name)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

pub fn load_config() -> Config {
    load_json(&root().join("config.json"))
}
pub fn save_config(c: &Config) -> Result<()> {
    save_json(&root().join("config.json"), c)
}
pub fn load_teams() -> Teams {
    load_json(&data_dir().join("teams.json"))
}
pub fn save_teams(t: &Teams) -> Result<()> {
    save_json(&data_dir().join("teams.json"), t)
}
pub fn load_games() -> Games {
    load_json(&data_dir().join("games.json"))
}
pub fn save_games(g: &Games) -> Result<()> {
    save_json(&data_dir().join("games.json"), g)
}

/// Copies a user-picked image into the images directory and returns its new file name.
pub fn import_image(src: &Path) -> Result<String> {
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| ["png", "jpg", "jpeg", "gif", "webp", "bmp"].contains(&e.as_str()))
        .unwrap_or_else(|| "png".into());
    let name = format!("{}.{}", crate::model::new_id(), ext);
    std::fs::create_dir_all(images_dir())?;
    std::fs::copy(src, image_path(&name))?;
    Ok(name)
}

/// Asks the user for an image file (blocking dialog; run inside a task).
pub async fn pick_image() -> Option<String> {
    let file = rfd::AsyncFileDialog::new()
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "bmp"])
        .pick_file()
        .await?;
    import_image(file.path()).ok()
}

/// Imports an image from the clipboard: either raw image data or a copied image file path.
pub fn import_clipboard() -> Option<String> {
    let mut cb = arboard::Clipboard::new().ok()?;
    if let Ok(img) = cb.get_image() {
        let buf = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())?;
        let name = format!("{}.png", crate::model::new_id());
        std::fs::create_dir_all(images_dir()).ok()?;
        buf.save(image_path(&name)).ok()?;
        return Some(name);
    }
    let text = cb.get_text().ok()?;
    let line = text.lines().next()?.trim().trim_start_matches("file://");
    let path = Path::new(line);
    if path.is_file() {
        return import_image(path).ok();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_roundtrip() {
        let dir = std::env::temp_dir().join(format!("pokutil-test-{}", crate::model::new_id()));
        let path = dir.join("x.json");
        let mut t = Teams::default();
        t.teams.push(crate::model::Team::default());
        save_json(&path, &t).unwrap();
        let back: Teams = load_json(&path);
        assert_eq!(back.teams.len(), 1);
        assert_eq!(back.teams[0].name, "New team");
        std::fs::remove_dir_all(dir).ok();
    }
}
