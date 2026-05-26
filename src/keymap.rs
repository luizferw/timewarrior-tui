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
        (KeyCode::Char('T'), _) => Action::UntagPrompt,
        (KeyCode::Char('t'), _) => Action::TagPrompt,
        (KeyCode::Char('n'), _) => Action::TrackPrompt,
        (KeyCode::Char('e'), _) => Action::EditPrompt,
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
        (KeyCode::Left, _) | (KeyCode::Char('b'), KeyModifiers::CONTROL) => Some(Msg::PromptLeft),
        (KeyCode::Right, _) | (KeyCode::Char('f'), KeyModifiers::CONTROL) => Some(Msg::PromptRight),
        (KeyCode::Home, _) | (KeyCode::Char('a'), KeyModifiers::CONTROL) => Some(Msg::PromptHome),
        (KeyCode::End, _) | (KeyCode::Char('e'), KeyModifiers::CONTROL) => Some(Msg::PromptEnd),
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
            cursor: 0,
        };
        assert!(matches!(translate(k('a'), &m), Some(Msg::PromptChar('a'))));
    }

    #[test]
    fn prompt_ctrl_w_is_delete_word() {
        let m = Mode::Prompt {
            kind: PromptKind::Start,
            buffer: String::new(),
            cursor: 0,
        };
        assert!(matches!(translate(ctrl('w'), &m), Some(Msg::PromptDeleteWord)));
    }

    #[test]
    fn prompt_left_routes_to_prompt_left() {
        let m = Mode::Prompt {
            kind: PromptKind::Start,
            buffer: String::new(),
            cursor: 0,
        };
        assert!(matches!(
            translate(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE), &m),
            Some(Msg::PromptLeft)
        ));
        assert!(matches!(translate(ctrl('b'), &m), Some(Msg::PromptLeft)));
    }

    #[test]
    fn prompt_right_routes_to_prompt_right() {
        let m = Mode::Prompt {
            kind: PromptKind::Start,
            buffer: String::new(),
            cursor: 0,
        };
        assert!(matches!(
            translate(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE), &m),
            Some(Msg::PromptRight)
        ));
        assert!(matches!(translate(ctrl('f'), &m), Some(Msg::PromptRight)));
    }

    #[test]
    fn prompt_home_end() {
        let m = Mode::Prompt {
            kind: PromptKind::Start,
            buffer: String::new(),
            cursor: 0,
        };
        assert!(matches!(
            translate(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE), &m),
            Some(Msg::PromptHome)
        ));
        assert!(matches!(translate(ctrl('a'), &m), Some(Msg::PromptHome)));
        assert!(matches!(
            translate(KeyEvent::new(KeyCode::End, KeyModifiers::NONE), &m),
            Some(Msg::PromptEnd)
        ));
        assert!(matches!(translate(ctrl('e'), &m), Some(Msg::PromptEnd)));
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

    #[test]
    fn normal_shift_t_is_untag_prompt() {
        let m = Mode::Normal;
        let key = KeyEvent::new(KeyCode::Char('T'), KeyModifiers::SHIFT);
        assert!(matches!(
            translate(key, &m),
            Some(Msg::Action(Action::UntagPrompt))
        ));
    }

    #[test]
    fn normal_n_is_track_prompt() {
        let m = Mode::Normal;
        assert!(matches!(
            translate(k('n'), &m),
            Some(Msg::Action(Action::TrackPrompt))
        ));
    }

    #[test]
    fn normal_e_is_edit_prompt() {
        let m = Mode::Normal;
        assert!(matches!(
            translate(k('e'), &m),
            Some(Msg::Action(Action::EditPrompt))
        ));
    }
}
