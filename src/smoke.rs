//! Opt-in rehearsal against actual native windows and an isolated store.
use super::*;
pub fn start(view: &Entity<Operator>, cx: &mut App) {
    view.update(cx, |s, cx| {
        s.config.visible = true;
        cx.spawn(async move |this, cx| {
            for step in 0..4 {
                cx.background_executor()
                    .timer(Duration::from_secs([12, 20, 1, 1][step]))
                    .await;
                this.update(cx, |s, cx| match step {
                    0 => {
                        assert!(s.output.is_some());
                        s.timer = stilltime::timer::Timer::new(15);
                        s.timer.toggle(Instant::now());
                        s.tick(cx);
                        eprintln!("running")
                    }
                    1 => {
                        assert!(s.timer.read(Instant::now()).1 < 0);
                        s.config.visible = false;
                        s.route(cx);
                        eprintln!("hidden")
                    }
                    2 => {
                        assert!(s.output.is_none());
                        s.config.visible = true;
                        s.route(cx)
                    }
                    _ => {
                        assert!(s.output.is_some());
                        eprintln!("reopened");
                        cx.quit()
                    }
                })
                .expect("operator must remain open");
            }
        })
        .detach()
    })
}
