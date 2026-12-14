use jiff::civil::{Date, DateTime};
use stilltime::{provider::*, schedule::*, store::*};
fn date() -> Date {
    "2026-12-16".parse().unwrap()
}
fn starter() -> Schedule {
    Library::default().resolve(Kind::Midweek, date(), "en")
}
#[test]
fn local_calendar() {
    for (now, kind, day) in [
        ("2026-12-14T14:00:00", Kind::Midweek, "2026-12-16"),
        ("2026-12-16T20:00:00", Kind::Midweek, "2026-12-16"),
        ("2026-12-16T23:00:00", Kind::Weekend, "2026-12-20"),
        ("2026-12-20T16:30:00", Kind::Midweek, "2026-12-23"),
    ] {
        assert_eq!(
            select(now.parse::<DateTime>().unwrap(), &Config::default().slots),
            (kind, day.parse().unwrap())
        )
    }
}
#[test]
fn edits() {
    let mut s = starter();
    let p = Part::new("Song", 0);
    s.parts.push(p.clone());
    s.reorder(1, 0);
    assert_eq!(s.parts[0], p);
    let copy = s.duplicate();
    assert_ne!(copy.id, s.id);
    assert_eq!(copy.parts, s.parts);
    s.parts.push(p);
    assert!(s.validate().is_err());
    s.parts.clear();
    assert!(s.validate().is_err())
}
#[test]
fn refresh() {
    let mut l = Library::default();
    let mut s = starter();
    l.import(s.clone());
    s.parts[0].seconds = 77;
    l.save(s.clone(), false);
    s.parts[0].seconds = 65;
    assert!(l.import(s));
    assert_eq!(l.resolve(Kind::Midweek, date(), "en").parts[0].seconds, 77);
    l.restore(Kind::Midweek, Some(date()));
    assert_eq!(l.resolve(Kind::Midweek, date(), "en").parts[0].seconds, 65)
}
#[test]
fn file_validation() {
    let f = tempfile::NamedTempFile::new().unwrap();
    let provider = LocalFile {
        path: f.path(),
        kind: Kind::Weekend,
        date: date(),
        language: "en",
    };
    for bad in [
        "{}",
        r#"<meeting><items><item name="Bad" duration="0:67"/></items></meeting>"#,
        "broken",
    ] {
        std::fs::write(f.path(), bad).unwrap();
        assert!(provider.load().is_err())
    }
    std::fs::write(f.path(),r#"<meeting><items><item name="Talk" duration="00:03:02" closing="30" bell="true"/></items></meeting>"#).unwrap();
    let s = provider.load().unwrap();
    assert_eq!(s.parts[0].seconds, 182);
    assert_eq!(s.parts[0].bell, Some(true));
    std::fs::write(f.path(), serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(provider.load().unwrap(), s);
}
#[test]
fn storage() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    assert!(Store::open(dir.path().into()).is_err());
    let (mut c, _) = store.load().unwrap();
    store.save(&c).unwrap();
    c.dark = true;
    c.library.save(starter(), true);
    store.save(&c).unwrap();
    let (loaded, _) = store.load().unwrap();
    assert!(loaded.dark);
    assert_eq!(loaded.library.overrides.len(), 1);
    for bad in ["{", r#"{"version":5}"#, r#"{"warning":999999}"#] {
        std::fs::write(dir.path().join("stilltime.json"), bad).unwrap();
        let (loaded, msg) = store.load().unwrap();
        assert!(!loaded.dark);
        assert!(!msg.is_empty());
    }
}

#[test]
fn practice_template_is_valid_and_reusable() {
    let s: Schedule = serde_json::from_str(include_str!("../docs/example.json")).unwrap();
    s.validate().unwrap();
    let mut lib = Library::default();
    lib.import(s.clone());
    let resolved = lib.resolve(Kind::Custom, date(), "en");
    assert_eq!(resolved.date, Some(date()));
    assert_eq!(resolved.parts, s.parts);
    assert_eq!(resolved.parts[1].seconds, 0);
}
#[test]
fn duration_bounds() {
    assert_eq!(duration("24:00:00").unwrap(), 86400);
    for d in [
        "24:00:01",
        "60:99",
        "-1:00",
        "+5:00",
        "5:+00",
        "999999999:00",
        "2:2:2:2",
    ] {
        assert!(duration(d).is_err())
    }
}
#[test]
fn validation_caps_and_log_sanitization() {
    let mut s = starter();
    s.parts[0].title = "x".repeat(MAX_SHORT_TEXT + 1);
    assert!(s.validate().is_err());
    s.parts[0].title = "Valid".into();
    s.parts[0].notes = "n".repeat(MAX_NOTES_TEXT + 1);
    assert!(s.validate().is_err());

    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().into()).unwrap();
    store.log("first\nforged\r\x1b[31m");
    let log = std::fs::read_to_string(dir.path().join("diagnostics.log")).unwrap();
    assert_eq!(log.lines().count(), 1);
    assert!(!log.contains('\x1b'));
}
#[test]
fn config_date_and_time_json_format_preserved() {
    let raw = r#"{"version":1,"slots":[{"day":3,"time":"19:00:00"},{"day":7,"time":"10:00:00"}]}"#;
    let config: Config = serde_json::from_str(raw).unwrap();
    assert!(config.valid());
    let serialized = serde_json::to_string(&config).unwrap();
    assert!(serialized.contains(r#""time":"19:00:00""#));
    assert!(serialized.contains(r#""time":"10:00:00""#));
}
#[test]
fn one_bell_even_after_extension() {
    use std::time::{Duration, Instant};
    let mut timer = stilltime::timer::Timer::new(5);
    let start = Instant::now();
    timer.adjust(-60);
    assert_eq!(timer.read(start).1, 1);
    timer.toggle(start);
    assert!(timer.bell_due(start + Duration::from_secs(1)));
    timer.adjust(60);
    assert!(!timer.bell_due(start + Duration::from_secs(70)));
}

#[test]
fn meeting_save_survives_restart_and_stays_on_its_date() {
    let dir = tempfile::tempdir().unwrap();
    let original = starter();
    let mut changed = original.clone();
    changed.parts[0].title = "Local notes".into();
    changed.parts[0].seconds = 450;
    {
        let store = Store::open(dir.path().into()).unwrap();
        let mut config = Config::default();
        config.library.import(original.clone());
        config.library.save(changed.clone(), false);
        store.save(&config).unwrap();
    }
    let store = Store::open(dir.path().into()).unwrap();
    let (mut config, notice) = store.load().unwrap();
    assert!(notice.is_empty());
    let library = &mut config.library;
    assert_eq!(library.resolve(Kind::Midweek, date(), "en"), changed);
    let next = "2026-12-23".parse().unwrap();
    assert_ne!(
        library.resolve(Kind::Midweek, next, "en").parts,
        changed.parts
    );
    assert_ne!(
        library.resolve(Kind::Weekend, date(), "en").parts,
        changed.parts
    );
    library.restore(Kind::Midweek, Some(date()));
    assert_eq!(library.resolve(Kind::Midweek, date(), "en"), original);
}
