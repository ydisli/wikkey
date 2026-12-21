//! Profiles and preferences on disk. Everything lives in one folder as plain JSON:
//! `profiles/<name>.json` and `state.json`. Nothing is kept anywhere else.

use std::path::{Path, PathBuf};
use wikkey_core::json::Value;
use wikkey_core::Profile;

pub struct Entry {
    pub profile: Profile,
    /// File name without the extension, as last written.
    file: String,
    saved: Option<Profile>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Prefs {
    pub sidebar: bool,
    pub inspector: bool,
    pub bottom: bool,
    pub view: usize,
    pub paused: bool,
    pub onscreen: bool,
    pub active: String,
    /// The keycap set the keyboards are drawn in, by its short name. Empty or unknown
    /// means the default set.
    pub caps: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { sidebar: true, inspector: true, bottom: false, view: 0, paused: false, onscreen: false, active: String::new(), caps: String::new() }
    }
}

pub struct Store {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub prefs: Prefs,
    saved_prefs: Prefs,
    /// False when nothing may be written (pictures for checking the interface).
    pub writable: bool,
    /// True when no profile was on disk yet.
    #[allow(dead_code)]
    pub first_run: bool,
}

/// Where Wikkey keeps its files: `WIKKEY_HOME` if set, else the system's place for app data.
pub fn default_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("WIKKEY_HOME") {
        return PathBuf::from(dir);
    }
    if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join("Library/Application Support/Wikkey")
    } else if let Some(appdata) = std::env::var_os("APPDATA") {
        PathBuf::from(appdata).join("Wikkey")
    } else {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join(".config/wikkey")
    }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "profile".to_string()
    } else {
        out.chars().take(60).collect()
    }
}

impl Store {
    pub fn open(dir: &Path, writable: bool) -> Store {
        let mut entries = Vec::new();
        if let Ok(list) = std::fs::read_dir(dir.join("profiles")) {
            let mut files: Vec<PathBuf> = list.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
            files.sort();
            for path in files {
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                // A file that does not parse is left alone on disk and simply not listed.
                if let Ok(profile) = Profile::parse(&text) {
                    let file = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    entries.push(Entry { saved: Some(profile.clone()), profile, file });
                }
            }
        }
        let mut prefs = Prefs::default();
        if let Ok(text) = std::fs::read_to_string(dir.join("state.json")) {
            if let Ok(v) = Value::parse(&text) {
                let flag = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
                prefs.sidebar = flag("sidebar", true);
                prefs.inspector = flag("inspector", true);
                prefs.bottom = flag("bottom", false);
                prefs.paused = flag("paused", false);
                prefs.onscreen = flag("onscreen", false);
                prefs.view = v.get("view").and_then(Value::as_u32).unwrap_or(0).min(4) as usize;
                prefs.active = v.get("active").and_then(Value::as_str).unwrap_or("").to_string();
                prefs.caps = v.get("keycaps").and_then(Value::as_str).unwrap_or("").to_string();
            }
        }
        let first_run = entries.is_empty();
        let mut store = Store { dir: dir.to_path_buf(), entries, saved_prefs: prefs.clone(), prefs, writable, first_run };
        if store.entries.is_empty() {
            let mut p = Profile::new("My keyboard");
            p.description = "An empty profile. Every key does what it always did until you change it.".into();
            store.add(p);
        }
        store
    }

    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.profile.name.clone()).collect()
    }

    /// The profile in use, by the name remembered in the preferences.
    pub fn active_index(&self) -> usize {
        self.entries.iter().position(|e| e.profile.name == self.prefs.active).unwrap_or(0)
    }

    pub fn unique_name(&self, wanted: &str, except: Option<usize>) -> String {
        let taken = |n: &str| self.entries.iter().enumerate().any(|(i, e)| Some(i) != except && e.profile.name.eq_ignore_ascii_case(n));
        if !taken(wanted) {
            return wanted.to_string();
        }
        (2..).map(|i| format!("{wanted} {i}")).find(|n| !taken(n)).unwrap_or_else(|| wanted.to_string())
    }

    /// Adds a profile under a name no other profile has and returns its index.
    pub fn add(&mut self, mut profile: Profile) -> usize {
        profile.name = self.unique_name(profile.name.trim(), None);
        self.entries.push(Entry { profile, file: String::new(), saved: None });
        self.entries.len() - 1
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.entries.len() {
            return;
        }
        let e = self.entries.remove(index);
        if self.writable && !e.file.is_empty() {
            let _ = std::fs::remove_file(self.dir.join("profiles").join(format!("{}.json", e.file)));
        }
        if self.entries.is_empty() {
            self.add(Profile::new("My keyboard"));
        }
    }

    /// Writes whatever changed since the last call. Returns an error text if a file could
    /// not be written.
    pub fn save(&mut self) -> Result<(), String> {
        if !self.writable {
            return Ok(());
        }
        let folder = self.dir.join("profiles");
        let mut used: Vec<String> = self.entries.iter().filter(|e| e.saved.is_some()).map(|e| e.file.clone()).collect();
        for e in &mut self.entries {
            if e.saved.as_ref() == Some(&e.profile) {
                continue;
            }
            std::fs::create_dir_all(&folder).map_err(|err| format!("Could not create the profiles folder: {err}"))?;
            let base = slug(&e.profile.name);
            let mut file = base.clone();
            let mut n = 2;
            while used.iter().any(|u| *u == file) && file != e.file {
                file = format!("{base}-{n}");
                n += 1;
            }
            let path = folder.join(format!("{file}.json"));
            let temp = folder.join(format!(".{file}.json.part"));
            std::fs::write(&temp, e.profile.to_text()).and_then(|_| std::fs::rename(&temp, &path)).map_err(|err| format!("Could not save \u{201C}{}\u{201D}: {err}", e.profile.name))?;
            if !e.file.is_empty() && e.file != file {
                let _ = std::fs::remove_file(folder.join(format!("{}.json", e.file)));
                used.retain(|u| *u != e.file);
            }
            used.push(file.clone());
            e.file = file;
            e.saved = Some(e.profile.clone());
        }
        if self.prefs != self.saved_prefs {
            let p = &self.prefs;
            let v = Value::Obj(vec![
                ("active".into(), Value::str(p.active.clone())),
                ("view".into(), Value::num(p.view as u32)),
                ("sidebar".into(), Value::Bool(p.sidebar)),
                ("inspector".into(), Value::Bool(p.inspector)),
                ("bottom".into(), Value::Bool(p.bottom)),
                ("paused".into(), Value::Bool(p.paused)),
                ("onscreen".into(), Value::Bool(p.onscreen)),
                ("keycaps".into(), Value::str(p.caps.clone())),
            ]);
            std::fs::create_dir_all(&self.dir).map_err(|err| format!("Could not create the settings folder: {err}"))?;
            std::fs::write(self.dir.join("state.json"), v.pretty()).map_err(|err| format!("Could not save the settings: {err}"))?;
            self.saved_prefs = self.prefs.clone();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_survive_a_round_trip_and_a_rename() {
        let dir = std::env::temp_dir().join(format!("wikkey-store-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Store::open(&dir, true);
        assert!(s.first_run);
        assert_eq!(s.names(), vec!["My keyboard"]);
        let i = s.add(Profile::new("My keyboard"));
        assert_eq!(s.entries[i].profile.name, "My keyboard 2");
        s.prefs.active = "My keyboard 2".into();
        s.prefs.bottom = true;
        s.prefs.caps = "graphite".into();
        s.save().unwrap();
        s.entries[i].profile.name = "Çalışma / Work".into();
        s.save().unwrap();
        let s2 = Store::open(&dir, true);
        assert!(!s2.first_run);
        let mut names = s2.names();
        names.sort();
        assert_eq!(names, vec!["My keyboard", "Çalışma / Work"]);
        assert!(s2.prefs.bottom);
        assert_eq!(s2.prefs.caps, "graphite");
        assert!(dir.join("profiles/çalışma-work.json").exists());
        assert!(!dir.join("profiles/my-keyboard-2.json").exists());
        let mut s3 = s2;
        s3.remove(0);
        s3.remove(0);
        assert_eq!(s3.names(), vec!["My keyboard"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
