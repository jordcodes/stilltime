use crate::timer::MAX_SECONDS;
use jiff::{
    ToSpan,
    civil::{Date, DateTime, Time},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const MAX_PARTS: usize = 200;
pub const MAX_SHORT_TEXT: usize = 256;
pub const MAX_NOTES_TEXT: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Midweek,
    Weekend,
    Custom,
}
impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Midweek => "Midweek",
            Self::Weekend => "Weekend",
            Self::Custom => "Custom",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Part {
    pub id: String,
    pub title: String,
    pub seconds: u32,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub notes: String,
    pub warning: Option<u32>,
    pub bell: Option<bool>,
}
pub fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
impl Part {
    pub fn new(title: &str, seconds: u32) -> Self {
        Self {
            id: id(),
            title: title.into(),
            seconds,
            section: String::new(),
            notes: String::new(),
            warning: None,
            bell: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Schedule {
    pub id: String,
    pub kind: Kind,
    pub date: Option<Date>,
    pub language: String,
    pub source: String,
    pub parts: Vec<Part>,
}
impl Schedule {
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        if self.id.trim().is_empty()
            || self.id.len() > MAX_SHORT_TEXT
            || self.source.trim().is_empty()
            || self.source.len() > MAX_SHORT_TEXT
            || self.language.trim().is_empty()
            || self.language.len() > MAX_SHORT_TEXT
            || self.parts.is_empty()
            || self.parts.len() > MAX_PARTS
        {
            return Err("Provide an ID, source, language and 1–200 assignments.".into());
        }
        for p in &self.parts {
            if p.id.trim().is_empty()
                || p.id.len() > MAX_SHORT_TEXT
                || !ids.insert(&p.id)
                || p.title.trim().is_empty()
                || p.title.len() > MAX_SHORT_TEXT
                || p.section.len() > MAX_SHORT_TEXT
                || p.notes.len() > MAX_NOTES_TEXT
                || p.seconds > MAX_SECONDS
                || p.warning.is_some_and(|n| n > MAX_SECONDS)
            {
                return Err(
                    "Each assignment needs a unique ID, a title and times up to 24 hours.".into(),
                );
            }
        }
        Ok(())
    }
    pub fn total_seconds(&self) -> u32 {
        self.parts.iter().map(|p| p.seconds).sum()
    }
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from < self.parts.len() && to < self.parts.len() {
            let part = self.parts.remove(from);
            self.parts.insert(to, part)
        }
    }
    pub fn duplicate(&self) -> Self {
        self.duplicate_with_source("Local copy".into())
    }
    pub fn duplicate_with_source(&self, source: String) -> Self {
        Self {
            id: id(),
            kind: Kind::Custom,
            source,
            ..self.clone()
        }
    }
    pub fn key(&self) -> String {
        key(self.kind, self.date)
    }
}
fn key(kind: Kind, date: Option<Date>) -> String {
    format!(
        "{kind:?}/{}",
        date.map(|d| d.to_string()).unwrap_or_default()
    )
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Slot {
    pub day: u32,
    pub time: Time,
}
pub fn select(now: DateTime, slots: &[Slot; 2]) -> (Kind, Date) {
    let candidate = |slot: &Slot| {
        let day = slot.day.clamp(1, 7) as i32;
        let today = i32::from(now.weekday().to_monday_one_offset());
        let days = (7 + day - today) % 7;
        let date = now.date().checked_add(days.days()).unwrap_or(now.date());
        let start = date.to_datetime(slot.time);
        if start.checked_add(3.hours()).is_ok_and(|end| end < now) {
            start.checked_add(7.days()).unwrap_or(start)
        } else {
            start
        }
    };
    let a = candidate(&slots[0]);
    let b = candidate(&slots[1]);
    if a <= b {
        (Kind::Midweek, a.date())
    } else {
        (Kind::Weekend, b.date())
    }
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Library {
    pub originals: BTreeMap<String, Schedule>,
    pub overrides: BTreeMap<String, Schedule>,
    pub templates: Vec<Schedule>,
}
impl Library {
    pub fn resolve(&self, kind: Kind, date: Date, lang: &str) -> Schedule {
        for k in [key(kind, Some(date)), key(kind, None)] {
            if let Some(s) = self.overrides.get(&k).or_else(|| self.originals.get(&k)) {
                return Schedule {
                    date: Some(date),
                    ..s.clone()
                };
            }
        }
        Schedule {
            id: id(),
            kind,
            date: Some(date),
            language: lang.into(),
            source: "Local starter · edit before use".into(),
            parts: vec![Part::new("First assignment", 300)],
        }
    }
    pub fn import(&mut self, s: Schedule) -> bool {
        let k = s.key();
        let conflict = self.overrides.contains_key(&k);
        self.originals.insert(k, s);
        conflict
    }
    pub fn save(&mut self, mut s: Schedule, template: bool) {
        if template {
            s.date = None;
        }
        self.overrides.insert(s.key(), s);
    }
    pub fn restore(&mut self, kind: Kind, date: Option<Date>) {
        self.overrides.remove(&key(kind, date));
    }
}
