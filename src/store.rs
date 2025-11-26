use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use dirs::home_dir;
use serde_json;

use crate::crypto::{decrypt_bytes, encrypt_bytes};
use crate::model::Vault;

fn vaults_dir() -> Result<PathBuf> {
    let home = home_dir().context("Could not find home directory")?;
    let dir = home.join(".pass-vault");

    if !dir.exists() {
        std::fs::create_dir_all(&dir).context("Failed to create vault directory")?;
    }

    Ok(dir)
}

pub(crate) fn vault_path(name: &str) -> Result<PathBuf> {
    let dir = vaults_dir()?;
    let filename = format!("{name}.dat");
    Ok(dir.join(filename))
}

pub(crate) fn list_vaults() -> Result<Vec<String>> {
    let dir = vaults_dir()?;
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&dir).context("Failed to read vault directory")? {
        let entry = entry.context("Failed to read vault directory entry")?;
        let path = entry.path();
        if path.is_file() {
            if let (Some(ext), Some(stem)) = (path.extension(), path.file_stem()) {
                if ext == "dat" {
                    if let Some(name) = stem.to_str() {
                        names.push(name.to_string());
                    }
                }
            }
        }
    }
    names.sort();
    Ok(names)
}

pub(crate) fn delete_vault(name: &str) -> Result<bool> {
    let path = vault_path(name)?;
    if path.exists() {
        std::fs::remove_file(&path).context("Failed to delete vault file")?;
        Ok(true)
    } else {
        Ok(false)
    }
}

fn hint_path(name: &str) -> Result<PathBuf> {
    let dir = vaults_dir()?;
    Ok(dir.join(format!("{name}.hint")))
}

pub(crate) fn read_hint(name: &str) -> Result<Option<String>> {
    let path = hint_path(name)?;
    if !path.exists() {
        return Ok(None);
    }
    let hint = std::fs::read_to_string(&path).context("Failed to read hint file")?;
    Ok(Some(hint.trim().to_string()))
}

pub(crate) fn write_hint(name: &str, value: &str) -> Result<()> {
    let path = hint_path(name)?;
    std::fs::write(&path, value).context("Failed to write hint file")?;
    Ok(())
}

pub(crate) fn clear_hint(name: &str) -> Result<()> {
    let path = hint_path(name)?;
    if path.exists() {
        std::fs::remove_file(&path).context("Failed to remove hint file")?;
    }
    Ok(())
}

pub(crate) fn load_vault(path: &Path, password: &str) -> Result<Vault> {
    if !path.exists() {
        return Ok(Vault::default());
    }

    let mut file = File::open(path).context("Failed to open vault file")?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)
        .context("Failed to read vault file")?;

    if buf.is_empty() {
        return Ok(Vault::default());
    }

    let json_bytes = decrypt_bytes(password, &buf)?;
    let vault: Vault = serde_json::from_slice(&json_bytes).context("Failed to parse vault JSON")?;
    Ok(vault)
}

pub(crate) fn save_vault(path: &Path, vault: &Vault, password: &str) -> Result<()> {
    let json = serde_json::to_vec_pretty(vault).context("Failed to serialize vault to JSON")?;
    let data = encrypt_bytes(password, &json)?;

    let file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .create(true)
        .open(path)
        .context("Failed to open vault file for writing")?;

    let mut writer = BufWriter::new(file);
    writer
        .write_all(&data)
        .context("Failed to write encrypted vault")?;
    writer.flush().ok();

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, OnceLock};

    static TEST_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_MUTEX.get_or_init(|| Mutex::new(())).lock().unwrap()
    }

    fn temp_home() -> PathBuf {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pass_vault_test_{now}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    unsafe fn set_home(dir: &Path) {
        unsafe {
            std::env::set_var("HOME", dir);
        }
    }

    #[test]
    fn save_and_load_round_trip() {
        let _guard = lock();
        let home = temp_home();
        unsafe { set_home(&home) };

        let path = vault_path("demo").expect("path");
        let mut vault = Vault::default();
        vault.entries.push(crate::model::Entry {
            id: 1,
            site: "site".into(),
            username: "user".into(),
            password: "pwd".into(),
            tags: vec!["tag1".into(), "tag2".into()],
        });
        vault.next_id = 2;

        save_vault(&path, &vault, "master").expect("save");
        let loaded = load_vault(&path, "master").expect("load");

        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(loaded.entries[0].site, "site");
        assert_eq!(loaded.entries[0].tags, vec!["tag1", "tag2"]);
        assert_eq!(loaded.next_id, 2);

        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn hints_and_delete_work() {
        let _guard = lock();
        let home = temp_home();
        unsafe { set_home(&home) };

        let hint_value = "remember the thing";
        write_hint("demo", hint_value).expect("write hint");
        let read_back = read_hint("demo").expect("read hint");
        assert_eq!(read_back, Some(hint_value.to_string()));

        clear_hint("demo").expect("clear hint");
        let cleared = read_hint("demo").expect("read after clear");
        assert!(cleared.is_none());

        let path = vault_path("demo").expect("path");
        // create vault file to delete
        save_vault(&path, &Vault::default(), "pw").expect("save");
        assert!(delete_vault("demo").expect("delete existing"));
        assert!(!delete_vault("demo").expect("delete again"));

        let _ = std::fs::remove_dir_all(home);
    }
}
