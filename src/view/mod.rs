pub mod help;
pub mod intervals;
pub mod prompt;
pub mod tracking;

use crate::app::{ConfirmAction, Mode, Model};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Paragraph, TableState},
};

pub fn render(frame: &mut Frame, model: &Model, table_state: &mut TableState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(3),
            Constraint::Length(3),
        ])
        .split(frame.area());

    tracking::render(chunks[0], frame, model);
    intervals::render(chunks[1], frame, model, table_state);

    match &model.mode {
        Mode::Prompt { .. } => prompt::render(chunks[2], frame, &model.mode),
        Mode::Confirm { action } => render_confirm(chunks[2], frame, action),
        _ => footer(chunks[2], frame, model),
    }

    if matches!(model.mode, Mode::Help) {
        let area = centered(60, 80, frame.area());
        help::render(area, frame);
    }
}

fn footer(area: Rect, frame: &mut Frame, model: &Model) {
    let base = "s start | x stop | c continue | t tag | T untag | n track | e edit | d delete | / search | w week | ? help | q quit";
    let line = match &model.last_error {
        Some(t) => format!("⚠ {} ", t.message),
        None if model.pending => format!("… {base}"),
        None => base.to_string(),
    };
    let style = if model.last_error.is_some() {
        Style::default().fg(Color::Red)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let p = Paragraph::new(line)
        .style(style)
        .block(Block::default().borders(Borders::TOP));
    frame.render_widget(p, area);
}

fn render_confirm(area: Rect, frame: &mut Frame, action: &ConfirmAction) {
    let msg = match action {
        ConfirmAction::DeleteInterval(id) => format!("Delete @{id}? (y/n)"),
    };
    let p = Paragraph::new(msg)
        .style(Style::default().fg(Color::Yellow))
        .block(Block::default().borders(Borders::ALL).title("Confirm"));
    frame.render_widget(p, area);
}

fn centered(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vert[1])[1]
}
