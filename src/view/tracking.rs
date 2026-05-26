use crate::app::Model;
use chrono::Utc;
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(area: Rect, frame: &mut Frame, model: &Model) {
    let line = match model.tracking() {
        Some(iv) => {
            let elapsed = (Utc::now() - iv.start).num_seconds().max(0);
            let h = elapsed / 3600;
            let m = (elapsed % 3600) / 60;
            let s = elapsed % 60;
            let tags = if iv.tags.is_empty() {
                String::from("(no tags)")
            } else {
                iv.tags.join(" ")
            };
            format!("● tracking: {tags} — {h:02}:{m:02}:{s:02}")
        }
        None => String::from("○ no active tracking"),
    };
    let block = Block::default().borders(Borders::BOTTOM);
    let para = Paragraph::new(line).block(block);
    frame.render_widget(para, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timew::Interval;
    use chrono::TimeZone;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn render_to_string(model: &Model) -> String {
        let backend = TestBackend::new(60, 2);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f.area(), f, model))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn shows_no_tracking_when_idle() {
        let m = Model::default();
        let s = render_to_string(&m);
        assert!(s.contains("no active tracking"), "got: {s:?}");
    }

    #[test]
    fn shows_tags_when_tracking() {
        let mut m = Model::default();
        m.intervals = vec![Interval {
            id: 1,
            start: Utc.with_ymd_and_hms(2026, 5, 26, 10, 0, 0).unwrap(),
            end: None,
            tags: vec!["meeting".into()],
            annotation: None,
        }];
        let s = render_to_string(&m);
        assert!(s.contains("meeting"), "got: {s:?}");
    }
}
