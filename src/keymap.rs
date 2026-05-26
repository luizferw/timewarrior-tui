use crate::app::Mode;
use crate::msg::{Action, Msg};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub fn translate(key: KeyEvent, mode: &Mode) -> Option<Msg> {
    match mode {
        Mode::Normal => normal(key),
        Mode::Prompt { .. } => prompt(key),
        Mode::Confirm { .. } => confirm(key),
        Mode::Help => Some(Msg::Action(Action::CloseOverlay)),
    }
}

fn normal(key: KeyEvent) -> Option<Msg> {
    let a = match (key.code, key.modifiers) {
        (KeyCode::Char('q'), _) => Action::Quit,
        (KeyCode::Char('c'), KeyModifiers::CONTROL) => Action::Quit,
        (KeyCode::Char('j'), _) | (KeyCode::Down, _) => Action::SelectNext,
        (KeyCode::Char('k'), _) | (KeyCode::Up, _) => Action::SelectPrev,
        (KeyCode::Char('g'), _) => Action::SelectFirst,
        (KeyCode::Char('G'), _) => Action::SelectLast,
        (KeyCode::Char('h'), _) | (KeyCode::Left, _) => Action::DayPrev,
        (KeyCode::Char('l'), _) | (KeyCode::Right, _) => Action::DayNext,
        (KeyCode::Char('w'), _) => Action::TogglePeriod,
        (KeyCode::Char('r'), _) => Action::Refresh,
        (KeyCode::Char('s'), _) => Action::StartPrompt,
        (KeyCode::Char('x'), _) => Action::Stop,
        (KeyCode::Char('c'), _) => Action::Continue,
        (KeyCode::Char('t'), _) => Action::TagPrompt,
        (KeyCode::Char('d'), _) => Action::DeletePrompt,
        (KeyCode::Char('/'), _) => Action::SearchPrompt,
        (KeyCode::Char('?'), _) => Action::Help,
        _ => return None,
    };
    Some(Msg::Action(a))
}

fn prompt(key: KeyEvent) -> Option<Msg> {
    match (key.code, key.modifiers) {
        (KeyCode::Esc, _) => Some(Msg::PromptCancel),
        (KeyCode::Enter, _) => Some(Msg::PromptSubmit),
        (KeyCode::Backspace, _) => Some(Msg::PromptBackspace),
        (KeyCode::Char('u'), KeyModifiers::CONTROL) => Some(Msg::PromptClear),
        (KeyCode::Char('w'), KeyModifiers::CONTROL) => Some(Msg::PromptDeleteWord),
        (KeyCode::Char(c), m) if !m.contains(KeyModifiers::CONTROL) => Some(Msg::PromptChar(c)),
        _ => None,
    }
}

fn confirm(key: KeyEvent) -> Option<Msg> {
    match key.code {
        KeyCode::Char('y') | KeyCode::Char('Y') => Some(Msg::Action(Action::ConfirmYes)),
        KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
            Some(Msg::Action(Action::ConfirmNo))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{ConfirmAction, PromptKind};

    fn k(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    #[test]
    fn normal_j_is_select_next() {
        let m = Mode::Normal;
        assert!(matches!(
            translate(k('j'), &m),
            Some(Msg::Action(Action::SelectNext))
        ));
    }

    #[test]
    fn normal_ctrl_c_is_quit() {
        let m = Mode::Normal;
        assert!(matches!(
            translate(ctrl('c'), &m),
            Some(Msg::Action(Action::Quit))
        ));
    }

    #[test]
    fn prompt_char_routes_to_prompt_char() {
        let m = Mode::Prompt {
            kind: PromptKind::Start,
            buffer: String::new(),
        };
        assert!(matches!(translate(k('a'), &m), Some(Msg::PromptChar('a'))));
    }

    #[test]
    fn prompt_ctrl_w_is_delete_word() {
        let m = Mode::Prompt {
            kind: PromptKind::Start,
            buffer: String::new(),
        };
        assert!(matches!(translate(ctrl('w'), &m), Some(Msg::PromptDeleteWord)));
    }

    #[test]
    fn confirm_y_yes_n_no() {
        let m = Mode::Confirm {
            action: ConfirmAction::DeleteInterval(1),
        };
        assert!(matches!(
            translate(k('y'), &m),
            Some(Msg::Action(Action::ConfirmYes))
        ));
        assert!(matches!(
            translate(k('n'), &m),
            Some(Msg::Action(Action::ConfirmNo))
        ));
    }

    #[test]
    fn help_any_key_closes() {
        let m = Mode::Help;
        assert!(matches!(
            translate(k('x'), &m),
            Some(Msg::Action(Action::CloseOverlay))
        ));
    }
}
