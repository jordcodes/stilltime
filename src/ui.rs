use super::*;
use gpui_component::{
    Disableable, Icon, Selectable,
    button::{Button, ButtonVariants},
    input::Input,
};
use stilltime::provider::{LocalFile, ScheduleProvider, duration};
mod forms;

macro_rules! symbol {
    ($name:literal) => {
        Icon::empty().data(include_bytes!(concat!("../assets/icons/", $name, ".svg")))
    };
}

fn brand() -> Div {
    // Use the same geometry as the application icon without waiting for an
    // asynchronous image decode before the first countdown frame.
    let mark = div()
        .relative()
        .size(px(30.))
        .rounded(px(7.))
        .bg(rgb(0x0d2e36))
        .child(
            svg()
                .data(include_bytes!("../assets/mark-ring.svg"))
                .size_full()
                .text_color(rgb(0x5ce3bd)),
        )
        .children([11.5, 16.5].map(|x| {
            div()
                .absolute()
                .top(px(11.5))
                .left(px(x))
                .w(px(2.5))
                .h(px(8.))
                .rounded_full()
                .bg(white())
        }))
        .child(
            div()
                .absolute()
                .top(px(6.5))
                .left(px(20.5))
                .size(px(3.))
                .rounded_full()
                .bg(rgb(0xffba4a)),
        );
    row()
        .child(mark)
        .child(title("StillTime").text_size(px(18.)))
}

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
fn tool(
    cx: &Context<Operator>,
    name: &'static str,
    icon: Icon,
    action: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + 'static,
) -> Button {
    Button::new(name)
        .icon(icon)
        .tooltip(name)
        .ghost()
        .size(px(34.))
        .on_click(cx.listener(move |s, _, w, cx| {
            s.message.clear();
            action(s, w, cx);
            cx.notify()
        }))
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Layout {
    Mini,
    Compact,
    Split,
    Full,
}
impl Layout {
    fn for_size(size: Size<Pixels>) -> Self {
        if size.width >= px(900.) && size.height >= px(580.) {
            Self::Full
        } else if size.width >= px(650.) && size.height >= px(540.) {
            Self::Split
        } else if size.height >= px(256.) {
            Self::Compact
        } else {
            Self::Mini
        }
    }
    fn toolbar(self) -> bool {
        matches!(self, Self::Full | Self::Split)
    }
}

fn btn(
    cx: &Context<Operator>,
    label: impl Into<SharedString>,
    action: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + 'static,
) -> Button {
    let label = label.into();
    Button::new(label.clone())
        .label(label)
        .h(px(36.))
        .rounded(px(7.))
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
    pub(super) fn theme(&self, cx: &mut App) {
        let dark = self.config.dark;
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        let [_, surface, line, ink, _, selected] = self.palette();
        Theme::update(cx, |theme| {
            let c = &mut theme.colors;
            c.primary = rgb(self.accent()).into();
            c.primary_hover = rgb(if dark { 0x92e4cf } else { 0x07594f }).into();
            c.primary_active = rgb(if dark { 0x55bea7 } else { 0x06463e }).into();
            c.primary_foreground = rgb(if dark { 0x102b28 } else { 0xffffff }).into();
            c.button_primary = c.primary;
            c.button_primary_hover = c.primary_hover;
            c.button_primary_active = c.primary_active;
            c.button_primary_foreground = c.primary_foreground;
            c.ring = c.primary;
            c.background = rgb(surface).into();
            c.foreground = rgb(ink).into();
            c.border = rgb(line).into();
            c.accent = rgb(selected).into();
            c.accent_foreground = rgb(ink).into();
        });
    }
    fn accent(&self) -> u32 {
        if self.config.dark { 0x76dac2 } else { 0x086b5e }
    }
    fn palette(&self) -> [u32; 6] {
        if self.config.dark {
            [0x1d2327, 0x161b1e, 0x354147, 0xf1f5f5, 0xaebbc0, 0x18443d]
        } else {
            [0xf6f8f9, 0xffffff, 0xdce3e6, 0x17272d, 0x52636c, 0xd9f1ea]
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
    fn speaker_button(&self, cx: &Context<Self>, icon_only: bool) -> Button {
        let (label, icon) = if self.config.visible {
            ("Hide speaker", symbol!("eye-off"))
        } else {
            ("Show speaker", symbol!("eye"))
        };
        if icon_only {
            tool(cx, label, icon, |s, _, cx| s.toggle_output(cx))
        } else {
            btn(cx, label, |s, _, cx| s.toggle_output(cx)).icon(icon)
        }
    }
    fn pin_button(&self, cx: &Context<Self>) -> Button {
        tool(
            cx,
            if self.pinned {
                "Unpin window"
            } else {
                "Keep on top"
            },
            symbol!("pin"),
            |s, w, _| {
                if display::pin(w, !s.pinned).is_some() {
                    s.pinned = !s.pinned;
                } else {
                    s.message = "Could not change the window level.".into();
                }
            },
        )
        .selected(self.pinned)
        .toggled(self.pinned)
    }
    fn schedule_button(&self, cx: &Context<Self>) -> Button {
        tool(
            cx,
            if self.collapsed {
                "Show schedule"
            } else {
                "Hide schedule"
            },
            symbol!("sidebar"),
            |s, _, _| {
                s.collapsed = !s.collapsed;
                if !s.collapsed {
                    s.scroll.scroll_to_item(s.index)
                }
            },
        )
        .selected(!self.collapsed)
        .aria_expanded(!self.collapsed)
    }
    fn home(&self, w: &Window, cx: &Context<Self>) -> Div {
        let [rail, _, line, ink, muted, selected] = self.palette();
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
        let viewport = w.viewport_size();
        let layout = Layout::for_size(viewport);
        let small = !layout.toolbar();
        let stacked = viewport.width < px(650.);
        let can_list = !stacked || viewport.height >= px(480.);
        let list_visible = can_list && !self.collapsed;
        let adjustments_visible = layout != Layout::Mini;
        let width = f32::from(viewport.width);
        let height = f32::from(viewport.height);
        let rail_width = (width * 0.33).clamp(235., 430.);
        let available = if stacked || !list_visible {
            width
        } else {
            width - rail_width
        };
        let compact = height < 630.;
        let font = if small {
            let controls = if adjustments_visible { 148. } else { 102. };
            ((available - 24.) / (label.len().max(5) as f32 * 0.61))
                .min((height - controls) / 1.13)
                .clamp(24., 124.)
        } else {
            ((available - 56.) / (label.len().max(5) as f32 * 0.62))
                .clamp(48., if compact { 116. } else { 166. })
        };
        let status = if !timed {
            "Untimed".into()
        } else if phase == Phase::Idle {
            "Ready".into()
        } else {
            format!("{phase:?}")
        };
        let countdown = div()
            .font_family(display::digit_face())
            .font_features(display::tabular())
            .text_size(px(font))
            .line_height(px(font * 1.13))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(color))
            .id("countdown")
            .role(Role::Timer)
            .aria_label(format!("{} {status} {label}", self.part().title))
            .child(label);
        let play = btn(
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
        .icon(if self.timer.active() {
            symbol!("pause")
        } else {
            symbol!("play")
        })
        .disabled(!timed);
        let adjustments = row()
            .gap_0()
            .rounded_lg()
            .border_1()
            .border_color(rgb(line))
            .child(
                btn(cx, "− 1 min", |s, _, cx| {
                    s.timer.adjust(-60);
                    s.tick(cx)
                })
                .ghost()
                .disabled(!timed),
            )
            .child(div().w_px().h_4().bg(rgb(line)))
            .child(
                btn(cx, "Set time", |s, w, cx| s.go(Page::Duration, w, cx))
                    .ghost()
                    .disabled(!timed),
            )
            .child(div().w_px().h_4().bg(rgb(line)))
            .child(
                btn(cx, "+ 1 min", |s, _, cx| {
                    s.timer.adjust(60);
                    s.tick(cx)
                })
                .ghost()
                .disabled(!timed),
            );
        let timer = if small {
            let header = row()
                .w_full()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(self.accent()))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{}/{}", self.index + 1, self.schedule.parts.len())),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(self.part().title.clone()),
                )
                .when(can_list, |d| d.child(self.schedule_button(cx)))
                .child(self.pin_button(cx))
                .child(self.speaker_button(cx, true));
            let actions = row()
                .gap_1()
                .child(
                    tool(
                        cx,
                        "Previous assignment",
                        symbol!("chevron-left"),
                        |s, _, cx| s.choose(s.index.saturating_sub(1), cx),
                    )
                    .disabled(self.index == 0),
                )
                .child(play.w(px(108.)).h(px(38.)))
                .child(tool(cx, "Reset", symbol!("rotate-ccw"), |s, _, cx| {
                    s.reset(cx)
                }))
                .child(
                    tool(
                        cx,
                        "Next assignment",
                        symbol!("chevron-right"),
                        |s, _, cx| s.choose(s.index + 1, cx),
                    )
                    .disabled(self.index + 1 == self.schedule.parts.len()),
                );
            col()
                .items_center()
                .justify_center()
                .px_2()
                .pt_1()
                .pb_2()
                .gap_1()
                .when(stacked && list_visible, |d| d.h(px(310.)).flex_shrink_0())
                .when(!stacked || !list_visible, |d| d.flex_1().min_w_0())
                .child(header)
                .child(
                    row()
                        .flex_1()
                        .max_h(px(196.))
                        .justify_center()
                        .child(countdown),
                )
                .when(adjustments_visible, |d| d.child(adjustments))
                .child(actions)
        } else {
            col()
                .flex_1()
                .min_w_0()
                .px_5()
                .items_center()
                .justify_center()
                .gap(px(if compact { 10. } else { 16. }))
                .child(
                    col()
                        .gap_1()
                        .items_center()
                        .max_w_full()
                        .child(
                            title(self.part().title.clone())
                                .text_size(px(23.))
                                .max_w_full()
                                .truncate(),
                        )
                        .child(
                            row()
                                .text_color(rgb(muted))
                                .text_sm()
                                .child(div().size(px(8.)).rounded_full().bg(rgb(
                                    if self.timer.active() {
                                        if left <= warning as i64 {
                                            color
                                        } else {
                                            self.accent()
                                        }
                                    } else {
                                        muted
                                    },
                                )))
                                .child(status.clone())
                                .child(div().h(px(14.)).w_px().bg(rgb(line)).mx_1())
                                .child(format!(
                                    "{} of {}",
                                    self.index + 1,
                                    self.schedule.parts.len()
                                )),
                        ),
                )
                .child(countdown)
                .child(adjustments)
                .child(
                    row()
                        .mt_3()
                        .child(
                            btn(cx, "Previous", |s, _, cx| {
                                s.choose(s.index.saturating_sub(1), cx)
                            })
                            .ghost()
                            .icon(symbol!("chevron-left"))
                            .w(px(108.))
                            .disabled(self.index == 0),
                        )
                        .child(
                            play.w(px(if available < 460. { 126. } else { 148. }))
                                .h(px(48.)),
                        )
                        .child(
                            btn(cx, "Next", |s, _, cx| s.choose(s.index + 1, cx))
                                .ghost()
                                .w(px(108.))
                                .child(symbol!("chevron-right"))
                                .disabled(self.index + 1 == self.schedule.parts.len()),
                        ),
                )
                .child(
                    btn(cx, "Reset", |s, _, cx| s.reset(cx))
                        .ghost()
                        .icon(symbol!("rotate-ccw")),
                )
                .when(!self.part().notes.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(rgb(muted))
                            .max_w_full()
                            .truncate()
                            .child(self.part().notes.clone()),
                    )
                })
        };
        if !list_visible {
            return timer;
        }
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
                    .when(layout == Layout::Full, |d| d.p_3())
                    .when(layout != Layout::Full, |d| d.p_2().text_sm().gap_1())
                    .flex_shrink_0()
                    .cursor_pointer()
                    .when(!current, |d| d.hover(|d| d.bg(rgb(line))))
                    .when(current, |d| {
                        d.bg(rgb(selected)).text_color(rgb(self.accent()))
                    })
                    .on_click(cx.listener(move |s, _, _, cx| s.choose(i, cx)))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(if current { self.accent() } else { muted }))
                            .w_5()
                            .child(if self.done.contains(&p.id) && !current {
                                symbol!("check").into_any_element()
                            } else {
                                div().child(format!("{:02}", i + 1)).into_any_element()
                            }),
                    )
                    .child(
                        col()
                            .gap_0()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(if current {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .child(p.title.clone()),
                            )
                            .when(layout == Layout::Full && !p.section.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_sm()
                                        .truncate()
                                        .text_color(rgb(muted))
                                        .child(p.section.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_color(rgb(if current { self.accent() } else { muted }))
                            .font_features(display::tabular())
                            .child(time(p.seconds)),
                    )
            }));
        let schedule = col()
            .bg(rgb(rail))
            .gap_2()
            .border_color(rgb(line))
            .when(stacked, |d| d.border_t_1().flex_1().min_h_0())
            .when(!stacked, |d| {
                d.border_l_1().w(px(rail_width)).flex_shrink_0()
            })
            .p(px(if layout == Layout::Full { 16. } else { 8. }));
        let schedule = if small {
            schedule.child(list)
        } else {
            schedule
                .child(
                    row()
                        .justify_between()
                        .child(
                            title(format!("{:?} meeting", self.schedule.kind)).text_size(px(16.)),
                        )
                        .child(
                            btn(cx, "Edit", |s, w, cx| {
                                s.draft = Some(s.schedule.clone());
                                s.go(Page::Editor, w, cx)
                            })
                            .ghost()
                            .icon(symbol!("pencil")),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(muted))
                        .truncate()
                        .child(self.schedule.source.clone()),
                )
                .child(list.mt_2())
                .child(
                    row()
                        .border_t_1()
                        .border_color(rgb(line))
                        .pt_3()
                        .justify_between()
                        .text_color(rgb(muted))
                        .font_weight(FontWeight::MEDIUM)
                        .child("Total timed")
                        .child(digits(total.into())),
                )
        };
        div()
            .flex()
            .when(stacked, |d| d.flex_col())
            .flex_1()
            .min_h_0()
            .child(timer)
            .child(schedule)
    }
    fn displays(&self, cx: &Context<Self>) -> Div {
        let mut d = col()
            .items_start()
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
        let [bg, surface, line, ink, _, _] = self.palette();
        let mut root = col()
            .size_full()
            .bg(rgb(surface))
            .text_color(rgb(ink))
            .text_size(px(15.))
            .gap_0();
        let home = self.page == Page::Timer;
        let layout = Layout::for_size(w.viewport_size());
        if self.page == Page::Duration && !layout.toolbar() {
            return root.child(
                div()
                    .id("mini-duration")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(
                        col()
                            .p_3()
                            .child(title("Set time (mm:ss)").text_size(px(16.)))
                            .child(Input::new(&self.fields[0]))
                            .when(!self.message.is_empty(), |d| d.child(self.message.clone()))
                            .child(self.form_actions(cx)),
                    ),
            );
        }
        if home && !layout.toolbar() {
            let timer = self.home(w, cx);
            if self.message.is_empty() {
                return root.child(timer);
            }
            return root.child(
                div().id("mini-message").flex_1().overflow_y_scroll().child(
                    col()
                        .p_3()
                        .child(self.message.clone())
                        .child(btn(cx, "Dismiss", |_, _, _| {})),
                ),
            );
        }
        let mut header = row()
            .bg(rgb(surface))
            .h(px(if layout == Layout::Split { 56. } else { 68. }))
            .flex_shrink_0()
            .px_5()
            .border_b_1()
            .border_color(rgb(line))
            .child(brand());
        if home {
            header = header
                .child(div().h_6().w_px().mx_2().bg(rgb(line)))
                .child(
                    btn(
                        cx,
                        format!(
                            "{:?}  ·  {}",
                            self.schedule.kind,
                            self.date().format("%a %d %b")
                        ),
                        |s, w, cx| s.go(Page::Meetings, w, cx),
                    )
                    .ghost()
                    .icon(symbol!("calendar")),
                )
                .child(div().flex_1())
                .child(self.schedule_button(cx))
                .child(self.pin_button(cx))
                .when(layout == Layout::Split, |d| {
                    d.child(tool(cx, "Display", symbol!("monitor"), |s, w, cx| {
                        s.go(Page::Display, w, cx)
                    }))
                    .child(tool(
                        cx,
                        "Settings",
                        symbol!("settings"),
                        |s, w, cx| s.go(Page::Settings, w, cx),
                    ))
                })
                .when(layout == Layout::Full, |d| {
                    d.child(
                        btn(cx, "Display", |s, w, cx| s.go(Page::Display, w, cx))
                            .ghost()
                            .icon(symbol!("monitor")),
                    )
                    .child(
                        btn(cx, "Settings", |s, w, cx| s.go(Page::Settings, w, cx))
                            .ghost()
                            .icon(symbol!("settings")),
                    )
                })
        } else {
            header = header.child(div().flex_1());
        }
        header = header.child(self.speaker_button(cx, home && layout == Layout::Split));
        root = root.child(header);
        if !self.message.is_empty() {
            root = root.child(
                row()
                    .px_5()
                    .py_2()
                    .bg(rgb(bg))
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
        root.bg(rgb(bg)).child(
            self.panel()
                .when(layout == Layout::Split, |d| d.m_2().p_3())
                .when(layout != Layout::Split, |d| d.m_5())
                .id(("content", self.fields.len()))
                .flex_1()
                .overflow_scroll()
                .child(content.min_w(px(600.)).flex_shrink_0()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, Schedule, px, size};
    #[test]
    fn operator_breakpoints() {
        use Layout::*;
        for (width, height, expected) in [
            (260., 200., Mini),
            (260., 256., Compact),
            (400., 850., Compact),
            (650., 540., Split),
            (756., 852., Split),
            (900., 580., Full),
            (1050., 240., Mini),
        ] {
            assert_eq!(Layout::for_size(size(px(width), px(height))), expected);
        }
    }
    #[test]
    fn practice_has_timed_and_untimed_items() {
        let schedule: Schedule =
            serde_json::from_str(include_str!("../docs/practice.json")).unwrap();
        schedule.validate().unwrap();
        assert_eq!(schedule.parts.len(), 14);
        assert!(schedule.parts.iter().any(|p| p.seconds == 0));
        assert!(schedule.parts.iter().any(|p| p.seconds > 0));
    }
}
