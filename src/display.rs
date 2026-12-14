use crate::{Operator, Tone, digits, tone};
use gpui::{prelude::*, *};
use std::{
    rc::Rc,
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

pub const MIN_WIDTH: i32 = 260;
pub const MIN_HEIGHT: i32 = 200;

static TABULAR: LazyLock<FontFeatures> =
    LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

pub fn tabular() -> FontFeatures {
    TABULAR.clone()
}

pub fn digit_face() -> &'static str {
    if cfg!(windows) {
        "Segoe UI"
    } else {
        "Helvetica Neue"
    }
}

pub fn find_by_uuid(target: &str, cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    let parsed = uuid::Uuid::parse_str(target).ok()?;
    let mut matches = cx
        .displays()
        .into_iter()
        .filter(|d| d.uuid().is_ok_and(|u| u == parsed));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn bounds_within(window: Bounds<Pixels>, screen: Bounds<Pixels>) -> bool {
    let w_end = window.bottom_right();
    let s_end = screen.bottom_right();
    window.origin.x >= screen.origin.x
        && window.origin.y >= screen.origin.y
        && w_end.x <= s_end.x
        && w_end.y <= s_end.y
}

pub fn operator_bounds(
    saved: Option<[i32; 4]>,
    monitor: Option<DisplayId>,
    cx: &App,
) -> Bounds<Pixels> {
    if let Some([x, y, width, height]) = saved {
        let b = Bounds::new(
            point(px(x as f32), px(y as f32)),
            size(px(width as f32), px(height as f32)),
        );
        if width >= MIN_WIDTH
            && height >= MIN_HEIGHT
            && cx
                .displays()
                .iter()
                .filter(|d| monitor.is_none() || Some(d.id()) == monitor)
                .any(|d| bounds_within(b, d.bounds()))
        {
            return b;
        }
    }
    Bounds::centered(monitor, size(px(1040.), px(690.)), cx)
}

#[derive(Clone, PartialEq, Eq)]
struct SpeakerSnapshot {
    label: SharedString,
    tint: u32,
    bg: u32,
}

impl Operator {
    fn speaker_snapshot(&self, now: Instant) -> SpeakerSnapshot {
        let [fg, bg, warn, over] = self.config.colors;
        let part = self.part();
        let timed = part.seconds > 0;
        let (phase, left) = self.timer.read(now);
        let threshold = part.warning.unwrap_or(self.config.warning);
        let tint = match tone(phase, left, threshold, timed) {
            Tone::Overtime => over,
            Tone::Warning => warn,
            Tone::Normal => fg,
        };
        let label = if timed {
            SharedString::from(digits(left))
        } else {
            SharedString::new_static("")
        };
        SpeakerSnapshot { label, tint, bg }
    }
}

pub struct Speaker {
    owner: Entity<Operator>,
    shown: SpeakerSnapshot,
    last_move: Instant,
    hide: Option<Task<()>>,
}
impl Speaker {
    fn hide_later(&mut self, w: &Window, cx: &mut Context<Self>) {
        self.last_move = Instant::now();
        if self.hide.is_some() {
            return;
        }
        self.hide = Some(cx.spawn_in(w, async move |this, cx| {
            loop {
                let remaining = this
                    .read_with(cx, |s, _| {
                        Duration::from_secs(2).saturating_sub(s.last_move.elapsed())
                    })
                    .unwrap_or(Duration::ZERO);
                if remaining.is_zero() {
                    break;
                }
                cx.background_executor().timer(remaining).await;
            }
            let _ = this.update_in(cx, |s, w, cx| {
                s.hide = None;
                if w.is_window_hovered() {
                    s.owner.read(cx).platform.hide_cursor_until_mouse_moves()
                }
            });
        }));
    }
}
impl Render for Speaker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.owner.read(cx).speaker_snapshot(Instant::now());
        self.shown = snapshot.clone();
        let viewport = w.viewport_size();
        #[cfg(feature = "smoke")]
        eprintln!("speaker {}", snapshot.label);
        let font = (f32::from(viewport.width) / (snapshot.label.len().max(5) as f32 * 0.65))
            .min(f32::from(viewport.height) * 0.73);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(snapshot.bg))
            .text_color(rgb(snapshot.tint))
            .font_family(digit_face())
            .font_features(tabular())
            .font_weight(FontWeight::BOLD)
            .text_size(px(font))
            .line_height(px(font * 1.18))
            .id("speaker-clock")
            .role(Role::Timer)
            .aria_label(snapshot.label.clone())
            .child(snapshot.label)
            .on_mouse_move(cx.listener(|s, _, w, cx| s.hide_later(w, cx)))
    }
}

impl Operator {
    pub fn sync_output_for_operator_move(&mut self, cx: &mut Context<Self>) {
        if !self.config.visible {
            return;
        }
        let Some(uuid) = self.config.display.as_deref() else {
            return;
        };
        let target_id = find_by_uuid(uuid, cx).map(|d| d.id());
        if self.output.is_none() || target_id == self.operator_display {
            self.route(cx);
        }
    }

    pub fn sync_output_for_display_change(&mut self, cx: &mut Context<Self>) {
        if !self.config.visible {
            return;
        }
        if let Some(handle) = self.output {
            let Some(uuid) = self.config.display.as_deref() else {
                // Windowed preview stays valid across unrelated display events.
                return;
            };
            let target_id = find_by_uuid(uuid, cx).map(|d| d.id());
            let still_valid = target_id.is_some()
                && target_id != self.operator_display
                && self.operator_display.is_some()
                && handle
                    .update(cx, |_, w, cx| w.display(cx).map(|d| d.id()) == target_id)
                    .unwrap_or(false);
            if still_valid {
                return;
            }
        }
        self.route(cx);
    }

    pub fn route(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        if let Some(h) = self.output.take() {
            let _ = h.update(cx, |_, w, _| w.remove_window());
        }
        cx.notify();
        if !self.config.visible {
            return;
        }
        let selected = self.config.display.clone();
        let target = selected.as_deref().and_then(|uuid| find_by_uuid(uuid, cx));
        if selected.is_some() && target.is_none() {
            self.message =
                "Speaker display unavailable. Reconnect it or choose another display.".into();
            return;
        }
        let id = target.as_ref().map(|d| d.id());
        if id.is_some() && (id == self.operator_display || self.operator_display.is_none()) {
            self.message =
                "Move StillTime to another monitor before using this one fullscreen.".into();
            return;
        }
        let owner = cx.entity();
        let clock = self.clock.clone();
        let bounds = WindowBounds::centered(id, size(px(600.), px(320.)), cx);
        let task = cx.open_window(
            WindowOptions {
                focus: false,
                window_bounds: Some(bounds),
                display_id: id,
                ..Default::default()
            },
            move |w, cx| {
                w.set_window_title("StillTime · Speaker");
                let speaker_window = w.window_handle();
                cx.new(|cx| {
                    let shown = owner.read(cx).speaker_snapshot(Instant::now());
                    let owner_for_obs = owner.clone();
                    cx.observe(&clock, move |speaker: &mut Speaker, _, cx| {
                        let next = owner_for_obs.read(cx).speaker_snapshot(Instant::now());
                        if next != speaker.shown {
                            speaker.shown = next;
                            cx.notify();
                            #[cfg(target_os = "macos")]
                            cx.defer(move |cx| {
                                let _ = speaker_window.update(cx, |_, window, _| {
                                    invalidate(window);
                                });
                            });
                            #[cfg(not(target_os = "macos"))]
                            let _ = speaker_window;
                        }
                    })
                    .detach();
                    let mut s = Speaker {
                        owner,
                        shown,
                        last_move: Instant::now(),
                        hide: None,
                    };
                    s.hide_later(w, cx);
                    s
                })
            },
        );
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(h) => {
                        let placed = h
                            .update(cx, |_, w, cx| {
                                if s.generation != generation
                                    || (id.is_some() && w.display(cx).map(|d| d.id()) != id)
                                {
                                    w.remove_window();
                                    return false;
                                }
                                if id.is_some() {
                                    #[cfg(target_os = "macos")]
                                    w.toggle_simple_fullscreen();
                                    #[cfg(windows)]
                                    w.toggle_fullscreen();
                                }
                                true
                            })
                            .unwrap_or(false);
                        if placed {
                            if s.message.starts_with("Speaker display unavailable")
                                || s.message.starts_with("Move StillTime")
                            {
                                s.message.clear()
                            }
                            s.output = Some(h)
                        } else if s.generation == generation {
                            s.message =
                                "Display placement changed. Select the speaker display again."
                                    .into()
                        }
                    }
                    Err(e) => {
                        s.message = format!("Could not open speaker window: {e}");
                        s.store.log(&s.message)
                    }
                }
                cx.notify();
            });
        })
        .detach()
    }
}

#[cfg(target_os = "macos")]
pub fn invalidate(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::AppKit(mac) = handle.as_raw()
    {
        // SAFETY: The borrowed GPUI window holds its NSView alive for this
        // synchronous call on the AppKit main thread. No pointer escapes.
        let view = unsafe { mac.ns_view.cast::<objc2_app_kit::NSView>().as_ref() };
        view.setNeedsDisplay(true);
    }
}

/// Change only the operator's stacking level, without activating or moving it.
pub fn pin(window: &Window, enabled: bool) -> Option<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    #[cfg(target_os = "macos")]
    if let RawWindowHandle::AppKit(mac) = handle.as_raw() {
        use objc2_app_kit::{NSFloatingWindowLevel, NSNormalWindowLevel, NSView};
        // SAFETY: GPUI lends us a live NSView on the main thread for this call.
        let view = unsafe { mac.ns_view.cast::<NSView>().as_ref() };
        view.window()?.setLevel(if enabled {
            NSFloatingWindowLevel
        } else {
            NSNormalWindowLevel
        });
        return Some(());
    }
    #[cfg(windows)]
    if let RawWindowHandle::Win32(win) = handle.as_raw() {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SetWindowPos(
                hwnd: isize,
                after: isize,
                x: i32,
                y: i32,
                width: i32,
                height: i32,
                flags: u32,
            ) -> i32;
        }
        const HWND_TOPMOST: isize = -1;
        const HWND_NOTOPMOST: isize = -2;
        const SWP_NOSIZE_NOMOVE_NOACTIVATE: u32 = 0x0001 | 0x0002 | 0x0010;
        let after = if enabled {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        // SAFETY: the borrowed operator HWND is valid for this synchronous call.
        let ok = unsafe {
            SetWindowPos(
                win.hwnd.get(),
                after,
                0,
                0,
                0,
                0,
                SWP_NOSIZE_NOMOVE_NOACTIVATE,
            )
        };
        return (ok != 0).then_some(());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::bounds_within;
    use gpui::{Bounds, point, px, size};

    #[test]
    fn snapped_window_bounds_fit_screen_edges() {
        let screen = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
        let right_half = Bounds::new(point(px(960.), px(0.)), size(px(960.), px(1080.)));
        let overflow = Bounds::new(point(px(961.), px(0.)), size(px(960.), px(1080.)));
        assert!(bounds_within(right_half, screen));
        assert!(!bounds_within(overflow, screen));
    }
}
