//! Cloudflare R2 synchronisation (S3-compatible API).
//! Uploads happen automatically after saves; downloads are triggered manually.

use crate::model::R2Config;
use crate::storage;
use anyhow::{anyhow, Result};
use s3::creds::Credentials;
use s3::{Bucket, Region};
use std::collections::HashSet;

fn bucket(cfg: &R2Config) -> Result<Box<Bucket>> {
    let region = Region::Custom {
        region: "auto".into(),
        endpoint: format!("https://{}.r2.cloudflarestorage.com", cfg.account_id.trim()),
    };
    let creds = Credentials::new(Some(cfg.access_key.trim()), Some(cfg.secret_key.trim()), None, None, None)?;
    Ok(Bucket::new(cfg.bucket.trim(), region, creds)?.with_path_style())
}

fn state_path() -> std::path::PathBuf {
    storage::root().join("sync_state.json")
}

fn load_uploaded() -> HashSet<String> {
    std::fs::read(state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_uploaded(s: &HashSet<String>) {
    if let Ok(b) = serde_json::to_vec(s) {
        let _ = storage::write_atomic(&state_path(), &b);
    }
}

async fn put(b: &Bucket, key: &str, bytes: &[u8]) -> Result<()> {
    let r = b.put_object(key, bytes).await?;
    if r.status_code() / 100 != 2 {
        return Err(anyhow!("upload of {key} failed: HTTP {}", r.status_code()));
    }
    Ok(())
}

pub async fn test_connection(cfg: R2Config) -> Result<(), String> {
    async fn inner(cfg: R2Config) -> Result<()> {
        let b = bucket(&cfg)?;
        let r = b.list(String::new(), None).await?;
        let _ = r;
        Ok(())
    }
    inner(cfg).await.map_err(|e| e.to_string())
}

/// Uploads the data files and any images that were not uploaded yet.
pub async fn upload_all(cfg: R2Config) -> Result<String, String> {
    async fn inner(cfg: R2Config) -> Result<String> {
        let b = bucket(&cfg)?;
        for name in ["teams.json", "games.json"] {
            if let Ok(bytes) = std::fs::read(storage::data_dir().join(name)) {
                put(&b, &format!("data/{name}"), &bytes).await?;
            }
        }
        let mut uploaded = load_uploaded();
        if let Ok(rd) = std::fs::read_dir(storage::images_dir()) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if uploaded.contains(&name) {
                    continue;
                }
                if let Ok(bytes) = std::fs::read(e.path()) {
                    put(&b, &format!("images/{name}"), &bytes).await?;
                    uploaded.insert(name);
                    save_uploaded(&uploaded);
                }
            }
        }
        Ok(chrono::Local::now().format("%H:%M:%S").to_string())
    }
    inner(cfg).await.map_err(|e| e.to_string())
}

/// Downloads everything from the bucket, replacing local data.
pub async fn download_all(cfg: R2Config) -> Result<usize, String> {
    async fn inner(cfg: R2Config) -> Result<usize> {
        let b = bucket(&cfg)?;
        let pages = b.list(String::new(), None).await?;
        let mut keys: Vec<String> = pages.into_iter().flat_map(|p| p.contents).map(|o| o.key).collect();
        keys.retain(|k| k.starts_with("data/") || k.starts_with("images/"));
        let mut count = 0;
        let mut uploaded = load_uploaded();
        for key in keys {
            if key.contains("..") || key.ends_with('/') {
                continue;
            }
            let r = b.get_object(&key).await?;
            if r.status_code() / 100 != 2 {
                return Err(anyhow!("download of {key} failed: HTTP {}", r.status_code()));
            }
            storage::write_atomic(&storage::root().join(&key), r.bytes())?;
            if let Some(img) = key.strip_prefix("images/") {
                uploaded.insert(img.to_string());
            }
            count += 1;
        }
        save_uploaded(&uploaded);
        Ok(count)
    }
    inner(cfg).await.map_err(|e| e.to_string())
}
