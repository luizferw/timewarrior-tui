use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Clear, Paragraph},
};

const HELP: &str = "\
Navigation
  j / k / ↓ / ↑      move selection
  g / G              first / last
  h / l              day -1 / day +1
  w                  toggle :day / :week
  r                  refresh

Actions
  s                  start (prompts for tags)
  x                  stop current tracking
  c                  continue (selected, else last)
  t                  add tag to selected
  T                  untag (remove tag) from selected
  n                  new retroactive interval (HH:MM-HH:MM tags)
  e                  edit selected (move|shorten|lengthen <arg>)
  d                  delete selected
  /                  search by tag
  ?                  this help
  q / Ctrl-C         quit

Prompt mode
  Enter              submit
  Esc                cancel
  Ctrl-U             clear
  Ctrl-W             delete word

Confirm
  y                  yes
  n / Esc            no

Press any key to close.
";

pub fn render(area: Rect, frame: &mut Frame) {
    let block = Block::default().borders(Borders::ALL).title("Help");
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    let p = Paragraph::new(HELP);
    frame.render_widget(p, inner);
}
