use crate::app::{Mode, PromptKind};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(area: Rect, frame: &mut Frame, mode: &Mode) {
    let (label, buffer, cursor) = match mode {
        Mode::Prompt { kind, buffer, cursor } => (label_for(kind), buffer.as_str(), *cursor),
        _ => return,
    };
    let prefix = format!("{label} ");
    let text = format!("{prefix}{buffer}");
    let block = Block::default().borders(Borders::ALL).title("Prompt");
    let inner = block.inner(area);
    let p = Paragraph::new(text).block(block);
    frame.render_widget(p, area);

    // Cursor column inside the bordered inner area: prefix width + cursor's char-column in buffer
    let prefix_cols = prefix.chars().count() as u16;
    let cursor_cols = buffer[..cursor].chars().count() as u16;
    let x = inner.x + prefix_cols + cursor_cols;
    let y = inner.y;
    frame.set_cursor_position((x, y));
}

fn label_for(kind: &PromptKind) -> &'static str {
    match kind {
        PromptKind::Start => "start tags:",
        PromptKind::TagAdd { .. } => "add tag:",
        PromptKind::TagRemove { .. } => "untag:",
        PromptKind::Search => "search:",
        PromptKind::Track => "track HH:MM-HH:MM tags:",
        PromptKind::Edit { .. } => "edit (move|shorten|lengthen) <arg>:",
    }
}
