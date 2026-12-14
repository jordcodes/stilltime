use crate::{
    schedule::{Library, Slot},
    timer::MAX_SECONDS,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufWriter, Read, Write},
    path::PathBuf,
    time::Duration,
};

const MAX_CONFIG_BYTES: u64 = 16 * 1024 * 1024;
const MAX_LIBRARY_SCHEDULES: usize = 500;
const MAX_TEMPLATES: usize = 200;
const MAX_LOG_BYTES: u64 = 128 * 1024;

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
            && self.language.len() <= crate::schedule::MAX_SHORT_TEXT
            && self.warning <= MAX_SECONDS
            && self.colors.iter().all(|c| *c <= 0xffffff)
            && self.slots.iter().all(|s| (1..=7).contains(&s.day))
            && self.library.originals.len() <= MAX_LIBRARY_SCHEDULES
            && self.library.overrides.len() <= MAX_LIBRARY_SCHEDULES
            && self.library.templates.len() <= MAX_TEMPLATES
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
fn sanitize_log(line: &str) -> String {
    line.chars()
        .take(1024)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
impl Store {
    pub fn open(dir: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let guard = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("session.lock"))?;
        guard.try_lock().map_err(std::io::Error::from)?;
        Ok(Self { dir, _guard: guard })
    }
    pub fn log(&self, line: &str) {
        let path = self.dir.join("diagnostics.log");
        if path.metadata().is_ok_and(|m| m.len() > MAX_LOG_BYTES) {
            let rotated = self.dir.join("diagnostics.log.1");
            if fs::rename(&path, &rotated).is_err() {
                let _ = fs::remove_file(&path);
            }
        }
        if let Ok(mut f) = File::options().create(true).append(true).open(path) {
            let _ = writeln!(f, "{} {}", chrono::Local::now(), sanitize_log(line));
        }
    }
    pub fn load(&self) -> std::io::Result<(Config, String)> {
        let path = self.dir.join("stilltime.json");
        let file = match File::open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
            Err(e) => return Err(e),
        };
        let mut data = Vec::new();
        file.take(MAX_CONFIG_BYTES + 1).read_to_end(&mut data)?;
        if data.len() as u64 <= MAX_CONFIG_BYTES
            && let Ok(c) = serde_json::from_slice::<Config>(&data)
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
        {
            let mut writer = BufWriter::new(&mut file);
            serde_json::to_writer_pretty(&mut writer, config)?;
            writer.flush()?;
        }
        file.as_file().sync_all()?;
        let target = self.dir.join("stilltime.json");
        let mut pending = file;
        for attempt in 0..5 {
            match pending.persist(&target) {
                Ok(_) => return Ok(()),
                Err(err)
                    if cfg!(windows)
                        && err.error.kind() == std::io::ErrorKind::PermissionDenied
                        && attempt < 4 =>
                {
                    pending = err.file;
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(err) => return Err(err.error),
            }
        }
        unreachable!()
    }
}
