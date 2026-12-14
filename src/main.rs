use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

struct Screen(Entity<Instant>);
impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left = 60u64.saturating_sub(self.0.read(cx).elapsed().as_secs());
        eprintln!("screen {:?} remaining {left}", cx.entity_id());
        div()
            .size_full()
            .bg(black())
            .text_color(white())
            .text_size(px(72.))
            .flex()
            .items_center()
            .justify_center()
            .child(format!("0:{left:02}"))
    }
}
fn main() {
    gpui_platform::application().run(|cx| {
        cx.activate(true);
        let clock = cx.new(|_| Instant::now());
        let displays = cx.displays();
        for d in &displays {
            eprintln!("{:?} {:?}", d.uuid(), d.bounds());
        }
        let selected = std::env::args().nth(1);
        let external = displays
            .iter()
            .find(|d| selected.is_some() && d.uuid().ok().map(|u| u.to_string()) == selected);
        for i in 0..2 {
            let mut b = Bounds::centered(None, size(px(360.), px(240.)), cx);
            b.origin.x += px(if i == 0 { -190. } else { 190. });
            let target = external.filter(|_| i == 1);
            let state = clock.clone();
            cx.open_window(
                WindowOptions {
                    focus: i == 0,
                    display_id: target.map(|d| d.id()),
                    window_bounds: Some(target.map_or(WindowBounds::Windowed(b), |d| {
                        WindowBounds::Fullscreen(d.bounds())
                    })),
                    ..Default::default()
                },
                move |_, cx| {
                    cx.new(|cx| {
                        cx.observe(&state, |_, _, cx| cx.notify()).detach();
                        Screen(state)
                    })
                },
            )
            .detach_and_log_err(cx);
        }
        cx.spawn(async move |cx| {
            for _ in 0..60 {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                eprintln!("tick");
                clock.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
    });
}
