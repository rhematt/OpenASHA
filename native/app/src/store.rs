// SPDX-License-Identifier: MIT
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub type Res<T> = Result<T, String>;
pub fn valid(key: &str) -> bool {
    key == "default"
        || (key.len() == 8
            && key
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
}
fn plain(path: &Path) -> Res<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_attributes() & 0x400 != 0 => {
            Err("Linked files cannot hold OpenASHA data.".into())
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}
fn folder(path: &Path) -> Res<()> {
    if let Some(p) = path.parent() {
        plain(p)?;
    }
    plain(path)
}
fn text(path: &Path) -> String {
    if plain(path).is_err() || fs::metadata(path).map_or(true, |m| m.len() > 2048) {
        return String::new();
    }
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim_start_matches('\u{feff}')
        .trim()
        .into()
}
pub fn save(path: &Path, data: &[u8]) -> Res<()> {
    let dir = path.parent().ok_or("Missing profile folder")?;
    folder(dir)?;
    plain(path)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    result.and_then(|_| fs::rename(&temp, path)).map_err(|e| {
        let _ = fs::remove_file(&temp);
        e.to_string()
    })
}
#[derive(Clone, Default)]
pub struct Options {
    pub tray: bool,
    pub exit: bool,
    pub wait: bool,
    pub media_only: bool,
    pub pause_phone: bool,
    pub immediate: bool,
    pub auto: String,
}
impl Options {
    pub fn load(root: &Path) -> Self {
        let s = text(&root.join("preferences.ini"));
        let has = |key| s.lines().any(|line| line == key);
        let key = s
            .lines()
            .find_map(|s| s.strip_prefix("connect="))
            .filter(|s| valid(s))
            .unwrap_or("");
        Self {
            tray: has("minimize=tray"),
            exit: has("close=exit"),
            wait: has("wait=yes"),
            media_only: has("phone_audio=players"),
            pause_phone: has("phone_pause=yes"),
            immediate: has("phone_start=immediate"),
            auto: key.into(),
        }
    }
    pub fn save(&self, root: &Path) -> Res<()> {
        save(
            &root.join("preferences.ini"),
            format!(
                "minimize={}\nclose={}\nwait={}\nconnect={}\nphone_audio={}\nphone_pause={}\nphone_start={}\n",
                if self.tray { "tray" } else { "taskview" },
                if self.exit { "exit" } else { "tray" },
                if self.wait { "yes" } else { "no" },
                self.auto,
                if self.media_only { "players" } else { "apps" },
                if self.pause_phone { "yes" } else { "no" },
                if self.immediate { "immediate" } else { "wait" }
            )
            .as_bytes(),
        )
    }
}
#[derive(Clone)]
pub struct Pair {
    pub key: String,
    pub name: String,
    pub complete: bool,
}
pub fn files(root: &Path, key: &str) -> Res<[PathBuf; 3]> {
    if !valid(key) {
        return Err("Invalid pair identifier.".into());
    }
    folder(root)?;
    let paths = if key == "default" {
        ["left-bond.dpapi", "right-bond.dpapi", "default-name.txt"].map(|n| root.join(n))
    } else {
        let dir = root.join("pairs").join(key);
        folder(&dir)?;
        ["left.dpapi", "right.dpapi", "name.txt"].map(|n| dir.join(n))
    };
    for p in &paths {
        plain(p)?
    }
    Ok(paths)
}
pub fn list(root: &Path) -> Res<Vec<Pair>> {
    folder(root)?;
    let dir = root.join("pairs");
    plain(&dir)?;
    let mut keys = vec!["default".to_string()];
    if dir.exists() {
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let key = entry
                .map_err(|e| e.to_string())?
                .file_name()
                .to_string_lossy()
                .to_string();
            if key != "default" && valid(&key) {
                keys.push(key)
            }
        }
    }
    keys.sort();
    let mut result = vec![];
    for key in keys {
        let [left, right, label] = files(root, &key)?;
        if !left.is_file() && !right.is_file() {
            continue;
        }
        let mut name = text(&label);
        if !good_name(&name) {
            name = if key == "default" {
                "My hearing aids".into()
            } else {
                format!("ASHA {}", key.to_uppercase())
            }
        }
        result.push(Pair {
            key,
            name,
            complete: left.is_file() && right.is_file(),
        });
    }
    result.sort_by_key(|p| p.name.to_lowercase());
    Ok(result)
}
pub fn selected(root: &Path, pairs: &[Pair]) -> String {
    let chosen = text(&root.join("selected-set.txt"));
    pairs
        .iter()
        .filter(|p| p.complete)
        .min_by_key(|p| p.key != chosen)
        .map(|p| p.key.clone())
        .unwrap_or_default()
}
fn good_name(s: &str) -> bool {
    !s.trim().is_empty() && s.encode_utf16().count() <= 40 && !s.chars().any(char::is_control)
}
pub fn check_name(pairs: &[Pair], key: &str, name: &str) -> Res<()> {
    if !good_name(name) {
        return Err("Enter a name of up to 40 characters.".into());
    }
    if pairs
        .iter()
        .any(|p| p.key != key && p.name.to_lowercase() == name.to_lowercase())
    {
        return Err("That name is already in use.".into());
    }
    Ok(())
}
pub fn remove(root: &Path, key: &str) -> Res<()> {
    let mut paths = files(root, key)?.to_vec();
    let selected = root.join("selected-set.txt");
    if text(&selected) == key {
        paths.push(selected)
    }
    paths.retain(|p| p.exists());
    let mut handles = Vec::new();
    for p in &paths {
        if !p.is_file()
            || p.metadata()
                .map_err(|e| e.to_string())?
                .permissions()
                .readonly()
        {
            return Err("This set cannot be removed.".into());
        }
        handles.push(
            OpenOptions::new()
                .read(true)
                .share_mode(4)
                .open(p)
                .map_err(|e| e.to_string())?,
        );
    }
    for p in paths {
        fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    Ok(())
}
// Import only encrypted, user-scoped records. Never modify the stable store
// or import its autorun or phone control preferences.
pub fn stable() -> Option<PathBuf> {
    let path =
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs/OpenASHA/build/exclusive");
    if path.is_dir() && folder(&path).is_ok() {
        Some(path)
    } else {
        None
    }
}
pub fn import(root: &Path) -> Res<usize> {
    let src = stable().ok_or("No installed OpenASHA profile was found.")?;
    let mut count = 0;
    for p in list(&src)?.iter().filter(|p| p.complete) {
        let from = files(&src, &p.key)?;
        let to = files(root, &p.key)?;
        if to.iter().any(|p| p.exists()) {
            continue;
        }
        let mut saved = Vec::new();
        for (a, b) in from.iter().zip(to.iter()) {
            if !a.is_file() {
                continue;
            }
            let mut write = || -> Result<(), std::io::Error> {
                if a.metadata()?.len() > 65536 {
                    return Err(std::io::ErrorKind::InvalidData.into());
                }
                fs::create_dir_all(b.parent().unwrap())?;
                let data = fs::read(a)?;
                let mut dest = OpenOptions::new().create_new(true).write(true).open(b)?;
                saved.push(b);
                dest.write_all(&data)?;
                dest.sync_all()
            };
            if let Err(e) = write() {
                for f in saved {
                    let _ = fs::remove_file(f);
                }
                return Err(e.to_string());
            }
        }
        count += 1;
    }
    Ok(count)
}
