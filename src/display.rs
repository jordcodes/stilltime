use super::*;
pub const MIN_WIDTH: i32 = 260;
pub const MIN_HEIGHT: i32 = 200;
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
                .filter(|d| Some(d.id()) == monitor)
                .any(|d| d.bounds().contains(&b.origin) && d.bounds().contains(&b.bottom_right()))
        {
            return b;
        }
    }
    Bounds::centered(monitor, size(px(1040.), px(690.)), cx)
}
pub struct Speaker {
    owner: Entity<Operator>,
    hide: Option<Task<()>>,
}
impl Speaker {
    fn hide_later(&mut self, w: &Window, cx: &mut Context<Self>) {
        self.hide = Some(cx.spawn_in(w, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = this.update_in(cx, |s, w, cx| {
                if w.is_window_hovered() {
                    s.owner.read(cx).platform.hide_cursor_until_mouse_moves()
                }
            });
        }));
    }
}
impl Render for Speaker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = self.owner.read(cx);
        let [fg, bg, warn, over] = owner.config.colors;
        let (_, left) = owner.timer.read(Instant::now());
        let threshold = owner.part().warning.unwrap_or(owner.config.warning);
        let tint = if left <= 0 {
            over
        } else if left <= threshold as i64 {
            warn
        } else {
            fg
        };
        let label = if owner.part().seconds == 0 {
            String::new()
        } else {
            digits(left)
        };
        let viewport = w.viewport_size();
        #[cfg(feature = "smoke")]
        eprintln!("speaker {label}");
        let font = (f32::from(viewport.width) / (label.len().max(5) as f32 * 0.65))
            .min(f32::from(viewport.height) * 0.73);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(bg))
            .text_color(rgb(tint))
            .font_family(digit_face())
            .font_features(tabular())
            .font_weight(FontWeight::BOLD)
            .text_size(px(font))
            .line_height(px(font * 1.18))
            .id("speaker-clock")
            .role(Role::Timer)
            .aria_label(label.clone())
            .child(label)
            .on_mouse_move(cx.listener(|s, _, w, cx| s.hide_later(w, cx)))
    }
}
pub fn tabular() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}
pub fn digit_face() -> &'static str {
    if cfg!(windows) {
        "Segoe UI"
    } else {
        "Helvetica Neue"
    }
}
impl Operator {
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
        let target = selected.as_ref().and_then(|uuid| {
            let mut matches = cx
                .displays()
                .into_iter()
                .filter(|d| d.uuid().is_ok_and(|u| u.to_string() == *uuid));
            let first = matches.next()?;
            matches.next().is_none().then_some(first)
        });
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
                cx.new(|cx| {
                    cx.observe(&owner, |_, _, cx| cx.notify()).detach();
                    let mut s = Speaker { owner, hide: None };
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
