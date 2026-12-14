use crate::{schedule::*, timer::MAX_SECONDS};
use chrono::NaiveDate;
use serde::Deserialize;
use std::{io::Read, path::Path};

const MAX_SCHEDULE_BYTES: u64 = 1_048_576;

pub trait ScheduleProvider {
    fn load(&self) -> Result<Schedule, String>;
}
pub struct LocalFile<'a> {
    pub path: &'a Path,
    pub kind: Kind,
    pub date: NaiveDate,
    pub language: &'a str,
}
#[derive(Deserialize)]
struct Meeting {
    items: Items,
}
#[derive(Deserialize)]
struct Items {
    item: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "@duration")]
    duration: String,
    #[serde(rename = "@section", default)]
    section: String,
    #[serde(rename = "@bell")]
    bell: Option<bool>,
    #[serde(rename = "@closing")]
    closing: Option<u32>,
}
pub fn duration(value: &str) -> Result<u32, String> {
    let invalid = "Use minutes:seconds or hours:minutes:seconds, up to 24 hours.";
    let numbers = value
        .trim()
        .split(':')
        .map(|part| {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(());
            }
            part.parse::<u32>().map_err(|_| ())
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| invalid)?;
    match numbers.as_slice() {
        [m, s] if *m <= 1440 && *s < 60 && m * 60 + s <= MAX_SECONDS => Ok(m * 60 + s),
        [h, m, s] if *h <= 24 && *m < 60 && *s < 60 && h * 3600 + m * 60 + s <= MAX_SECONDS => {
            Ok(h * 3600 + m * 60 + s)
        }
        _ => Err(invalid.into()),
    }
}
impl ScheduleProvider for LocalFile<'_> {
    fn load(&self) -> Result<Schedule, String> {
        let file = std::fs::File::open(self.path).map_err(|e| e.to_string())?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err("Select a regular JSON or XML file.".into());
        }
        let mut data = String::new();
        file.take(MAX_SCHEDULE_BYTES + 1)
            .read_to_string(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > MAX_SCHEDULE_BYTES {
            return Err("Schedule exceeds 1 MiB.".into());
        }
        let schedule: Schedule = if data
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('<')
        {
            let xml: Meeting =
                quick_xml::de::from_str(&data).map_err(|e| format!("Invalid meeting XML: {e}"))?;
            let mut parts = vec![];
            for (i, item) in xml.items.item.into_iter().enumerate() {
                parts.push(Part {
                    id: format!("item-{}", i + 1),
                    section: item.section,
                    warning: item.closing,
                    bell: item.bell,
                    ..Part::new(&item.name, duration(&item.duration)?)
                });
            }
            Schedule {
                id: format!("xml-{:?}-{}", self.kind, self.date),
                kind: self.kind,
                date: Some(self.date),
                language: self.language.into(),
                source: format!(
                    "OnlyT XML · {}",
                    self.path.file_name().unwrap_or_default().to_string_lossy()
                ),
                parts,
            }
        } else {
            serde_json::from_str(&data).map_err(|e| format!("Invalid schedule JSON: {e}"))?
        };
        schedule.validate()?;
        Ok(schedule)
    }
}
