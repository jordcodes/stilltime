use chrono::{NaiveDate, NaiveDateTime};
use stilltime::{provider::*, schedule::*, store::*};
fn date() -> NaiveDate {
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
            select(
                now.parse::<NaiveDateTime>().unwrap(),
                &Config::default().slots
            ),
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
