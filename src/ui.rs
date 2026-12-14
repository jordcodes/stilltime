use super::*;
use gpui_component::{
    Disableable,
    button::{Button, ButtonVariants},
    input::Input,
};
use stilltime::provider::{LocalFile, ScheduleProvider, duration};
mod forms;

fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().gap_3()
}
fn title(text: impl Into<SharedString>) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(20.))
        .child(text.into())
}
fn btn(
    cx: &Context<Operator>,
    label: impl Into<SharedString>,
    action: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + 'static,
) -> Button {
    let label = label.into();
    Button::new(label.clone())
        .label(label)
        .h(px(38.))
        .on_click(cx.listener(move |s, _, w, cx| {
            s.message.clear();
            action(s, w, cx);
            cx.notify()
        }))
}
fn time(n: u32) -> String {
    if n == 0 {
        "Untimed".into()
    } else {
        digits(n.into())
    }
}
impl Operator {
    fn palette(&self) -> [u32; 6] {
        if self.config.dark {
            [0x16191e, 0x20242b, 0x343a44, 0xf2f4f7, 0xb3bccb, 0x174941]
        } else {
            [0xf4f6f8, 0xffffff, 0xdfe4e9, 0x17232d, 0x586779, 0xdaf2ea]
        }
    }
    fn panel(&self) -> Div {
        let [_, surface, line, ..] = self.palette();
        col()
            .bg(rgb(surface))
            .border_1()
            .border_color(rgb(line))
            .rounded_xl()
            .p_5()
    }
    fn toggle_output(&mut self, cx: &mut Context<Self>) {
        self.config.visible = !self.config.visible;
        self.save();
        self.route(cx)
    }
    fn home(&self, w: &Window, cx: &Context<Self>) -> Div {
        let [_, _, line, ink, muted, selected] = self.palette();
        let (phase, left) = self.timer.read(Instant::now());
        let timed = self.part().seconds > 0;
        let warning = self.part().warning.unwrap_or(self.config.warning);
        let color = if left <= 0 && timed {
            if self.config.dark { 0xff7777 } else { 0xbe3030 }
        } else if left <= warning as i64 && timed {
            if self.config.dark { 0xffc353 } else { 0x995600 }
        } else {
            ink
        };
        let label = if timed {
            digits(left)
        } else {
            "—".to_owned()
        };
        #[cfg(feature = "smoke")]
        eprintln!("operator {label}");
        let font = ((f32::from(w.viewport_size().width) * 0.53 - 64.)
            / (label.len().max(5) as f32 * 0.64))
            .clamp(48., 154.);
        let status = if !timed {
            "Untimed".into()
        } else if phase == Phase::Idle {
            "Ready".into()
        } else {
            format!("{phase:?}")
        };
        let timer = self
            .panel()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_color(rgb(muted)).child(format!(
                "{} of {}   /   {status}",
                self.index + 1,
                self.schedule.parts.len()
            )))
            .child(title(self.part().title.clone()).max_w_full().truncate())
            .child(
                div()
                    .font_family(display::mono())
                    .text_size(px(font))
                    .line_height(px(font * 1.22))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(color))
                    .id("countdown")
                    .role(Role::Timer)
                    .aria_label(format!("{} {status} {label}", self.part().title))
                    .child(label),
            )
            .child(
                row()
                    .child(
                        btn(cx, "− 1 min", |s, _, cx| {
                            s.timer.adjust(-60);
                            s.tick(cx)
                        })
                        .disabled(!timed),
                    )
                    .child(
                        btn(cx, "Set time", |s, w, cx| s.go(Page::Duration, w, cx))
                            .disabled(!timed),
                    )
                    .child(
                        btn(cx, "+ 1 min", |s, _, cx| {
                            s.timer.adjust(60);
                            s.tick(cx)
                        })
                        .disabled(!timed),
                    ),
            )
            .child(
                row()
                    .mt_3()
                    .child(
                        btn(cx, "Previous", |s, _, cx| {
                            s.choose(s.index.saturating_sub(1), cx)
                        })
                        .disabled(self.index == 0),
                    )
                    .child(
                        btn(
                            cx,
                            if self.timer.active() {
                                "Pause"
                            } else if self.timer.started() {
                                "Resume"
                            } else {
                                "Start"
                            },
                            |s, _, cx| {
                                s.timer.toggle(Instant::now());
                                s.tick(cx)
                            },
                        )
                        .primary()
                        .w(px(114.))
                        .h(px(48.))
                        .disabled(!timed),
                    )
                    .child(
                        btn(cx, "Next", |s, _, cx| s.choose(s.index + 1, cx))
                            .disabled(self.index + 1 == self.schedule.parts.len()),
                    ),
            )
            .child(btn(cx, "Reset", |s, _, cx| s.reset(cx)).ghost())
            .when(!self.part().notes.is_empty(), |d| {
                d.child(
                    div()
                        .text_color(rgb(muted))
                        .max_w_full()
                        .truncate()
                        .child(self.part().notes.clone()),
                )
            });
        let total = self.schedule.parts.iter().map(|p| p.seconds).sum::<u32>();
        let list = col()
            .id("parts")
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap_1()
            .children(self.schedule.parts.iter().enumerate().map(|(i, p)| {
                let current = i == self.index;
                row()
                    .id(("assignment", i))
                    .role(Role::Button)
                    .aria_label(format!("{} {}", p.title, time(p.seconds)))
                    .rounded_md()
                    .p_3()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(line)))
                    .when(current, |d| d.bg(rgb(selected)))
                    .on_click(cx.listener(move |s, _, _, cx| s.choose(i, cx)))
                    .child(div().text_color(rgb(muted)).w_5().child(
                        if self.done.contains(&p.id) && !current {
                            "✓".into()
                        } else {
                            format!("{:02}", i + 1)
                        },
                    ))
                    .child(
                        col()
                            .gap_0()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(p.title.clone()),
                            )
                            .when(!p.section.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_sm()
                                        .truncate()
                                        .text_color(rgb(muted))
                                        .child(p.section.clone()),
                                )
                            }),
                    )
                    .child(div().text_color(rgb(muted)).child(time(p.seconds)))
            }));
        let schedule = self
            .panel()
            .w(relative(0.4))
            .child(row().justify_between().child(title("Schedule")).child(btn(
                cx,
                "Edit",
                |s, w, cx| {
                    s.draft = Some(s.schedule.clone());
                    s.go(Page::Editor, w, cx)
                },
            )))
            .child(
                div()
                    .text_color(rgb(muted))
                    .truncate()
                    .child(self.schedule.source.clone()),
            )
            .child(list)
            .child(
                row()
                    .border_t_1()
                    .border_color(rgb(line))
                    .pt_3()
                    .justify_between()
                    .child("Total timed")
                    .child(digits(total.into())),
            );
        div()
            .flex()
            .gap_4()
            .flex_1()
            .min_h_0()
            .child(timer)
            .child(schedule)
    }
    fn displays(&self, cx: &Context<Self>) -> Div {
        let mut d = col()
            .child(title("Speaker display"))
            .child("Choose an extended display. Preview opens a normal window.")
            .child(btn(cx, "Windowed preview", |s, _, cx| s.show(None, cx)));
        for (i, display) in cx.displays().into_iter().enumerate() {
            let b = display.bounds();
            let Ok(uuid) = display.uuid() else { continue };
            let uuid = uuid.to_string();
            let label = format!(
                "Display {}   ·   {:.0} × {:.0}   ·   x {}  y {} {} {}",
                i + 1,
                f32::from(b.size.width),
                f32::from(b.size.height),
                f32::from(b.origin.x),
                f32::from(b.origin.y),
                if cx.primary_display().is_some_and(|p| p.id() == display.id()) {
                    "· Primary"
                } else {
                    ""
                },
                if self.config.display.as_ref() == Some(&uuid) {
                    "· Selected"
                } else {
                    ""
                }
            );
            d = d.child(
                row()
                    .child(btn(cx, format!("Show on {}", i + 1), move |s, _, cx| {
                        s.show(Some(uuid.clone()), cx)
                    }))
                    .child(label),
            )
        }
        d.child("Fullscreen covers that screen. Move the operator window to another display first.")
            .child(btn(cx, "Done", |s, _, _| s.page = Page::Timer))
    }
    fn show(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.config.display = id;
        self.config.visible = true;
        self.save();
        self.route(cx)
    }
}
impl Render for Operator {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [bg, _, _, ink, _, _] = self.palette();
        let mut root = col()
            .size_full()
            .bg(rgb(bg))
            .text_color(rgb(ink))
            .text_size(px(15.))
            .p_5()
            .gap_4();
        let home = self.page == Page::Timer;
        let mut header = row().child(title("StillTime")).child(div().flex_1());
        if home {
            header = header
                .child(btn(
                    cx,
                    format!(
                        "{:?}  ·  {}",
                        self.schedule.kind,
                        self.date().format("%a %d %b")
                    ),
                    |s, w, cx| s.go(Page::Meetings, w, cx),
                ))
                .child(btn(cx, "Display", |s, w, cx| s.go(Page::Display, w, cx)))
                .child(btn(cx, "Settings", |s, w, cx| s.go(Page::Settings, w, cx)))
        }
        header = header.child(btn(
            cx,
            if self.config.visible {
                "Hide speaker"
            } else {
                "Show speaker"
            },
            |s, _, cx| s.toggle_output(cx),
        ));
        root = root.child(header);
        if !self.message.is_empty() {
            root = root.child(
                row()
                    .child(div().flex_1().child(self.message.clone()))
                    .child(btn(cx, "Dismiss", |_, _, _| {})),
            )
        }
        if home {
            return root.child(self.home(w, cx));
        }
        let content = match self.page {
            Page::Display => self.displays(cx),
            Page::Meetings => self.meetings(cx),
            Page::Editor => self.editor(cx),
            _ => self.form(cx),
        };
        root.child(
            self.panel()
                .id(("content", self.fields.len()))
                .flex_1()
                .overflow_y_scroll()
                .child(content.flex_shrink_0()),
        )
    }
}
