#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod display;
#[cfg(target_os = "macos")]
gpui::actions!(stilltime, [Quit]);
#[cfg(feature = "smoke")]
mod smoke;
mod ui;
use gpui::{prelude::*, *};
use jiff::{Zoned, civil::Date};
use std::{
    collections::HashSet,
    rc::Rc,
    time::{Duration, Instant},
};
use stilltime::{
    schedule::{Kind, Part, Schedule, select},
    store::{Config, Store},
    timer::{Phase, Timer as Clock, Tone, digits, tone},
};
use ui::widgets::TextField;

#[derive(PartialEq, Eq, Clone, Copy)]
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
impl Page {
    const fn scroll_key(self) -> usize {
        match self {
            Self::Timer => 0,
            Self::Meetings => 1,
            Self::Display => 2,
            Self::Settings => 3,
            Self::Editor => 4,
            Self::Part(_) => 5,
            Self::Duration => 6,
            Self::Restore => 7,
        }
    }
}

pub struct ClockPulse;

struct Operator {
    store: Store,
    config: Config,
    schedule: Schedule,
    index: usize,
    scroll: ScrollHandle,
    pinned: bool,
    collapsed: bool,
    done: HashSet<String>,
    timer: Clock,
    last_tick: Option<(Phase, i64)>,
    wake: Option<Task<()>>,
    clock: Entity<ClockPulse>,
    countdown: Entity<ui::CountdownView>,
    page: Page,
    fields: Vec<Entity<TextField>>,
    message: String,
    operator_display: Option<DisplayId>,
    output: Option<WindowHandle<display::Speaker>>,
    generation: u64,
    platform: Rc<dyn Platform>,
    resize: Option<Task<()>>,
    draft: Option<ui::Editor>,
    inline: Option<ui::InlineEdit>,
    schedule_menu: Option<Entity<TextField>>,
}
impl Operator {
    fn date(&self) -> Date {
        self.schedule.date.unwrap_or_else(|| Zoned::now().date())
    }
    fn part(&self) -> &Part {
        &self.schedule.parts[self.index]
    }
    fn set_page(&mut self, page: Page) {
        if matches!(page, Page::Timer | Page::Display | Page::Restore) {
            self.fields.clear();
        }
        self.schedule_menu = None;
        self.page = page;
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
        self.draft = None;
        self.inline = None;
        self.set_page(Page::Timer);
        self.reset(cx)
    }
    fn notify_clock(&self, cx: &mut Context<Self>) {
        self.clock.update(cx, |_, cx| cx.notify());
    }
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.timer = Clock::new(self.part().seconds);
        self.last_tick = None;
        self.wake = None;
        self.notify_clock(cx);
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
    fn sync_timer(&mut self, notify_operator: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let reading = self.timer.read(now);
        if self.timer.bell_due(now) && self.part().bell.unwrap_or(self.config.bell) {
            bell()
        }
        self.wake = self.timer.next(now).map(|delay| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(delay).await;
                let _ = this.update(cx, |s, cx| s.sync_timer(false, cx));
            })
        });
        if notify_operator {
            self.last_tick = Some(reading);
            self.notify_clock(cx);
            cx.notify();
        } else if self.last_tick != Some(reading) {
            self.last_tick = Some(reading);
            self.notify_clock(cx);
        }
    }
    fn tick(&mut self, cx: &mut Context<Self>) {
        self.sync_timer(true, cx)
    }
    fn new(
        store: Store,
        config: Config,
        message: String,
        platform: Rc<dyn Platform>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (kind, date) = select(Zoned::now().datetime(), &config.slots);
        let schedule = config.library.resolve(kind, date, &config.language);
        let timer = Clock::new(schedule.parts[0].seconds);
        let weak = cx.weak_entity();
        let clock = cx.new(|_| ClockPulse);
        let countdown = ui::CountdownView::new(weak.clone(), clock.clone(), w, cx);
        {
            let weak = weak.clone();
            cx.observe_displays(move |_, cx| {
                let weak = weak.clone();
                cx.defer(move |cx| {
                    let _ = weak.update(cx, |s, cx| s.sync_output_for_display_change(cx));
                });
            })
            .detach();
        }
        // A macOS display link can stop delivering frames even while state
        // updates. Mark the NSView for display without forcing a full view-cache
        // refresh of clean siblings.
        #[cfg(target_os = "macos")]
        {
            let main_handle = w.window_handle();
            cx.observe_self(move |_, cx| {
                cx.defer(move |cx| {
                    let _ = main_handle.update(cx, |_, window, _| {
                        display::invalidate(window);
                    });
                });
            })
            .detach();
        }
        let main = w.window_handle().window_id();
        {
            let weak = weak.clone();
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
        }
        cx.observe_window_display(w, |s, w, cx| {
            s.operator_display = w.display(cx).map(|d| d.id());
            s.sync_output_for_operator_move(cx);
        })
        .detach();
        cx.observe_window_bounds(w, |s, w, cx| {
            if let WindowBounds::Windowed(b) = w.window_bounds() {
                let monitor = w
                    .display(cx)
                    .and_then(|d| d.uuid().ok())
                    .map(|id| id.to_string());
                let bounds = Some(
                    [
                        b.origin.x,
                        b.origin.y,
                        w.viewport_size().width,
                        w.viewport_size().height,
                    ]
                    .map(|v| f32::from(v).round() as i32),
                );
                if s.config.operator_monitor != monitor || s.config.bounds != bounds {
                    s.config.operator_monitor = monitor;
                    s.config.bounds = bounds;
                    s.resize = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(500))
                            .await;
                        let _ = this.update(cx, |s, _| s.save());
                    }));
                }
            }
        })
        .detach();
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
            last_tick: None,
            wake: None,
            clock,
            countdown,
            page: Page::Timer,
            fields: vec![],
            message,
            operator_display: w.display(cx).map(|d| d.id()),
            output: None,
            generation: 0,
            platform,
            resize: None,
            draft: None,
            inline: None,
            schedule_menu: None,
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
#[cfg(not(any(target_os = "macos", windows)))]
fn bell() {}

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
        sample.kind = select(Zoned::now().datetime(), &config.slots).0;
        config.library.import(sample);
    }
    let platform = gpui_platform::current_platform(false);
    Application::with_platform(platform.clone())
        .with_assets(ui::widgets::Assets)
        .run(move |cx| {
            ui::widgets::bind_keys(cx);
            cx.set_global(ui::widgets::ThemeGlobal(config.dark));
            #[cfg(target_os = "macos")]
            {
                cx.on_action(|_: &Quit, cx| cx.quit());
                cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
                cx.set_menus([
                    Menu::new("StillTime").items([MenuItem::action("Quit StillTime", Quit)])
                ]);
            }
            let display_id = config
                .operator_monitor
                .as_deref()
                .and_then(|uuid| display::find_by_uuid(uuid, cx))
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
                    #[cfg(feature = "smoke")]
                    {
                        assert!(display::pin(w, true).is_some());
                        assert!(display::pin(w, false).is_some());
                        smoke::start(&view, cx);
                    }
                    view
                },
            )
            .detach_and_log_err(cx);
        });
    Ok(())
}
