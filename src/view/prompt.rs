use crate::app::{Mode, PromptKind};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(area: Rect, frame: &mut Frame, mode: &Mode) {
    let (label, buffer) = match mode {
        Mode::Prompt { kind, buffer } => (label_for(kind), buffer.as_str()),
        _ => return,
    };
    let text = format!("{label} {buffer}_");
    let p = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("Prompt"));
    frame.render_widget(p, area);
}

fn label_for(kind: &PromptKind) -> &'static str {
    match kind {
        PromptKind::Start => "start tags:",
        PromptKind::TagAdd { .. } => "add tag:",
        PromptKind::Search => "search:",
    }
}
