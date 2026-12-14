use super::*;
use crate::Part;
use stilltime::schedule::{MAX_PARTS, MAX_SHORT_TEXT};

pub(crate) struct Editor {
    pub(super) rows: Vec<EditRow>,
    name: Entity<TextField>,
    more: bool,
    scroll: ScrollHandle,
    removed: Option<(usize, EditRow)>,
}

pub(super) struct EditRow {
    pub(super) part: Part,
    title: Entity<TextField>,
    time: Entity<TextField>,
}

enum SaveScope {
    Session,
    Date,
    Default,
    Template,
}

pub(super) fn parse_time(value: &str) -> Result<u32, String> {
    let value = value.trim();
    if value.contains(':') {
        duration(value)
    } else {
        duration(&format!("{value}:00"))
    }
    .map_err(|_| "Use minutes or m:ss, up to 24 hours.".into())
}

impl EditRow {
    fn new(part: Part, w: &mut Window, cx: &mut Context<Operator>) -> Self {
        let title = cx.new(|cx| TextField::new(part.title.clone(), w, cx));
        let time = cx.new(|cx| TextField::duration(digits(part.seconds.into()), w, cx));
        cx.observe(&time, |_, _, cx| cx.notify()).detach();
        Self { part, title, time }
    }
    fn seconds(&self, cx: &App) -> Result<u32, String> {
        parse_time(self.time.read(cx).value())
    }
    fn read(&self, cx: &App) -> Result<Part, String> {
        let title = self.title.read(cx).value().trim();
        if title.is_empty() {
            return Err("Enter a title.".into());
        }
        if title.len() > MAX_SHORT_TEXT {
            return Err("Shorten the title.".into());
        }
        Ok(Part {
            title: title.into(),
            seconds: self.seconds(cx)?,
            ..self.part.clone()
        })
    }
}

fn scroll_header(w: &Window) -> bool {
    w.viewport_size().width < px(600.) || w.viewport_size().height < px(440.)
}

impl Editor {
    fn reveal(&self, i: usize, w: &Window) {
        self.scroll
            .scroll_to_item(i + usize::from(scroll_header(w)));
    }
}

// Follow the assignment across reordering, including when titles repeat.
fn selection_after_edit(
    current: &Part,
    old_index: usize,
    parts: &[Part],
    started: bool,
) -> Result<(usize, bool), &'static str> {
    let index = parts.iter().position(|p| p.id == current.id);
    let reset = index.is_none_or(|i| parts[i].seconds != current.seconds);
    if reset && started {
        return Err("Reset the current timer before removing it or changing its duration.");
    }
    let last = parts
        .len()
        .checked_sub(1)
        .ok_or("Add at least one assignment.")?;
    Ok((index.unwrap_or(old_index.min(last)), reset))
}

impl Operator {
    pub(super) fn begin_edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let scroll = ScrollHandle::new();
        if !scroll_header(w) {
            scroll.scroll_to_item(self.index);
        }
        self.draft = Some(Editor {
            rows: self
                .schedule
                .parts
                .iter()
                .cloned()
                .map(|p| EditRow::new(p, w, cx))
                .collect(),
            name: cx
                .new(|cx| TextField::new(format!("{} copy", self.schedule.kind.label()), w, cx)),
            more: false,
            scroll,
            removed: None,
        });
    }

    fn save_editor(&mut self, scope: SaveScope, w: &Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.draft else { return };
        let mut draft = self.schedule.clone();
        draft.parts.clear();
        for (i, row) in editor.rows.iter().enumerate() {
            match row.read(cx) {
                Ok(part) => draft.parts.push(part),
                Err(e) => {
                    editor.reveal(i, w);
                    self.message = format!("Row {} · {e}", i + 1);
                    return;
                }
            }
        }
        let (index, reset) =
            match selection_after_edit(self.part(), self.index, &draft.parts, self.timer.started())
            {
                Ok(selection) => selection,
                Err(error) => {
                    self.message = error.into();
                    return;
                }
            };
        if matches!(scope, SaveScope::Template) {
            let name = editor.name.read(cx).value().trim();
            if name.is_empty() || name.len() > MAX_SHORT_TEXT {
                self.message = "Enter a short template name.".into();
                return;
            }
            draft = draft.duplicate_with_source(name.into());
        }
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
                let mut template = draft.clone();
                template.date = None;
                self.config.library.templates.push(template);
                self.save()
            }
            SaveScope::Session => draft.source = "Session only".into(),
        }
        self.index = index;
        self.schedule = draft;
        self.scroll.scroll_to_item(self.index);
        self.draft = None;
        self.set_page(Page::Timer);
        if reset {
            self.reset(cx)
        } else {
            self.notify_clock(cx)
        }
    }

    // GPUI's default Tab order includes only painted fields. Walk the draft
    // so Tab can reach the next row even when it is below the viewport.
    fn tab_row(&self, backwards: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &self.draft else { return };
        let mut fields = Vec::with_capacity(2 * d.rows.len() + 1);
        if d.more {
            fields.push((None, &d.name));
        }
        for (i, r) in d.rows.iter().enumerate() {
            fields.push((Some(i), &r.title));
            if !self.timer.started() || self.part().id != r.part.id {
                fields.push((Some(i), &r.time));
            }
        }
        let Some(current) = fields
            .iter()
            .position(|(_, f)| f.focus_handle(cx).is_focused(w))
        else {
            return;
        };
        let step = if backwards { fields.len() - 1 } else { 1 };
        let (row, field) = fields[(current + step) % fields.len()];
        if let Some(i) = row {
            d.reveal(i, w)
        } else {
            d.scroll.scroll_to_item(0)
        }
        w.focus(&field.focus_handle(cx), cx);
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn editor(&self, w: &Window, cx: &Context<Self>) -> Div {
        let Some(d) = &self.draft else { return col() };
        let p = self.palette();
        let narrow = w.viewport_size().width < px(600.);
        let total: Result<u32, _> = d.rows.iter().map(|r| r.seconds(cx)).sum();
        let heading = row()
            .flex_wrap()
            .child(title(format!(
                "{} · {}",
                self.schedule.kind.label(),
                self.date().strftime("%a %d %b")
            )))
            .child(div().flex_1())
            .child(
                div()
                    .text_color(rgb(p.accent))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(total.map_or_else(
                        |_| "Check times".to_owned(),
                        |s| format!("{} total", digits(s.into())),
                    )),
            );
        let actions = row()
            .flex_wrap()
            .child(
                self.btn(cx, "This session", |s, w, cx| {
                    s.save_editor(SaveScope::Session, w, cx)
                })
                .primary()
                .tooltip("Use edits until you close or switch meetings"),
            )
            .child(self.btn(cx, "Save for date", |s, w, cx| {
                s.save_editor(SaveScope::Date, w, cx)
            }))
            .child(
                self.btn(cx, "More", |s, _, _| {
                    if let Some(d) = &mut s.draft {
                        d.more = !d.more
                    }
                })
                .selected(d.more)
                .aria_expanded(d.more),
            )
            .child(div().flex_1())
            .child(
                self.btn(cx, "Cancel", |s, _, _| {
                    s.message.clear();
                    s.draft = None;
                    s.set_page(Page::Timer)
                })
                .ghost(),
            );
        let mut panel = col().flex_shrink_0().gap_2().child(heading).child(actions);
        if d.more {
            panel = panel.child(
                row()
                    .flex_wrap()
                    .child(self.btn(cx, "Save as default", |s, w, cx| {
                        s.save_editor(SaveScope::Default, w, cx)
                    }))
                    .child(self.btn(cx, "Restore…", |s, _, _| {
                        s.message.clear();
                        s.set_page(Page::Restore)
                    }))
                    .child(div().min_w(px(120.)).flex_1().child(d.name.clone()))
                    .child(self.btn(cx, "Duplicate as template", |s, w, cx| {
                        s.save_editor(SaveScope::Template, w, cx)
                    })),
            );
        }
        let mut tools = row().flex_wrap().child(
            self.btn(cx, "+ Add assignment", |s, w, cx| {
                if let Some(d) = &mut s.draft
                    && d.rows.len() < MAX_PARTS
                {
                    let row = EditRow::new(Part::new("", 300), w, cx);
                    w.focus(&row.title.focus_handle(cx), cx);
                    d.rows.push(row);
                    d.scroll.scroll_to_bottom();
                }
            })
            .disabled(d.rows.len() >= MAX_PARTS),
        );
        if d.removed.is_some() {
            tools = tools.child(
                self.btn(cx, "Undo remove", |s, w, _| {
                    if let Some(d) = &mut s.draft
                        && d.rows.len() < MAX_PARTS
                        && let Some((i, row)) = d.removed.take()
                    {
                        d.rows.insert(i, row);
                        d.reveal(i, w);
                    }
                })
                .disabled(d.rows.len() >= MAX_PARTS),
            );
        }
        panel = panel.child(
            div()
                .text_sm()
                .text_color(rgb(p.muted))
                .child("Enter minutes (5), minutes and seconds (5:30), or 0 for untimed."),
        );
        let mut body = col()
            .flex_1()
            .min_h_0()
            .p_3()
            .gap_2()
            .capture_action(cx.listener(|s, _: &widgets::Tab, w, cx| s.tab_row(false, w, cx)))
            .capture_action(cx.listener(|s, _: &widgets::TabPrev, w, cx| s.tab_row(true, w, cx)));
        let mut list = col()
            .gap_1()
            .min_h_0()
            .flex_1()
            .id("assignments")
            .track_scroll(&d.scroll)
            .overflow_y_scroll();
        if scroll_header(w) {
            list = list.child(panel);
        } else {
            body = body.child(panel);
        }
        for (i, r) in d.rows.iter().enumerate() {
            let active = self.timer.started() && r.part.id == self.part().id;
            let inputs = row()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(p.muted))
                        .w(px(28.))
                        .child(format!("{:02}", i + 1)),
                )
                .child(div().flex_1().min_w_0().child(r.title.clone()))
                .child(
                    div()
                        .w(px(98.))
                        .flex_shrink_0()
                        .when(active, |el| {
                            el.text_sm()
                                .text_color(rgb(p.accent))
                                .child(format!("{} fixed", digits(r.part.seconds.into())))
                        })
                        .when(!active, |el| el.child(r.time.clone())),
                );
            let controls = row()
                .gap_1()
                .child(
                    self.btn(cx, format!("details-{i}"), move |s, w, cx| {
                        s.go(Page::Part(i), w, cx)
                    })
                    .label("Details")
                    .ghost(),
                )
                .child(self.move_button(i, true, cx).disabled(i == 0))
                .child(
                    self.move_button(i, false, cx)
                        .disabled(i + 1 == d.rows.len()),
                )
                .child(
                    self.btn(cx, format!("remove-{i}"), move |s, _, _| {
                        if let Some(d) = &mut s.draft
                            && d.rows.len() > 1
                            && i < d.rows.len()
                        {
                            d.removed = Some((i, d.rows.remove(i)));
                        }
                    })
                    .label("×")
                    .tooltip("Remove assignment")
                    .square(px(32.))
                    .ghost()
                    .disabled(active || d.rows.len() == 1),
                );
            list = list.child(
                row()
                    .flex_shrink_0()
                    .py_1()
                    .gap_1()
                    .when(narrow, |el| el.flex_col().items_stretch())
                    .child(inputs)
                    .child(controls),
            );
        }
        if scroll_header(w) {
            body.child(list.child(tools.flex_shrink_0()))
        } else {
            body.child(list).child(tools)
        }
    }

    fn move_button(&self, i: usize, up: bool, cx: &Context<Self>) -> Button {
        self.btn(cx, format!("move-{i}-{up}"), move |s, w, _| {
            let j = if up { i.saturating_sub(1) } else { i + 1 };
            if let Some(d) = &mut s.draft
                && i < d.rows.len()
                && j < d.rows.len()
            {
                d.rows.swap(i, j);
                d.reveal(j, w);
            }
        })
        .label(if up { "↑" } else { "↓" })
        .tooltip(if up { "Move up" } else { "Move down" })
        .square(px(32.))
        .ghost()
    }
}

#[cfg(test)]
mod tests {
    use super::{Part, duration, parse_time, selection_after_edit};
    #[test]
    fn edits_follow_the_current_assignment_and_protect_started_timers() {
        let current = Part::new("Talk", 300);
        let other = Part::new("Talk", 300);
        let mut rows = [other, current.clone()];
        rows[1].title = "New title".into();
        assert_eq!(
            selection_after_edit(&current, 0, &rows, true),
            Ok((1, false))
        );
        rows[1].seconds = 60;
        assert!(selection_after_edit(&current, 0, &rows, true).is_err());
        assert_eq!(
            selection_after_edit(&current, 0, &rows, false),
            Ok((1, true))
        );
        assert!(selection_after_edit(&current, 1, &rows[..1], true).is_err());
        assert_eq!(
            selection_after_edit(&current, 1, &rows[..1], false),
            Ok((0, true))
        );
        assert!(selection_after_edit(&current, 0, &[], false).is_err());
    }

    #[test]
    fn typing_minutes_does_not_change_import_format() {
        for (input, expected) in [
            (" 5 ", 300),
            ("0", 0),
            ("3:30", 210),
            ("1:20:05", 4805),
            ("1440", 86400),
        ] {
            assert_eq!(parse_time(input), Ok(expected));
        }
        assert!(duration("5").is_err());
        for input in ["", "-2", "1:60", "5.5", "1441", "9999999999999999"] {
            assert!(parse_time(input).is_err())
        }
    }
}
