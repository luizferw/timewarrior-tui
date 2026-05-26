use crate::app::Model;
use chrono::{DateTime, Local, Utc};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Cell, Row, Table, TableState},
};

pub fn render(area: Rect, frame: &mut Frame, model: &Model, state: &mut TableState) {
    let visible = model.visible_intervals();

    let header = Row::new(vec!["ID", "Start", "End", "Duration", "Tags"])
        .style(Style::default().add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = if visible.is_empty() {
        vec![Row::new(vec![Cell::from(
            "no intervals — press `s` to start tracking",
        )])]
    } else {
        visible
            .iter()
            .map(|iv| {
                let start = fmt_local(iv.start);
                let end = iv.end.map(fmt_local).unwrap_or_else(|| "—".into());
                let dur = duration_str(iv.start, iv.end);
                let tags = iv.tags.join(" ");
                Row::new(vec![
                    Cell::from(format!("@{}", iv.id)),
                    Cell::from(start),
                    Cell::from(end),
                    Cell::from(dur),
                    Cell::from(truncate(&tags, 40)),
                ])
            })
            .collect()
    };

    let widths = [
        Constraint::Length(6),
        Constraint::Length(8),
        Constraint::Length(8),
        Constraint::Length(10),
        Constraint::Min(10),
    ];

    state.select(model.selected);

    let table = Table::new(rows, widths)
        .header(header)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED))
        .block(Block::default().borders(Borders::ALL).title("Intervals"));

    frame.render_stateful_widget(table, area, state);
}

fn fmt_local(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local).format("%H:%M").to_string()
}

fn duration_str(start: DateTime<Utc>, end: Option<DateTime<Utc>>) -> String {
    let end = end.unwrap_or_else(Utc::now);
    let secs = (end - start).num_seconds().max(0);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    format!("{h}h{m:02}m")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.into()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_short_passes_through() {
        assert_eq!(truncate("hi", 10), "hi");
    }

    #[test]
    fn truncate_long_adds_ellipsis() {
        let t = truncate("abcdefghij", 5);
        assert!(t.ends_with('…'));
        assert_eq!(t.chars().count(), 5);
    }

    #[test]
    fn duration_for_one_hour() {
        use chrono::TimeZone;
        let start = Utc.with_ymd_and_hms(2026, 5, 26, 10, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2026, 5, 26, 11, 30, 0).unwrap();
        assert_eq!(duration_str(start, Some(end)), "1h30m");
    }
}
