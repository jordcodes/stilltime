use crate::{ClockPulse, Kind, Operator, Page, Tone, digits, display, tone};
use gpui::{prelude::*, *};
use std::time::Instant;
use stilltime::provider::{LocalFile, ScheduleProvider, duration};
mod editor;
mod forms;
pub(crate) use editor::{Editor, InlineEdit};
pub(crate) mod widgets;
use widgets::{Button, Palette, TextField, ThemeGlobal};

pub struct CountdownView {
    owner: WeakEntity<Operator>,
}

impl CountdownView {
    pub fn new(
        owner: WeakEntity<Operator>,
        clock: Entity<ClockPulse>,
        w: &Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let handle = w.window_handle();
        cx.new(|cx| {
            cx.observe(&clock, move |_, _, cx| {
                cx.notify();
                #[cfg(target_os = "macos")]
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, _| {
                        display::invalidate(window);
                    });
                });
                #[cfg(not(target_os = "macos"))]
                let _ = handle;
            })
            .detach();
            Self { owner }
        })
    }
}

impl Render for CountdownView {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        let op = owner.read(cx);
        let p = op.palette();
        let viewport = w.viewport_size();
        let layout = Layout::for_size(viewport);
        let small = !layout.toolbar();
        let stacked = viewport.width < px(650.);
        let can_list = !stacked || viewport.height >= px(480.);
        let list_visible = can_list && !op.collapsed;
        let width = f32::from(viewport.width);
        let height = f32::from(viewport.height);
        let rail_width = (width * 0.33).clamp(235., 430.);
        let available = if stacked || !list_visible {
            width
        } else {
            width - rail_width
        };
        let (phase, left) = op.timer.read(Instant::now());
        let part = op.part();
        let timed = part.seconds > 0;
        let warning = part.warning.unwrap_or(op.config.warning);
        let alert = tone(phase, left, warning, timed);
        let color = match alert {
            Tone::Overtime => p.overtime,
            Tone::Warning => p.warning,
            Tone::Normal => p.ink,
        };
        let label = if timed {
            SharedString::from(digits(left))
        } else {
            SharedString::new_static("—")
        };
        #[cfg(feature = "smoke")]
        eprintln!("operator {label}");
        let adjustments_visible = layout != Layout::Mini;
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
        let status = if timed { phase.label() } else { "Untimed" };
        let countdown = div()
            .font_family(display::digit_face())
            .font_features(display::tabular())
            .text_size(px(font))
            .line_height(px(font * 1.13))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(color))
            .id("countdown")
            .role(Role::Timer)
            .aria_label(format!("{} {status} {label}", part.title))
            .child(label);
        if small {
            row().w_full().justify_center().child(countdown)
        } else {
            let dot_color = if op.timer.active() {
                if alert == Tone::Normal {
                    p.accent
                } else {
                    color
                }
            } else {
                p.muted
            };
            col()
                .w_full()
                .items_center()
                .gap(px(if compact { 10. } else { 16. }))
                .child(
                    col()
                        .gap_1()
                        .items_center()
                        .max_w_full()
                        .child(
                            title(part.title.clone())
                                .text_size(px(23.))
                                .max_w_full()
                                .truncate(),
                        )
                        .child(
                            row()
                                .text_color(rgb(p.muted))
                                .text_sm()
                                .child(div().size(px(8.)).rounded_full().bg(rgb(dot_color)))
                                .child(status)
                                .child(div().h(px(14.)).w_px().bg(rgb(p.line)).mx_1())
                                .child(format!("{} of {}", op.index + 1, op.schedule.parts.len())),
                        ),
                )
                .child(countdown)
        }
    }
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
                .path("mark-ring.svg")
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

fn time(n: u32) -> SharedString {
    if n == 0 {
        SharedString::new_static("Untimed")
    } else {
        SharedString::from(digits(n.into()))
    }
}

impl Operator {
    pub(super) fn theme(&self, cx: &mut App) {
        cx.set_global(ThemeGlobal(self.config.dark));
        cx.refresh_windows();
    }
    fn palette(&self) -> Palette {
        Palette::for_mode(self.config.dark)
    }
    fn btn(
        &self,
        cx: &Context<Self>,
        label: impl Into<SharedString>,
        action: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + 'static,
    ) -> Button {
        let label = label.into();
        Button::new(label.clone(), self.palette())
            .label(label)
            .on_click(cx.listener(move |s, _, w, cx| {
                action(s, w, cx);
                cx.notify()
            }))
    }
    fn tool(
        &self,
        cx: &Context<Self>,
        name: &'static str,
        icon_path: &'static str,
        action: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + 'static,
    ) -> Button {
        Button::new(name, self.palette())
            .icon(icon_path)
            .tooltip(name)
            .ghost()
            .square(px(34.))
            .on_click(cx.listener(move |s, _, w, cx| {
                action(s, w, cx);
                cx.notify()
            }))
    }
    fn panel(&self) -> Div {
        let p = self.palette();
        col()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .rounded_xl()
            .p_5()
    }
    fn toggle_output(&mut self, cx: &mut Context<Self>) {
        self.config.visible = !self.config.visible;
        self.save();
        self.route(cx)
    }
    fn speaker_button(&self, cx: &Context<Self>, icon_only: bool) -> Button {
        let (label, icon_path) = if self.config.visible {
            ("Hide speaker", "icons/eye-off.svg")
        } else {
            ("Show speaker", "icons/eye.svg")
        };
        if icon_only {
            self.tool(cx, label, icon_path, |s, _, cx| s.toggle_output(cx))
        } else {
            self.btn(cx, label, |s, _, cx| s.toggle_output(cx))
                .icon(icon_path)
        }
    }
    fn pin_button(&self, cx: &Context<Self>) -> Button {
        self.tool(
            cx,
            if self.pinned {
                "Unpin window"
            } else {
                "Keep on top"
            },
            "icons/pin.svg",
            |s, w, _| {
                if display::pin(w, !s.pinned).is_some() {
                    s.pinned = !s.pinned;
                } else {
                    s.message = "Could not change the window level.".into();
                }
            },
        )
        .selected(self.pinned)
    }
    fn schedule_button(&self, cx: &Context<Self>) -> Button {
        self.tool(
            cx,
            if self.collapsed {
                "Show schedule"
            } else {
                "Hide schedule"
            },
            "icons/sidebar.svg",
            |s, _, cx| {
                s.schedule_menu = None;
                s.collapsed = !s.collapsed;
                if !s.collapsed {
                    s.scroll.scroll_to_item(s.index)
                }
                s.notify_clock(cx);
            },
        )
        .selected(!self.collapsed)
        .aria_expanded(!self.collapsed)
    }
    fn nav_button(
        &self,
        cx: &Context<Self>,
        label: &'static str,
        icon_path: &'static str,
        page: Page,
        icon_only: bool,
    ) -> Button {
        if icon_only {
            self.tool(cx, label, icon_path, move |s, w, cx| s.go(page, w, cx))
        } else {
            self.btn(cx, label, move |s, w, cx| s.go(page, w, cx))
                .ghost()
                .icon(icon_path)
        }
    }
    fn notice_bar(&self, cx: &Context<Self>, compact: bool) -> Div {
        let p = self.palette();
        row()
            .bg(rgb(p.bg))
            .border_b_1()
            .border_color(rgb(p.line))
            .when(compact, |d| d.px_2().py_1().text_xs())
            .when(!compact, |d| d.px_5().py_2())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.message.clone()),
            )
            .child(
                self.btn(cx, "Dismiss", |s, _, _| s.message.clear())
                    .ghost()
                    .when(compact, |b| b.h(px(24.)).compact_text()),
            )
    }
    fn home(&self, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let viewport = w.viewport_size();
        let layout = Layout::for_size(viewport);
        let small = !layout.toolbar();
        let stacked = viewport.width < px(650.);
        let can_list = !stacked || viewport.height >= px(480.);
        let list_visible = can_list && !self.collapsed;
        let width = f32::from(viewport.width);
        let height = f32::from(viewport.height);
        let rail_width = (width * 0.33).clamp(235., 430.);
        let available = if stacked || !list_visible {
            width
        } else {
            width - rail_width
        };
        let timer = self.render_timer_panel(
            p,
            layout,
            stacked,
            can_list,
            list_visible,
            available,
            height,
            cx,
        );
        if !list_visible {
            return timer;
        }
        let schedule = self.render_schedule_panel(p, layout, small, stacked, rail_width, cx);
        div()
            .flex()
            .when(stacked, |d| d.flex_col())
            .flex_1()
            .min_h_0()
            .child(timer)
            .child(schedule)
    }
    #[allow(clippy::too_many_arguments)]
    fn render_timer_panel(
        &self,
        p: Palette,
        layout: Layout,
        stacked: bool,
        can_list: bool,
        list_visible: bool,
        available: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let part = self.part();
        let timed = part.seconds > 0;
        let small = !layout.toolbar();
        let adjustments_visible = layout != Layout::Mini;
        let compact = height < 630.;
        let play = self
            .btn(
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
                "icons/pause.svg"
            } else {
                "icons/play.svg"
            })
            .disabled(!timed);
        let adjustments = row()
            .gap_0()
            .rounded_lg()
            .border_1()
            .border_color(rgb(p.line))
            .child(
                self.btn(cx, "− 1 min", |s, _, cx| {
                    s.timer.adjust(-60);
                    s.tick(cx)
                })
                .ghost()
                .disabled(!timed),
            )
            .child(div().w_px().h_4().bg(rgb(p.line)))
            .child(
                self.btn(cx, "Set time", |s, w, cx| s.go(Page::Duration, w, cx))
                    .ghost()
                    .disabled(!timed),
            )
            .child(div().w_px().h_4().bg(rgb(p.line)))
            .child(
                self.btn(cx, "+ 1 min", |s, _, cx| {
                    s.timer.adjust(60);
                    s.tick(cx)
                })
                .ghost()
                .disabled(!timed),
            );
        let at_end = self.index + 1 >= self.schedule.parts.len();
        if small {
            let header = row()
                .w_full()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(p.accent))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{}/{}", self.index + 1, self.schedule.parts.len())),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(part.title.clone()),
                )
                .when(can_list, |d| d.child(self.schedule_button(cx)))
                .child(self.pin_button(cx))
                .child(self.speaker_button(cx, true));
            let actions = row()
                .gap_1()
                .child(
                    self.tool(
                        cx,
                        "Previous assignment",
                        "icons/chevron-left.svg",
                        |s, _, cx| s.choose(s.index.saturating_sub(1), cx),
                    )
                    .disabled(self.index == 0),
                )
                .child(play.w(px(108.)).h(px(38.)))
                .child(self.tool(cx, "Reset", "icons/rotate-ccw.svg", |s, _, cx| s.reset(cx)))
                .child(
                    self.tool(
                        cx,
                        "Next assignment",
                        "icons/chevron-right.svg",
                        |s, _, cx| s.choose(s.index + 1, cx),
                    )
                    .disabled(at_end),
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
                        .w_full()
                        .max_h(px(196.))
                        .justify_center()
                        .child(self.countdown.clone()),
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
                .child(self.countdown.clone())
                .child(adjustments)
                .child(
                    row()
                        .mt_3()
                        .child(
                            self.btn(cx, "Previous", |s, _, cx| {
                                s.choose(s.index.saturating_sub(1), cx)
                            })
                            .ghost()
                            .icon("icons/chevron-left.svg")
                            .w(px(108.))
                            .disabled(self.index == 0),
                        )
                        .child(
                            play.w(px(if available < 460. { 126. } else { 148. }))
                                .h(px(48.)),
                        )
                        .child(
                            self.btn(cx, "Next", |s, _, cx| s.choose(s.index + 1, cx))
                                .ghost()
                                .trailing_icon("icons/chevron-right.svg")
                                .w(px(108.))
                                .disabled(at_end),
                        ),
                )
                .child(
                    self.btn(cx, "Reset", |s, _, cx| s.reset(cx))
                        .ghost()
                        .icon("icons/rotate-ccw.svg"),
                )
                .when(!part.notes.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(rgb(p.muted))
                            .max_w_full()
                            .truncate()
                            .child(part.notes.clone()),
                    )
                })
        }
    }
    fn render_schedule_panel(
        &self,
        p: Palette,
        layout: Layout,
        small: bool,
        stacked: bool,
        rail_width: f32,
        cx: &Context<Self>,
    ) -> Div {
        let total = self.sidebar_total(cx);
        let mut list = col()
            .id("parts")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap_1();
        for (i, part) in self.schedule.parts.iter().enumerate() {
            if let Some(edit) = &self.inline
                && edit.index == i
            {
                list = list.child(self.inline_row(edit, cx));
                continue;
            }
            let current = i == self.index;
            let accent = if current { p.accent } else { p.muted };
            let locked = current && self.timer.started();
            let number = Button::new(("select-part", i), p)
                .selected(current)
                .square(px(32.))
                .tooltip("Select assignment")
                .on_click(cx.listener(move |s, _, _, cx| s.choose(i, cx)));
            let number = if !current && self.done.contains(&part.id) {
                number.icon("icons/check.svg")
            } else {
                number.label(format!("{:02}", i + 1)).compact_text()
            };
            let title = div()
                .id(("edit-title", i))
                .role(Role::Button)
                .aria_label(format!("Edit title of {}", part.title))
                .min_w_0()
                .truncate()
                .cursor(CursorStyle::IBeam)
                .hover(move |d| d.underline())
                .font_weight(if current {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .on_click(cx.listener(move |s, _, w, cx| s.edit_in_place(i, false, w, cx)))
                .child(part.title.clone());
            let duration = div()
                .id(("edit-time", i))
                .text_color(rgb(accent))
                .font_features(display::tabular())
                .flex_shrink_0()
                .when(!locked, |d| {
                    d.role(Role::Button)
                        .aria_label(format!("Edit duration of {}", part.title))
                        .cursor(CursorStyle::IBeam)
                        .hover(|d| d.underline())
                        .on_click(cx.listener(move |s, _, w, cx| s.edit_in_place(i, true, w, cx)))
                })
                .child(time(part.seconds));
            list = list.child(
                row()
                    .gap_1()
                    .px_1()
                    .py_1()
                    .rounded_md()
                    .flex_shrink_0()
                    .when(layout != Layout::Full, |d| d.text_sm())
                    .when(current, |d| d.bg(rgb(p.selected)).text_color(rgb(p.accent)))
                    .child(number)
                    .child(col().gap_0().flex_1().min_w_0().child(title).when(
                        layout == Layout::Full && !part.section.is_empty(),
                        |d| {
                            d.child(
                                div()
                                    .text_sm()
                                    .truncate()
                                    .text_color(rgb(p.muted))
                                    .child(part.section.clone()),
                            )
                        },
                    ))
                    .child(duration.mr_1()),
            );
        }
        if let Some(edit) = &self.inline
            && edit.index == self.schedule.parts.len()
        {
            list = list.child(self.inline_row(edit, cx));
        }
        if self.inline.is_none() {
            list = list.child(
                row().flex_shrink_0().child(
                    self.btn(cx, "+ Add assignment", |s, w, cx| {
                        s.edit_in_place(s.schedule.parts.len(), false, w, cx)
                    })
                    .ghost()
                    .disabled(self.schedule.parts.len() >= stilltime::schedule::MAX_PARTS),
                ),
            );
        }
        let schedule = col()
            .bg(rgb(p.bg))
            .gap_2()
            .border_color(rgb(p.line))
            .when(stacked, |d| d.border_t_1().flex_1().min_h_0())
            .when(!stacked, |d| {
                d.border_l_1().w(px(rail_width)).flex_shrink_0()
            })
            .p(px(if layout == Layout::Full { 16. } else { 8. }));
        if small {
            schedule.child(list)
        } else {
            schedule
                .child(
                    row()
                        .justify_between()
                        .child(
                            title(format!("{} meeting", self.schedule.kind.label()))
                                .text_size(px(16.)),
                        )
                        .child(
                            self.btn(cx, "•••", |s, w, cx| {
                                if s.schedule_menu.take().is_none() {
                                    s.schedule_menu = Some(cx.new(|cx| {
                                        TextField::replaceable(
                                            format!("{} copy", s.schedule.kind.label()),
                                            w,
                                            cx,
                                        )
                                    }));
                                }
                            })
                            .ghost()
                            .selected(self.schedule_menu.is_some())
                            .aria_expanded(self.schedule_menu.is_some())
                            .tooltip("Manage schedule, reorder and save templates")
                            .disabled(self.inline.is_some()),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(p.muted))
                        .truncate()
                        .child(self.schedule.source.clone()),
                )
                .when_some(self.schedule_menu.clone(), |d, name| {
                    d.child(
                        col()
                            .gap_1()
                            .p_1()
                            .rounded_md()
                            .bg(rgb(p.surface))
                            .border_1()
                            .border_color(rgb(p.line))
                            .child(
                                self.btn(cx, "Manage assignments", |s, w, cx| {
                                    s.begin_edit(w, cx);
                                    s.go(Page::Editor, w, cx)
                                })
                                .ghost(),
                            )
                            .child(div().h_px().bg(rgb(p.line)))
                            .child(
                                div()
                                    .text_sm()
                                    .px_1()
                                    .text_color(rgb(p.muted))
                                    .child("Template name"),
                            )
                            .child(name)
                            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                                match event.keystroke.key.as_str() {
                                    "enter" if !event.is_held => s.save_template(cx),
                                    "escape" => s.schedule_menu = None,
                                    _ => return,
                                }
                                cx.stop_propagation();
                                cx.notify();
                            }))
                            .child(
                                self.btn(cx, "Save as template", |s, _, cx| s.save_template(cx))
                                    .ghost(),
                            )
                            .child(div().h_px().bg(rgb(p.line)))
                            .child(
                                self.btn(cx, "Restore original…", |s, _, _| {
                                    s.message.clear();
                                    s.set_page(Page::Restore)
                                })
                                .ghost()
                                .disabled(self.timer.started()),
                            ),
                    )
                })
                .child(list.mt_2())
                .child(
                    row()
                        .border_t_1()
                        .border_color(rgb(p.line))
                        .pt_3()
                        .justify_between()
                        .text_color(rgb(p.muted))
                        .font_weight(FontWeight::MEDIUM)
                        .child("Total timed")
                        .child(total),
                )
        }
    }
    fn displays(&self, cx: &Context<Self>) -> Div {
        let mut d = col()
            .items_start()
            .child(title("Speaker display"))
            .child("Choose an extended display. Preview opens a normal window.")
            .child(self.btn(cx, "Windowed preview", |s, _, cx| s.show(None, cx)));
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
                    .child(self.btn(cx, format!("Show on {}", i + 1), move |s, _, cx| {
                        s.show(Some(uuid.clone()), cx)
                    }))
                    .child(label),
            )
        }
        d.child("Fullscreen covers that screen. Move the operator window to another display first.")
            .child(self.btn(cx, "Done", |s, _, _| s.set_page(Page::Timer)))
    }
    fn show(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.message.clear();
        self.config.display = id;
        self.config.visible = true;
        self.save();
        self.route(cx)
    }
}
impl Render for Operator {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let mut root = col()
            .size_full()
            .bg(rgb(p.surface))
            .text_color(rgb(p.ink))
            .text_size(px(15.))
            .gap_0();
        let home = self.page == Page::Timer;
        let layout = Layout::for_size(w.viewport_size());
        if self.page == Page::Editor {
            if !self.message.is_empty() {
                root = root.child(self.notice_bar(cx, true));
            }
            return root.child(self.editor(w, cx));
        }
        if self.page == Page::Duration
            && let Some(field) = self.fields.first()
        {
            return root.child(
                div()
                    .id("duration")
                    .px_2()
                    .when(layout.toolbar(), |d| d.pt_12())
                    .bg(rgb(p.bg))
                    .on_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
                        match event.keystroke.key.as_str() {
                            "enter" if !event.is_held => {
                                if let Err(e) = s.apply(w, cx) {
                                    s.message = e;
                                }
                            }
                            "escape" => {
                                s.message.clear();
                                s.set_page(Page::Timer);
                            }
                            _ => return,
                        }
                        cx.notify();
                    }))
                    .flex_1()
                    .overflow_y_scroll()
                    .child(
                        self.panel()
                            .max_w(px(460.))
                            .my_2()
                            .mx_auto()
                            .p_3()
                            .gap_2()
                            .child(title("Set time").text_size(px(16.)))
                            .child(div().text_sm().child("Minutes or m:ss · e.g. 5 or 5:30"))
                            .when(layout.toolbar(), |d| {
                                d.child("Resets this countdown only. Reset restores the schedule.")
                            })
                            .child(field.clone())
                            .when(!self.message.is_empty(), |d| d.child(self.message.clone()))
                            .child(self.form_actions(cx)),
                    ),
            );
        }
        if !layout.toolbar() && matches!(self.page, Page::Part(_) | Page::Restore) {
            return root.child(
                div()
                    .id("compact-details")
                    .overflow_y_scroll()
                    .flex_1()
                    .p_2()
                    .when(!self.message.is_empty(), |el| {
                        el.child(self.message.clone())
                    })
                    .child(self.form(cx)),
            );
        }
        if home && !layout.toolbar() {
            if !self.message.is_empty() {
                root = root.child(self.notice_bar(cx, true));
            }
            return root.child(self.home(w, cx));
        }
        let mut header = row()
            .bg(rgb(p.surface))
            .h(px(if layout == Layout::Split { 56. } else { 68. }))
            .flex_shrink_0()
            .px_5()
            .border_b_1()
            .border_color(rgb(p.line))
            .child(brand());
        if home {
            let icon_only = layout == Layout::Split;
            header = header
                .child(div().h_6().w_px().mx_2().bg(rgb(p.line)))
                .child(
                    self.btn(
                        cx,
                        format!(
                            "{}  ·  {}",
                            self.schedule.kind.label(),
                            self.date().strftime("%a %d %b")
                        ),
                        |s, w, cx| s.go(Page::Meetings, w, cx),
                    )
                    .ghost()
                    .icon("icons/calendar.svg")
                    .disabled(self.inline.is_some()),
                )
                .child(div().flex_1())
                .child(self.schedule_button(cx))
                .child(self.pin_button(cx))
                .child(self.nav_button(
                    cx,
                    "Display",
                    "icons/monitor.svg",
                    Page::Display,
                    icon_only,
                ))
                .child(self.nav_button(
                    cx,
                    "Settings",
                    "icons/settings.svg",
                    Page::Settings,
                    icon_only,
                ))
        } else {
            header = header.child(div().flex_1());
        }
        header = header.child(self.speaker_button(cx, home && layout == Layout::Split));
        root = root.child(header);
        if !self.message.is_empty() {
            root = root.child(self.notice_bar(cx, false));
        }
        if home {
            return root.child(self.home(w, cx));
        }
        let content = match self.page {
            Page::Display => self.displays(cx),
            Page::Meetings => self.meetings(cx),

            _ => self.form(cx),
        };
        root.bg(rgb(p.bg)).child(
            self.panel()
                .when(layout == Layout::Split, |d| d.m_2().p_3())
                .when(layout != Layout::Split, |d| d.m_5())
                .id(("content", self.page.scroll_key()))
                .flex_1()
                .overflow_scroll()
                .child(content.min_w(px(600.)).flex_shrink_0()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, px, size};
    use stilltime::schedule::Schedule;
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
