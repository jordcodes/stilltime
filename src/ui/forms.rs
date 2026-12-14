use super::*;
use crate::{Clock, Part, id, select};
use jiff::{Zoned, civil::Time};
use stilltime::schedule::MAX_PARTS;

#[derive(Clone, Copy)]
enum SaveScope {
    Session,
    Date,
    Default,
    Template,
}

fn parse_slot(input: &str) -> Result<(u32, Time), &'static str> {
    let err = "Use weekday 1–7 and 24-hour time, e.g. 3 19:00.";
    let mut parts = input.split_whitespace();
    let day = parts.next().ok_or(err)?.parse::<u32>().map_err(|_| err)?;
    let time_str = parts.next().ok_or(err)?;
    if parts.next().is_some() {
        return Err(err);
    }
    let time = Time::strptime("%H:%M", time_str).map_err(|_| err)?;
    Ok((day, time))
}

fn parse_hex_color(input: &str) -> Result<u32, &'static str> {
    let err = "Use six hex digits, e.g. #FFBB22.";
    let hex = input.strip_prefix('#').unwrap_or(input);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(err);
    }
    u32::from_str_radix(hex, 16).map_err(|_| err)
}

impl Operator {
    pub(super) fn go(&mut self, page: Page, w: &mut Window, cx: &mut Context<Self>) {
        self.message.clear();
        let values = match page {
            Page::Meetings => vec![self.date().to_string()],
            Page::Duration => vec![digits(self.part().seconds as i64)],
            Page::Editor => vec![format!("{} copy", self.schedule.kind.label())],
            Page::Part(i) => {
                let Some(d) = &self.draft else { return };
                match d.parts.get(i) {
                    Some(p) => vec![
                        p.title.clone(),
                        digits(p.seconds.into()),
                        p.section.clone(),
                        p.notes.clone(),
                        p.warning.map(|v| v.to_string()).unwrap_or_default(),
                        p.bell
                            .map(|b| if b { "on" } else { "off" }.to_string())
                            .unwrap_or_default(),
                    ],
                    None => vec![
                        String::new(),
                        digits(300),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                    ],
                }
            }
            Page::Settings => {
                let c = &self.config;
                let mut v = vec![c.language.clone()];
                for slot in &c.slots {
                    v.push(format!("{} {}", slot.day, slot.time.strftime("%H:%M")))
                }
                v.push(c.warning.to_string());
                v.extend(c.colors.map(|c| format!("#{c:06X}")));
                v
            }
            _ => vec![],
        };
        self.fields = values
            .into_iter()
            .map(|value| cx.new(|cx| TextField::new(value, w, cx)))
            .collect();
        if let Some(first) = self.fields.first() {
            w.focus(&first.focus_handle(cx), cx);
        }
        self.page = page;
    }
    fn value(&self, i: usize, cx: &App) -> String {
        self.fields
            .get(i)
            .map(|f| f.read(cx).value().trim().to_string())
            .unwrap_or_default()
    }
    fn field(&self, i: usize, label: &str) -> Div {
        let Some(input) = self.fields.get(i) else {
            return row();
        };
        row()
            .child(div().w(px(290.)).child(label.to_owned()))
            .child(div().flex_1().child(input.clone()))
    }
    fn open_meeting(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let Ok(date) = self.value(0, cx).parse() else {
            self.message = "Enter a date as YYYY-MM-DD.".into();
            return;
        };
        self.message.clear();
        self.load(
            self.config
                .library
                .resolve(kind, date, &self.config.language),
            cx,
        )
    }
    pub(super) fn meetings(&self, cx: &Context<Self>) -> Div {
        let mut d = col()
            .child(title("Choose a meeting"))
            .child(self.field(0, "Meeting date (YYYY-MM-DD)"))
            .child(
                row()
                    .children([Kind::Midweek, Kind::Weekend, Kind::Custom].map(|kind| {
                        self.btn(cx, kind.label(), move |s, _, cx| s.open_meeting(kind, cx))
                    }))
                    .child(self.btn(cx, "Automatic", |s, _, cx| {
                        s.message.clear();
                        let (k, date) = select(Zoned::now().datetime(), &s.config.slots);
                        s.load(s.config.library.resolve(k, date, &s.config.language), cx)
                    })),
            )
            .child(
                row()
                    .child(self.btn(cx, "Import JSON or XML", |s, _, cx| s.import(cx)))
                    .child(self.btn(cx, "Cancel", |s, _, _| {
                        s.message.clear();
                        s.set_page(Page::Timer)
                    })),
            )
            .child("JSON uses its meeting details. Open the target meeting before importing XML.");
        if !self.config.library.templates.is_empty() {
            d = d.child(title("Local templates"))
        }
        for (i, t) in self.config.library.templates.iter().enumerate() {
            d = d.child(
                row()
                    .child(self.btn(cx, format!("Use {}", i + 1), move |s, _, cx| {
                        let Ok(date) = s.value(0, cx).parse() else {
                            s.message = "Enter a valid date.".into();
                            return;
                        };
                        let Some(mut template) = s.config.library.templates.get(i).cloned() else {
                            return;
                        };
                        s.message.clear();
                        template.date = Some(date);
                        s.load(template, cx)
                    }))
                    .child(t.source.clone()),
            )
        }
        d
    }
    fn import(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        let kind = self.schedule.kind;
        let date = self.date();
        let language = self.config.language.clone();
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) if !paths.is_empty() => {
                    cx.background_executor()
                        .spawn(async move {
                            LocalFile {
                                path: &paths[0],
                                kind,
                                date,
                                language: &language,
                            }
                            .load()
                        })
                        .await
                }
                Ok(Ok(_)) => return,
                _ => Err("Unable to open file picker.".into()),
            };
            let _ = this.update(cx, |s, cx| {
                match result {
                    Err(e) => {
                        s.store.log(&e);
                        s.message = e
                    }
                    Ok(imported) => {
                        let kind = imported.kind;
                        let day = imported.date.unwrap_or(date);
                        let conflict = s.config.library.import(imported.clone());
                        let resolved = s.config.library.resolve(kind, day, &s.config.language);
                        if conflict
                            || resolved.id != imported.id
                            || resolved.parts != imported.parts
                        {
                            s.message =
                                "Import cached. Local edits kept. Use Edit → Restore to switch."
                                    .into()
                        } else {
                            s.message.clear();
                        }
                        s.save();
                        s.load(resolved, cx);
                    }
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn save_editor(&mut self, scope: SaveScope, cx: &mut Context<Self>) {
        let Some(mut draft) = self.draft.clone() else {
            return;
        };
        if let Err(e) = draft.validate() {
            self.message = e;
            return;
        }
        self.message.clear();
        match scope {
            SaveScope::Date | SaveScope::Default => {
                draft.source = "Local schedule".into();
                self.config
                    .library
                    .save(draft.clone(), matches!(scope, SaveScope::Default));
                self.save()
            }
            SaveScope::Template => {
                let name = self.value(0, cx);
                if name.is_empty() {
                    self.message = "Name the template first.".into();
                    return;
                }
                draft = draft.duplicate_with_source(name);
                let mut template = draft.clone();
                template.date = None;
                self.config.library.templates.push(template);
                self.save()
            }
            SaveScope::Session => draft.source = "Session only".into(),
        }
        self.load(draft, cx)
    }
    pub(super) fn editor(&self, cx: &Context<Self>) -> Div {
        let Some(draft) = &self.draft else {
            return col();
        };
        let mut d = col()
            .child(title(format!(
                "Edit {}  ·  {}",
                draft.kind.label(),
                self.date()
            )))
            .child(
                row()
                    .child(
                        self.btn(cx, "This session", |s, _, cx| {
                            s.save_editor(SaveScope::Session, cx)
                        })
                        .primary(),
                    )
                    .child(self.btn(cx, "Save for date", |s, _, cx| {
                        s.save_editor(SaveScope::Date, cx)
                    }))
                    .child(self.btn(cx, "Save as default", |s, _, cx| {
                        s.save_editor(SaveScope::Default, cx)
                    }))
                    .child(self.btn(cx, "Restore…", |s, _, _| {
                        s.message.clear();
                        s.set_page(Page::Restore)
                    }))
                    .child(self.btn(cx, "Cancel", |s, _, _| {
                        s.message.clear();
                        s.draft = None;
                        s.set_page(Page::Timer)
                    })),
            )
            .child(
                row()
                    .child(self.field(0, "New custom template name").flex_1())
                    .child(self.btn(cx, "Duplicate as template", |s, _, cx| {
                        s.save_editor(SaveScope::Template, cx)
                    })),
            );
        for (i, p) in draft.parts.iter().enumerate() {
            let n = i + 1;
            d = d.child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .child(format!("{n}.  {}", p.title)),
                    )
                    .child(time(p.seconds))
                    .child(self.btn(cx, format!("Edit {n}"), move |s, w, cx| {
                        s.go(Page::Part(i), w, cx)
                    }))
                    .child(
                        self.btn(cx, format!("up-{i}"), move |s, _, _| {
                            if let Some(d) = &mut s.draft {
                                d.reorder(i, i.saturating_sub(1))
                            }
                        })
                        .label("↑")
                        .disabled(i == 0),
                    )
                    .child(
                        self.btn(cx, format!("down-{i}"), move |s, _, _| {
                            if let Some(d) = &mut s.draft {
                                d.reorder(i, i + 1)
                            }
                        })
                        .label("↓")
                        .disabled(n == draft.parts.len()),
                    )
                    .child(
                        self.btn(cx, format!("remove-{i}"), move |s, _, _| {
                            if let Some(d) = &mut s.draft
                                && d.parts.len() > 1
                                && i < d.parts.len()
                            {
                                d.parts.remove(i);
                            }
                        })
                        .label("Remove")
                        .disabled(draft.parts.len() == 1),
                    ),
            )
        }
        let len = draft.parts.len();
        d.child(
            row().child(
                self.btn(cx, "Add assignment", move |s, w, cx| {
                    s.go(Page::Part(len), w, cx)
                })
                .disabled(len >= MAX_PARTS),
            ),
        )
    }
    fn apply(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let v = |i| self.value(i, cx);
        match self.page {
            Page::Part(i) => {
                let title = v(0);
                let seconds = duration(&v(1))?;
                let section = v(2);
                let notes = v(3);
                let warning = match v(4).as_str() {
                    "" => None,
                    t => Some(t.parse().map_err(|_| "Enter warning seconds.")?),
                };
                let bell = match v(5).to_ascii_lowercase().as_str() {
                    "" => None,
                    "on" => Some(true),
                    "off" => Some(false),
                    _ => return Err("Use on, off or blank for bell.".into()),
                };
                let Some(draft) = &mut self.draft else {
                    return Ok(());
                };
                let mut updated = draft.clone();
                let part = Part {
                    id: updated
                        .parts
                        .get(i)
                        .map(|p| p.id.clone())
                        .unwrap_or_else(id),
                    title,
                    seconds,
                    section,
                    notes,
                    warning,
                    bell,
                };
                if i == updated.parts.len() {
                    updated.parts.push(part)
                } else if i < updated.parts.len() {
                    updated.parts[i] = part
                } else {
                    return Err("Assignment no longer exists.".into());
                }
                updated.validate()?;
                *draft = updated;
                self.go(Page::Editor, w, cx);
                return Ok(());
            }
            Page::Settings => {
                let mut c = self.config.clone();
                c.language = v(0);
                for (i, slot) in c.slots.iter_mut().enumerate() {
                    let (day, time) = parse_slot(&v(i + 1))?;
                    slot.day = day;
                    slot.time = time;
                }
                c.warning = v(3).parse().map_err(|_| "Use seconds for the warning.")?;
                for (i, color) in c.colors.iter_mut().enumerate() {
                    *color = parse_hex_color(&v(i + 4))?;
                }
                if !c.valid() {
                    return Err("Check language, weekdays and warning seconds.".into());
                }
                self.config = c;
                self.save();
                self.notify_clock(cx);
            }
            Page::Duration => {
                let seconds = duration(&v(0))?;
                if seconds == 0 {
                    return Err("Enter a positive duration.".into());
                }
                self.wake = None;
                self.last_tick = None;
                self.timer = Clock::new(seconds);
                self.notify_clock(cx);
            }
            _ => {}
        }
        self.message.clear();
        self.set_page(Page::Timer);
        Ok(())
    }
    pub(super) fn form_actions(&self, cx: &Context<Self>) -> Div {
        let cancel = self.btn(cx, "Cancel", |s, w, cx| {
            s.message.clear();
            if matches!(s.page, Page::Part(_) | Page::Restore) {
                s.go(Page::Editor, w, cx)
            } else {
                s.set_page(Page::Timer)
            }
        });
        let save = self
            .btn(cx, "Apply", |s, w, cx| {
                if let Err(e) = s.apply(w, cx) {
                    s.message = e
                }
            })
            .primary();
        row().child(save).child(cancel)
    }
    pub(super) fn form(&self, cx: &Context<Self>) -> Div {
        let mut d = col();
        let labels: &[_] = match self.page {
            Page::Settings => {
                d = d
                    .child(title("Preferences"))
                    .child(
                        row()
                            .child(self.btn(
                                cx,
                                if self.config.dark {
                                    "Use light theme"
                                } else {
                                    "Use dark theme"
                                },
                                |s, _, cx| {
                                    s.config.dark = !s.config.dark;
                                    s.theme(cx);
                                    s.notify_clock(cx);
                                    s.save()
                                },
                            ))
                            .child(self.btn(
                                cx,
                                if self.config.bell {
                                    "Bell on"
                                } else {
                                    "Bell off"
                                },
                                |s, _, _| {
                                    s.config.bell = !s.config.bell;
                                    s.save()
                                },
                            ))
                            .child(self.btn(cx, "Open data folder", |s, _, cx| {
                                cx.open_with_system(&s.store.dir)
                            })),
                    )
                    .child("Monday = 1, Sunday = 7. Use 24-hour local time.");
                &[
                    "Schedule language",
                    "Midweek day and time",
                    "Weekend day and time",
                    "Warning in seconds",
                    "Speaker digits",
                    "Speaker background",
                    "Warning colour",
                    "Overtime colour",
                ]
            }
            Page::Part(_) => {
                d = d
                    .child(title("Assignment"))
                    .child("00:00 is untimed. Blank warnings and bells use defaults.");
                &[
                    "Title",
                    "Duration (mm:ss)",
                    "Section",
                    "Notes",
                    "Warning in seconds",
                    "Bell (on / off)",
                ]
            }
            Page::Duration => {
                d = d
                    .child(title("Set a one-time duration"))
                    .child("This resets the current countdown. Reset returns to the schedule.");
                &["Duration (mm:ss)"]
            }
            Page::Restore => {
                return d
                    .child(title("Restore schedule?"))
                    .child("Remove this override and discard unsaved edits?")
                    .child(
                        row()
                            .child(
                                self.btn(cx, "Restore this date", |s, _, cx| s.restore(false, cx)),
                            )
                            .child(self.btn(cx, "Restore default", |s, _, cx| s.restore(true, cx)))
                            .child(self.btn(cx, "Cancel", |s, w, cx| s.go(Page::Editor, w, cx))),
                    );
            }
            _ => return d,
        };
        for (i, label) in labels.iter().enumerate() {
            d = d.child(self.field(i, label))
        }
        d.child(self.form_actions(cx))
    }
    fn restore(&mut self, default: bool, cx: &mut Context<Self>) {
        self.message.clear();
        let k = self.schedule.kind;
        let date = self.date();
        self.config.library.restore(k, (!default).then_some(date));
        self.save();
        self.load(
            self.config.library.resolve(k, date, &self.config.language),
            cx,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_hex_color, parse_slot};

    #[test]
    fn slot_and_hex_parsing_rejects_malformed_inputs() {
        assert!(parse_slot("3  19:00").is_ok());
        assert!(parse_slot("3 19:00 extra").is_err());
        assert_eq!(parse_hex_color("#ffbb22").unwrap(), 0xffbb22);
        assert_eq!(parse_hex_color("001122").unwrap(), 0x001122);
        assert!(parse_hex_color("##ffffff").is_err());
        assert!(parse_hex_color("+fffff").is_err());
    }
}
