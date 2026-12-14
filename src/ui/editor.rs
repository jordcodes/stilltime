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
        let title = cx.new(|cx| TextField::replaceable(part.title.clone(), w, cx));
        let time = cx.new(|cx| TextField::replaceable(digits(part.seconds.into()), w, cx));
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
            name: cx.new(|cx| {
                TextField::replaceable(format!("{} copy", self.schedule.kind.label()), w, cx)
            }),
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
        if matches!(scope, SaveScope::Template) {
            let name = editor.name.read(cx).value().trim();
            if name.is_empty() || name.len() > MAX_SHORT_TEXT {
                self.message = "Enter a short template name.".into();
                return;
            }
            draft = draft.duplicate_with_source(name.into());
        }
        self.apply_schedule(draft, scope, cx);
    }

    fn apply_schedule(
        &mut self,
        mut draft: crate::Schedule,
        scope: SaveScope,
        cx: &mut Context<Self>,
    ) {
        let (index, reset) =
            match selection_after_edit(self.part(), self.index, &draft.parts, self.timer.started())
            {
                Ok(selection) => selection,
                Err(error) => {
                    self.message = error.into();
                    return;
                }
            };
        if let Err(e) = draft.validate() {
            self.message = e;
            return;
        }
        let mut config = self.config.clone();
        match scope {
            SaveScope::Date | SaveScope::Default => {
                draft.date = Some(self.date());
                draft.source = "Local schedule".into();
                config
                    .library
                    .save(draft.clone(), matches!(scope, SaveScope::Default));
            }
            SaveScope::Template => {
                let mut template = draft.clone();
                template.date = None;
                config.library.templates.push(template);
            }
        }
        if !self.commit_schedule(config) {
            return;
        }
        self.index = index;
        self.schedule = draft;
        // Keep the edited row in view for consecutive sidebar edits.
        self.scroll
            .scroll_to_item(self.inline.as_ref().map_or(self.index, |e| e.index));
        self.draft = None;
        self.inline = None;
        self.set_page(Page::Timer);
        if reset {
            self.reset(cx)
        } else {
            self.notify_clock(cx)
        }
    }

    pub(super) fn commit_schedule(&mut self, config: crate::Config) -> bool {
        if let Err(error) = self.store.save(&config) {
            self.message = format!("Could not save schedule: {error}");
            self.store.log(&self.message);
            return false;
        }
        self.message.clear();
        self.config = config;
        true
    }

    pub(super) fn save_template(&mut self, cx: &mut Context<Self>) {
        let Some(field) = &self.schedule_menu else {
            return;
        };
        let name = field.read(cx).value().trim();
        if name.is_empty() || name.len() > MAX_SHORT_TEXT {
            self.message = "Enter a short template name.".into();
            return;
        }
        let mut template = self.schedule.duplicate_with_source(name.into());
        template.date = None;
        let mut config = self.config.clone();
        config.library.templates.push(template);
        if self.commit_schedule(config) {
            self.schedule_menu = None;
            self.message = "Template saved in the meeting picker.".into();
        }
    }

    fn cancel_editor(&mut self) {
        self.message.clear();
        self.draft = None;
        self.set_page(Page::Timer);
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
                self.btn(cx, "Save", |s, w, cx| s.save_editor(SaveScope::Date, w, cx))
                    .primary(),
            )
            .child(self.btn(cx, "Cancel", |s, _, _| s.cancel_editor()).ghost())
            .child(div().flex_1())
            .child(
                self.btn(cx, "•••", |s, _, _| {
                    if let Some(d) = &mut s.draft {
                        d.more = !d.more;
                    }
                })
                .tooltip("Templates and defaults")
                .selected(d.more)
                .aria_expanded(d.more),
            );
        let mut panel = col().flex_shrink_0().gap_2().child(heading).child(actions);
        if d.more {
            panel = panel.child(
                row()
                    .flex_wrap()
                    .child(self.btn(cx, "Save as default", |s, w, cx| {
                        s.save_editor(SaveScope::Default, w, cx)
                    }))
                    .child(
                        self.btn(cx, "Restore original…", |s, _, _| {
                            s.message.clear();
                            s.set_page(Page::Restore)
                        })
                        .disabled(self.timer.started()),
                    )
                    .child(div().min_w(px(120.)).flex_1().child(d.name.clone()))
                    .child(self.btn(cx, "Save as template", |s, w, cx| {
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
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
                match event.keystroke.key.as_str() {
                    "enter" if !event.is_held => {
                        let template = s
                            .draft
                            .as_ref()
                            .is_some_and(|d| d.more && d.name.focus_handle(cx).is_focused(w));
                        s.save_editor(
                            if template {
                                SaveScope::Template
                            } else {
                                SaveScope::Date
                            },
                            w,
                            cx,
                        )
                    }
                    "escape" => s.cancel_editor(),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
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

fn update_assignment(parts: &mut Vec<Part>, index: usize, part: Part) -> Result<(), &'static str> {
    let len = parts.len();
    match parts.get_mut(index) {
        Some(old) if old.id == part.id => *old = part,
        None if index == len && index < MAX_PARTS => parts.push(part),
        _ => return Err("The schedule changed. Cancel and reopen this row."),
    }
    Ok(())
}

pub(crate) struct InlineEdit {
    pub(super) index: usize,
    row: EditRow,
}

impl Operator {
    pub(super) fn edit_in_place(
        &mut self,
        index: usize,
        focus_time: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(edit) = &self.inline {
            self.message = "Save or cancel the open row first.".into();
            self.scroll.scroll_to_item(edit.index);
            cx.notify();
            return;
        }
        let part = match self.schedule.parts.get(index) {
            Some(part) => part.clone(),
            None if index == self.schedule.parts.len() && index < MAX_PARTS => Part::new("", 300),
            _ => return,
        };
        self.message.clear();
        self.schedule_menu = None;
        let row = EditRow::new(part, w, cx);
        let field = if focus_time { &row.time } else { &row.title };
        w.focus(&field.focus_handle(cx), cx);
        self.inline = Some(InlineEdit { index, row });
        self.scroll.scroll_to_item(index);
        cx.notify();
    }

    fn finish_inline(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = &self.inline else { return };
        let part = match edit.row.read(cx) {
            Ok(part) => part,
            Err(e) => {
                self.message = e;
                return;
            }
        };
        let mut draft = self.schedule.clone();
        if let Err(e) = update_assignment(&mut draft.parts, edit.index, part) {
            self.message = e.into();
            return;
        }
        self.apply_schedule(draft, SaveScope::Date, cx);
    }

    fn cancel_inline(&mut self) {
        self.inline = None;
        self.message.clear();
    }

    pub(super) fn sidebar_total(&self, cx: &App) -> String {
        let mut total = self.schedule.total_seconds();
        if let Some(edit) = &self.inline {
            let Ok(seconds) = edit.row.seconds(cx) else {
                return "Check time".into();
            };
            total += seconds;
            if let Some(old) = self.schedule.parts.get(edit.index) {
                total -= old.seconds;
            }
        }
        digits(total.into())
    }

    pub(super) fn inline_row(&self, edit: &InlineEdit, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let locked = edit.index == self.index && self.timer.started();
        let adding = edit.index == self.schedule.parts.len();
        col()
            .flex_shrink_0()
            .gap_1()
            .p_2()
            .rounded_md()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.accent))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "enter" if !event.is_held => s.finish_inline(cx),
                    "escape" => s.cancel_inline(),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(div().text_sm().text_color(rgb(p.accent)).child(if adding {
                "New assignment".into()
            } else {
                format!("Assignment {:02}", edit.index + 1)
            }))
            .child(edit.row.title.clone())
            .child(
                row()
                    .justify_between()
                    .text_sm()
                    .text_color(rgb(p.muted))
                    .child(if locked {
                        "Timer in use"
                    } else {
                        "Min or m:ss"
                    })
                    .child(
                        div()
                            .w(px(92.))
                            .when(!locked, |d| d.child(edit.row.time.clone()))
                            .when(locked, |d| d.child(time(edit.row.part.seconds))),
                    ),
            )
            .child(
                row()
                    .gap_1()
                    .child(
                        self.btn(cx, "Save", |s, _, cx| s.finish_inline(cx))
                            .primary()
                            .h(px(32.)),
                    )
                    .child(
                        self.btn(cx, "Cancel", |s, _, _| s.cancel_inline())
                            .ghost()
                            .h(px(32.)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Part, duration, parse_time, selection_after_edit, update_assignment};
    #[test]
    fn sidebar_replaces_or_appends_without_overwriting_another_assignment() {
        let mut parts = vec![Part::new("Talk", 60)];
        let mut edit = parts[0].clone();
        edit.seconds = 120;
        update_assignment(&mut parts, 0, edit.clone()).unwrap();
        assert_eq!(parts[0], edit);
        let other = Part::new("Song", 0);
        assert!(update_assignment(&mut parts, 0, other.clone()).is_err());
        assert!(update_assignment(&mut parts, 2, other.clone()).is_err());
        update_assignment(&mut parts, 1, other.clone()).unwrap();
        assert_eq!(parts, [edit, other]);
    }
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
