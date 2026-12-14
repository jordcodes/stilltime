use crate::schedule::{Library, Slot};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Write,
    path::PathBuf,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub dark: bool,
    pub language: String,
    pub slots: [Slot; 2],
    pub operator_monitor: Option<String>,
    pub display: Option<String>,
    pub visible: bool,
    pub bounds: Option<[i32; 4]>,
    pub colors: [u32; 4],
    pub warning: u32,
    pub bell: bool,
    pub library: Library,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            dark: false,
            language: "en".into(),
            slots: [
                Slot {
                    day: 3,
                    time: chrono::NaiveTime::from_hms_opt(19, 0, 0).unwrap(),
                },
                Slot {
                    day: 7,
                    time: chrono::NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
                },
            ],
            operator_monitor: None,
            display: None,
            visible: false,
            bounds: None,
            colors: [0xffffff, 0, 0xffbc44, 0xff4444],
            warning: 60,
            bell: false,
            library: Library::default(),
        }
    }
}
impl Config {
    pub fn valid(&self) -> bool {
        self.version == 1
            && !self.language.trim().is_empty()
            && self.warning <= 86400
            && self.colors.iter().all(|c| *c <= 0xffffff)
            && self.slots.iter().all(|s| (1..=7).contains(&s.day))
            && self
                .library
                .originals
                .values()
                .chain(self.library.overrides.values())
                .chain(&self.library.templates)
                .all(|s| s.validate().is_ok())
    }
}
pub struct Store {
    pub dir: PathBuf,
    _guard: File,
}
impl Store {
    pub fn open(dir: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let guard = File::create(dir.join("session.lock"))?;
        guard.try_lock().map_err(std::io::Error::from)?;
        Ok(Self { dir, _guard: guard })
    }
    pub fn log(&self, line: &str) {
        let path = self.dir.join("diagnostics.log");
        if path.metadata().is_ok_and(|m| m.len() > 128 * 1024) {
            let _ = fs::remove_file(&path);
        }
        if let Ok(mut f) = File::options().create(true).append(true).open(path) {
            let _ = writeln!(f, "{} {line}", chrono::Local::now());
        }
    }
    pub fn load(&self) -> std::io::Result<(Config, String)> {
        let path = self.dir.join("stilltime.json");
        let data = match fs::read(&path) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
            Err(e) => return Err(e),
        };
        if let Ok(c) = serde_json::from_slice::<Config>(&data)
            && c.valid()
        {
            return Ok((c, String::new()));
        }
        let backup = format!("recovered-{}.json", crate::schedule::id());
        fs::rename(path, self.dir.join(&backup))?;
        let msg = format!("Invalid settings saved as {backup}. Using defaults.");
        self.log(&msg);
        Ok((Config::default(), msg))
    }
    pub fn save(&self, config: &Config) -> std::io::Result<()> {
        if !config.valid() {
            return Err(std::io::Error::other("Invalid meeting or settings"));
        }
        let mut file = tempfile::NamedTempFile::new_in(&self.dir)?;
        file.write_all(&serde_json::to_vec_pretty(config)?)?;
        file.as_file().sync_all()?;
        file.persist(self.dir.join("stilltime.json"))?;
        Ok(())
    }
}
