#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod display;
#[cfg(target_os = "macos")]
gpui::actions!(stilltime, [Quit]);
#[cfg(feature = "smoke")]
mod smoke;
mod ui;
use chrono::{Local, NaiveDate};
use gpui::{prelude::*, *};
use gpui_component::{Root, Theme, ThemeMode, input::InputState};
use std::{
    collections::HashSet,
    rc::Rc,
    time::{Duration, Instant},
};
use stilltime::{schedule::*, store::*, timer::*};

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Timer,
    Meetings,
    Display,
    Settings,
    Editor,
    Part(usize),
    Duration,
    Restore,
}
struct Operator {
    store: Store,
    config: Config,
    schedule: Schedule,
    index: usize,
    scroll: ScrollHandle,
    pinned: bool,
    collapsed: bool,
    done: HashSet<String>,
    timer: stilltime::timer::Timer,
    wake: Option<Task<()>>,
    page: Page,
    fields: Vec<Entity<InputState>>,
    message: String,
    operator_display: Option<DisplayId>,
    output: Option<WindowHandle<display::Speaker>>,
    generation: u64,
    platform: Rc<dyn Platform>,
    resize: Option<Task<()>>,
    draft: Option<Schedule>,
}
impl Operator {
    fn date(&self) -> NaiveDate {
        self.schedule
            .date
            .unwrap_or_else(|| Local::now().date_naive())
    }
    fn part(&self) -> &Part {
        &self.schedule.parts[self.index]
    }
    fn save(&mut self) {
        if let Err(e) = self.store.save(&self.config) {
            self.message = format!("Could not save changes: {e}");
            self.store.log(&self.message)
        }
    }
    fn load(&mut self, s: Schedule, cx: &mut Context<Self>) {
        self.schedule = s;
        self.done.clear();
        self.index = 0;
        self.scroll.scroll_to_item(0);
        self.page = Page::Timer;
        self.draft = None;
        self.reset(cx)
    }
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.timer = stilltime::timer::Timer::new(self.part().seconds);
        self.wake = None;
        cx.notify()
    }
    fn choose(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.schedule.parts.len() || i == self.index {
            return;
        }
        if self.timer.started() || self.part().seconds == 0 {
            self.done.insert(self.part().id.clone());
        }
        self.index = i;
        self.scroll.scroll_to_item(i);
        self.reset(cx)
    }
    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.timer.bell_due(now) && self.part().bell.unwrap_or(self.config.bell) {
            bell()
        }
        self.wake = self.timer.next(now).map(|delay| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(delay).await;
                let _ = this.update(cx, |s, cx| s.tick(cx));
            })
        });
        cx.notify()
    }
    fn new(
        store: Store,
        config: Config,
        message: String,
        platform: Rc<dyn Platform>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (kind, date) = select(Local::now().naive_local(), &config.slots);
        let schedule = config.library.resolve(kind, date, &config.language);
        let timer = stilltime::timer::Timer::new(schedule.parts[0].seconds);
        let weak = cx.weak_entity();
        cx.observe_displays(move |_, cx| {
            let weak = weak.clone();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |s, cx| s.route(cx));
            });
        })
        .detach();
        // A macOS display link can stop delivering frames even while the timer
        // advances. Present on state changes only, after GPUI releases the model.
        #[cfg(target_os = "macos")]
        cx.observe_self(|_, cx| {
            cx.defer(|cx| {
                for handle in cx.windows() {
                    let _ = handle.update(cx, |_, window, _| {
                        window.refresh();
                        display::invalidate(window);
                    });
                }
            });
        })
        .detach();
        let main = w.window_handle().window_id();
        let weak = cx.weak_entity();
        cx.on_window_closed(move |cx, id| {
            if id == main {
                cx.quit();
                return;
            }
            let weak = weak.clone();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |s, cx| {
                    if s.output.is_some_and(|h| h.window_id() == id) {
                        s.output = None;
                        s.config.visible = false;
                        s.save();
                        cx.notify()
                    }
                });
            });
        })
        .detach();
        cx.observe_window_display(w, |s, w, cx| {
            s.operator_display = w.display(cx).map(|d| d.id());
            if s.config.visible && s.config.display.is_some() {
                s.route(cx)
            }
        })
        .detach();
        cx.observe_window_bounds(w, |s, w, cx| {
            if let WindowBounds::Windowed(b) = w.window_bounds() {
                s.config.operator_monitor = w
                    .display(cx)
                    .and_then(|d| d.uuid().ok())
                    .map(|id| id.to_string());
                s.config.bounds = Some(
                    [
                        b.origin.x,
                        b.origin.y,
                        w.viewport_size().width,
                        w.viewport_size().height,
                    ]
                    .map(|v| f32::from(v) as i32),
                );
                s.resize = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(500))
                        .await;
                    let _ = this.update(cx, |s, _| s.save());
                }));
            }
        })
        .detach();
        let weak = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |s, cx| s.route(cx));
        });
        Self {
            store,
            config,
            schedule,
            index: 0,
            scroll: ScrollHandle::new(),
            pinned: false,
            collapsed: false,
            done: HashSet::new(),
            timer,
            wake: None,
            page: Page::Timer,
            fields: vec![],
            message,
            operator_display: w.display(cx).map(|d| d.id()),
            output: None,
            generation: 0,
            platform,
            resize: None,
            draft: None,
        }
    }
}
#[cfg(target_os = "macos")]
fn bell() {
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        fn NSBeep();
    }
    // SAFETY: parameterless AppKit function called on the main UI thread.
    unsafe { NSBeep() }
}
#[cfg(windows)]
fn bell() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBeep(kind: u32) -> i32;
    }
    // SAFETY: MB_OK uses the system default sound and requires no pointers.
    unsafe {
        MessageBeep(0);
    }
}
fn main() -> std::io::Result<()> {
    let practice = std::env::args_os().any(|arg| arg == "--practice");
    let isolated = (practice || cfg!(feature = "smoke"))
        .then(tempfile::tempdir)
        .transpose()?;
    let store = if let Some(dir) = &isolated {
        Store::open(dir.path().to_owned())?
    } else {
        let dirs = directories::ProjectDirs::from("org", "StillTime", "StillTime")
            .ok_or_else(|| std::io::Error::other("No application data directory"))?;
        Store::open(dirs.data_local_dir().into())?
    };
    let (mut config, message) = store.load()?;
    if practice {
        let mut sample: Schedule = serde_json::from_str(include_str!("../docs/practice.json"))?;
        sample.kind = select(Local::now().naive_local(), &config.slots).0;
        config.library.import(sample);
    }
    let platform = gpui_platform::current_platform(false);
    Application::with_platform(platform.clone()).run(move |cx| {
        gpui_component::init(cx);
        #[cfg(target_os = "macos")]
        {
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.set_menus(
                [Menu::new("StillTime").items([MenuItem::action("Quit StillTime", Quit)])],
            );
        }
        let display_id = config
            .operator_monitor
            .as_ref()
            .and_then(|id| {
                cx.displays()
                    .into_iter()
                    .find(|d| d.uuid().is_ok_and(|u| u.to_string() == *id))
            })
            .map(|d| d.id());
        let bounds = display::operator_bounds(config.bounds, display_id, cx);
        cx.activate(true);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                display_id,
                window_min_size: Some(size(
                    px(display::MIN_WIDTH as f32),
                    px(display::MIN_HEIGHT as f32),
                )),
                ..Default::default()
            },
            move |w, cx| {
                w.set_window_title(if practice {
                    "StillTime · Practice (temporary)"
                } else {
                    "StillTime"
                });
                let view = cx.new(|cx| Operator::new(store, config, message, platform, w, cx));
                view.update(cx, |s, cx| s.theme(cx));
                #[cfg(feature = "smoke")]
                {
                    assert!(display::pin(w, true).is_some());
                    assert!(display::pin(w, false).is_some());
                    smoke::start(&view, cx);
                }
                cx.new(|cx| Root::new(view, w, cx))
            },
        )
        .detach_and_log_err(cx);
    });
    Ok(())
}
