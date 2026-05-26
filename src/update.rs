use crate::app::{Model, Mode};
use crate::cmd::Cmd;
use crate::msg::{Action, Msg};

pub fn update(msg: Msg, model: &mut Model) -> Option<Cmd> {
    match msg {
        Msg::Action(a) => apply_action(a, model),
        Msg::PromptChar(c) => {
            if let Mode::Prompt { buffer, cursor, .. } = &mut model.mode {
                buffer.insert(*cursor, c);
                *cursor += c.len_utf8();
            }
            None
        }
        Msg::PromptBackspace => {
            if let Mode::Prompt { buffer, cursor, .. } = &mut model.mode {
                if *cursor > 0 {
                    // find the previous char boundary
                    let prev = buffer[..*cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    buffer.replace_range(prev..*cursor, "");
                    *cursor = prev;
                }
            }
            None
        }
        Msg::PromptClear => {
            if let Mode::Prompt { buffer, cursor, .. } = &mut model.mode {
                buffer.clear();
                *cursor = 0;
            }
            None
        }
        Msg::PromptDeleteWord => {
            if let Mode::Prompt { buffer, cursor, .. } = &mut model.mode {
                // Delete the word ending at `cursor`: skip trailing spaces, then skip non-spaces.
                let left = &buffer[..*cursor];
                let trimmed_end = left.trim_end_matches(' ').len();
                let new_cursor = left[..trimmed_end].rfind(' ').map_or(0, |i| i + 1);
                buffer.replace_range(new_cursor..*cursor, "");
                *cursor = new_cursor;
            }
            None
        }
        Msg::PromptLeft => {
            if let Mode::Prompt { buffer, cursor, .. } = &mut model.mode {
                if *cursor > 0 {
                    let prev = buffer[..*cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    *cursor = prev;
                }
            }
            None
        }
        Msg::PromptRight => {
            if let Mode::Prompt { buffer, cursor, .. } = &mut model.mode {
                if *cursor < buffer.len() {
                    let next = buffer[*cursor..]
                        .char_indices()
                        .nth(1)
                        .map(|(i, _)| *cursor + i)
                        .unwrap_or(buffer.len());
                    *cursor = next;
                }
            }
            None
        }
        Msg::PromptHome => {
            if let Mode::Prompt { cursor, .. } = &mut model.mode {
                *cursor = 0;
            }
            None
        }
        Msg::PromptEnd => {
            if let Mode::Prompt { buffer, cursor, .. } = &mut model.mode {
                *cursor = buffer.len();
            }
            None
        }
        Msg::PromptCancel => {
            if matches!(model.mode, Mode::Prompt { .. }) {
                model.mode = Mode::Normal;
            }
            None
        }
        Msg::PromptSubmit => submit_prompt(model),
        Msg::Refreshed(intervals) => {
            model.intervals = intervals;
            model.pending = false;
            let len = model.intervals.len();
            if len == 0 {
                model.selected = None;
            } else if let Some(s) = model.selected {
                if s >= len {
                    model.selected = Some(len - 1);
                }
            }
            None
        }
        Msg::TimewDone(Ok(_)) => {
            model.pending = false;
            Some(Cmd::Refresh { range: model.range })
        }
        Msg::TimewDone(Err(e)) => {
            model.pending = false;
            model.last_error = Some(crate::app::Toast {
                message: e.to_string(),
                created: std::time::Instant::now(),
            });
            None
        }
        Msg::Tick => {
            if let Some(t) = &model.last_error {
                if t.created.elapsed() >= std::time::Duration::from_secs(3) {
                    model.last_error = None;
                }
            }
            None
        }
        Msg::AutoRefresh => Some(Cmd::Refresh { range: model.range }),
        Msg::Resize | Msg::Key(_) => None,
    }
}

fn current_id(model: &Model) -> Option<u32> {
    model.selected.and_then(|i| model.intervals.get(i)).map(|iv| iv.id)
}

fn submit_prompt(model: &mut Model) -> Option<Cmd> {
    let (kind, buffer) = match std::mem::replace(&mut model.mode, Mode::Normal) {
        Mode::Prompt { kind, buffer, .. } => (kind, buffer),
        other => {
            model.mode = other;
            return None;
        }
    };
    match kind {
        crate::app::PromptKind::Start => {
            let tags: Vec<String> = shlex::split(&buffer).unwrap_or_default();
            if tags.is_empty() {
                None
            } else {
                Some(Cmd::Start(tags))
            }
        }
        crate::app::PromptKind::TagAdd { id } => {
            let trimmed = buffer.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(Cmd::TagAdd(id, trimmed.to_string()))
            }
        }
        crate::app::PromptKind::TagRemove { id } => {
            let trimmed = buffer.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(Cmd::TagRemove(id, trimmed.to_string()))
            }
        }
        crate::app::PromptKind::Track => parse_track(&buffer),
        crate::app::PromptKind::Edit { id } => parse_edit(id, &buffer),
        crate::app::PromptKind::Search => {
            model.search = buffer;
            None
        }
    }
}

fn parse_track(buffer: &str) -> Option<Cmd> {
    // Accept: "HH:MM-HH:MM tag1 tag2" or "HH:MM - HH:MM tag1 tag2"
    let trimmed = buffer.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Find the start..end range as the first two tokens separated by '-'
    let (range, tag_str) = match trimmed.split_once(' ') {
        Some((r, rest)) => {
            // Range might be "HH:MM-HH:MM" (no spaces) — single token.
            if r.contains('-') {
                (r.to_string(), rest)
            } else {
                // Could be "HH:MM - HH:MM rest" — first 3 tokens form the range
                let mut parts = trimmed.splitn(4, ' ');
                let a = parts.next()?;
                let dash = parts.next()?;
                let b = parts.next()?;
                if dash != "-" {
                    return None;
                }
                let rest = parts.next().unwrap_or("");
                (format!("{a}-{b}"), rest)
            }
        }
        None => {
            // No spaces at all — must contain '-' as separator
            if trimmed.contains('-') {
                (trimmed.to_string(), "")
            } else {
                return None;
            }
        }
    };
    let (start, end) = range.split_once('-')?;
    let start = start.trim().to_string();
    let end = end.trim().to_string();
    if start.is_empty() || end.is_empty() {
        return None;
    }
    let tags: Vec<String> = shlex::split(tag_str.trim()).unwrap_or_default();
    Some(Cmd::Track { start, end, tags })
}

fn parse_edit(id: u32, buffer: &str) -> Option<Cmd> {
    let trimmed = buffer.trim();
    let (cmd_word, arg) = trimmed.split_once(' ')?;
    let arg = arg.trim();
    if arg.is_empty() {
        return None;
    }
    match cmd_word {
        "move" | "m" => Some(Cmd::MoveStart(id, arg.to_string())),
        "shorten" | "s" => Some(Cmd::Shorten(id, arg.to_string())),
        "lengthen" | "l" => Some(Cmd::Lengthen(id, arg.to_string())),
        _ => None,
    }
}

fn apply_action(action: Action, model: &mut Model) -> Option<Cmd> {
    let len = model.intervals.len();
    match action {
        Action::Quit => {
            model.quit = true;
            None
        }
        Action::SelectNext if len > 0 => {
            model.selected = Some(model.selected.map_or(0, |i| (i + 1).min(len - 1)));
            None
        }
        Action::SelectPrev if len > 0 => {
            model.selected = Some(model.selected.map_or(0, |i| i.saturating_sub(1)));
            None
        }
        Action::SelectFirst if len > 0 => {
            model.selected = Some(0);
            None
        }
        Action::SelectLast if len > 0 => {
            model.selected = Some(len - 1);
            None
        }
        Action::DayPrev => {
            model.day_offset -= 1;
            return Some(Cmd::Refresh { range: model.range });
        }
        Action::DayNext => {
            model.day_offset += 1;
            return Some(Cmd::Refresh { range: model.range });
        }
        Action::TogglePeriod => {
            model.range = model.range.toggled();
            return Some(Cmd::Refresh { range: model.range });
        }
        Action::Refresh => {
            return Some(Cmd::Refresh { range: model.range });
        }
        Action::StartPrompt => {
            model.mode = Mode::Prompt {
                kind: crate::app::PromptKind::Start,
                buffer: String::new(),
                cursor: 0,
            };
            None
        }
        Action::TagPrompt => {
            if let Some(id) = current_id(model) {
                model.mode = Mode::Prompt {
                    kind: crate::app::PromptKind::TagAdd { id },
                    buffer: String::new(),
                    cursor: 0,
                };
            }
            None
        }
        Action::UntagPrompt => {
            if let Some(id) = current_id(model) {
                model.mode = Mode::Prompt {
                    kind: crate::app::PromptKind::TagRemove { id },
                    buffer: String::new(),
                    cursor: 0,
                };
            }
            None
        }
        Action::TrackPrompt => {
            model.mode = Mode::Prompt {
                kind: crate::app::PromptKind::Track,
                buffer: String::new(),
                cursor: 0,
            };
            None
        }
        Action::EditPrompt => {
            if let Some(id) = current_id(model) {
                model.mode = Mode::Prompt {
                    kind: crate::app::PromptKind::Edit { id },
                    buffer: String::new(),
                    cursor: 0,
                };
            }
            None
        }
        Action::SearchPrompt => {
            let buffer = model.search.clone();
            let cursor = buffer.len();
            model.mode = Mode::Prompt {
                kind: crate::app::PromptKind::Search,
                buffer,
                cursor,
            };
            None
        }
        Action::Help => {
            model.mode = Mode::Help;
            None
        }
        Action::CloseOverlay => {
            model.mode = Mode::Normal;
            None
        }
        Action::Stop => Some(Cmd::Stop),
        Action::Continue => {
            match current_id(model) {
                Some(id) => Some(Cmd::ContinueAt(id)),
                None => Some(Cmd::ContinueLast),
            }
        }
        Action::DeletePrompt => {
            if let Some(id) = current_id(model) {
                model.mode = Mode::Confirm {
                    action: crate::app::ConfirmAction::DeleteInterval(id),
                };
            }
            None
        }
        Action::ConfirmYes => {
            if let Mode::Confirm { action } = &model.mode {
                let cmd = match action {
                    crate::app::ConfirmAction::DeleteInterval(id) => Some(Cmd::Delete(*id)),
                };
                model.mode = Mode::Normal;
                cmd
            } else {
                None
            }
        }
        Action::ConfirmNo => {
            if matches!(model.mode, Mode::Confirm { .. }) {
                model.mode = Mode::Normal;
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timew::Interval;
    use chrono::{TimeZone, Utc};

    fn iv(id: u32) -> Interval {
        Interval {
            id,
            start: Utc.with_ymd_and_hms(2026, 5, 26, 10, 0, 0).unwrap(),
            end: None,
            tags: vec![],
            annotation: None,
        }
    }

    fn model_with(n: usize) -> Model {
        let mut m = Model::default();
        m.intervals = (1..=n as u32).map(iv).collect();
        m
    }

    #[test]
    fn select_next_from_none_lands_on_zero() {
        let mut m = model_with(3);
        update(Msg::Action(Action::SelectNext), &mut m);
        assert_eq!(m.selected, Some(0));
    }

    #[test]
    fn select_next_advances_then_clamps() {
        let mut m = model_with(2);
        m.selected = Some(0);
        update(Msg::Action(Action::SelectNext), &mut m);
        assert_eq!(m.selected, Some(1));
        update(Msg::Action(Action::SelectNext), &mut m);
        assert_eq!(m.selected, Some(1));
    }

    #[test]
    fn select_prev_clamps_at_zero() {
        let mut m = model_with(2);
        m.selected = Some(0);
        update(Msg::Action(Action::SelectPrev), &mut m);
        assert_eq!(m.selected, Some(0));
    }

    #[test]
    fn select_first_last() {
        let mut m = model_with(5);
        update(Msg::Action(Action::SelectLast), &mut m);
        assert_eq!(m.selected, Some(4));
        update(Msg::Action(Action::SelectFirst), &mut m);
        assert_eq!(m.selected, Some(0));
    }

    #[test]
    fn navigation_no_op_on_empty() {
        let mut m = model_with(0);
        update(Msg::Action(Action::SelectNext), &mut m);
        assert_eq!(m.selected, None);
    }

    #[test]
    fn quit_sets_flag() {
        let mut m = model_with(0);
        update(Msg::Action(Action::Quit), &mut m);
        assert!(m.quit);
    }

    #[test]
    fn day_prev_decrements_and_refreshes() {
        let mut m = model_with(0);
        let cmd = update(Msg::Action(Action::DayPrev), &mut m);
        assert_eq!(m.day_offset, -1);
        assert!(matches!(cmd, Some(Cmd::Refresh { .. })));
    }

    #[test]
    fn toggle_period_flips_range() {
        use crate::app::RangeKind;
        let mut m = model_with(0);
        let cmd = update(Msg::Action(Action::TogglePeriod), &mut m);
        assert_eq!(m.range, RangeKind::Week);
        assert!(matches!(cmd, Some(Cmd::Refresh { range: RangeKind::Week })));
    }

    #[test]
    fn refresh_action_returns_refresh_cmd() {
        let mut m = model_with(0);
        let cmd = update(Msg::Action(Action::Refresh), &mut m);
        assert!(matches!(cmd, Some(Cmd::Refresh { .. })));
    }

    use crate::app::PromptKind;

    #[test]
    fn start_prompt_opens_empty_buffer() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        assert!(matches!(m.mode, Mode::Prompt { kind: PromptKind::Start, .. }));
        if let Mode::Prompt { buffer, .. } = &m.mode {
            assert_eq!(buffer, "");
        }
    }

    #[test]
    fn tag_prompt_uses_selected_id() {
        let mut m = model_with(3);
        m.selected = Some(1);
        update(Msg::Action(Action::TagPrompt), &mut m);
        match &m.mode {
            Mode::Prompt { kind: PromptKind::TagAdd { id }, .. } => assert_eq!(*id, 2),
            other => panic!("unexpected mode: {other:?}"),
        }
    }

    #[test]
    fn tag_prompt_noop_when_nothing_selected() {
        let mut m = model_with(3);
        m.selected = None;
        update(Msg::Action(Action::TagPrompt), &mut m);
        assert_eq!(m.mode, Mode::Normal);
    }

    #[test]
    fn search_prompt_prefills_with_current_search() {
        let mut m = model_with(0);
        m.search = "meet".into();
        update(Msg::Action(Action::SearchPrompt), &mut m);
        match &m.mode {
            Mode::Prompt { buffer, kind: PromptKind::Search, .. } => assert_eq!(buffer, "meet"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn help_then_close_returns_to_normal() {
        let mut m = model_with(0);
        update(Msg::Action(Action::Help), &mut m);
        assert_eq!(m.mode, Mode::Help);
        update(Msg::Action(Action::CloseOverlay), &mut m);
        assert_eq!(m.mode, Mode::Normal);
    }

    use crate::app::ConfirmAction;

    #[test]
    fn stop_returns_stop_cmd() {
        let mut m = model_with(0);
        let cmd = update(Msg::Action(Action::Stop), &mut m);
        assert_eq!(cmd, Some(Cmd::Stop));
    }

    #[test]
    fn continue_with_selection_uses_id() {
        let mut m = model_with(3);
        m.selected = Some(2);
        let cmd = update(Msg::Action(Action::Continue), &mut m);
        assert_eq!(cmd, Some(Cmd::ContinueAt(3)));
    }

    #[test]
    fn continue_without_selection_uses_last() {
        let mut m = model_with(3);
        m.selected = None;
        let cmd = update(Msg::Action(Action::Continue), &mut m);
        assert_eq!(cmd, Some(Cmd::ContinueLast));
    }

    #[test]
    fn delete_flow_opens_confirm_then_yes_emits_delete() {
        let mut m = model_with(3);
        m.selected = Some(0);
        update(Msg::Action(Action::DeletePrompt), &mut m);
        assert_eq!(m.mode, Mode::Confirm { action: ConfirmAction::DeleteInterval(1) });
        let cmd = update(Msg::Action(Action::ConfirmYes), &mut m);
        assert_eq!(cmd, Some(Cmd::Delete(1)));
        assert_eq!(m.mode, Mode::Normal);
    }

    #[test]
    fn confirm_no_returns_to_normal_without_cmd() {
        let mut m = model_with(3);
        m.selected = Some(0);
        update(Msg::Action(Action::DeletePrompt), &mut m);
        let cmd = update(Msg::Action(Action::ConfirmNo), &mut m);
        assert_eq!(cmd, None);
        assert_eq!(m.mode, Mode::Normal);
    }

    #[test]
    fn prompt_char_appends_to_buffer() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        update(Msg::PromptChar('h'), &mut m);
        update(Msg::PromptChar('i'), &mut m);
        if let Mode::Prompt { buffer, .. } = &m.mode {
            assert_eq!(buffer, "hi");
        } else {
            panic!();
        }
    }

    #[test]
    fn prompt_backspace_removes_last() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        update(Msg::PromptChar('a'), &mut m);
        update(Msg::PromptChar('b'), &mut m);
        update(Msg::PromptBackspace, &mut m);
        if let Mode::Prompt { buffer, .. } = &m.mode {
            assert_eq!(buffer, "a");
        }
    }

    #[test]
    fn prompt_delete_word_removes_last_word() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        for c in "foo bar ".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        update(Msg::PromptDeleteWord, &mut m);
        if let Mode::Prompt { buffer, .. } = &m.mode {
            assert_eq!(buffer, "foo ");
        }
    }

    #[test]
    fn prompt_submit_start_parses_tags_with_quotes() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        for c in r#""long tag" short"#.chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, Some(Cmd::Start(vec!["long tag".into(), "short".into()])));
        assert_eq!(m.mode, Mode::Normal);
    }

    #[test]
    fn prompt_submit_empty_start_is_no_op() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, None);
        assert_eq!(m.mode, Mode::Normal);
    }

    #[test]
    fn prompt_submit_search_updates_search_no_cmd() {
        let mut m = model_with(0);
        update(Msg::Action(Action::SearchPrompt), &mut m);
        update(Msg::PromptChar('x'), &mut m);
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, None);
        assert_eq!(m.search, "x");
    }

    #[test]
    fn prompt_cancel_drops_buffer_returns_normal() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        update(Msg::PromptChar('z'), &mut m);
        update(Msg::PromptCancel, &mut m);
        assert_eq!(m.mode, Mode::Normal);
    }

    use crate::timew::TimewError;

    #[test]
    fn refreshed_replaces_intervals_clears_pending() {
        let mut m = model_with(0);
        m.pending = true;
        update(Msg::Refreshed(vec![iv(7), iv(8)]), &mut m);
        assert_eq!(m.intervals.len(), 2);
        assert!(!m.pending);
    }

    #[test]
    fn refreshed_clamps_selection() {
        let mut m = model_with(5);
        m.selected = Some(4);
        update(Msg::Refreshed(vec![iv(1), iv(2)]), &mut m);
        assert_eq!(m.selected, Some(1));
    }

    #[test]
    fn refreshed_empty_clears_selection() {
        let mut m = model_with(3);
        m.selected = Some(0);
        update(Msg::Refreshed(vec![]), &mut m);
        assert_eq!(m.selected, None);
    }

    #[test]
    fn timew_done_ok_triggers_refresh() {
        let mut m = model_with(0);
        m.pending = true;
        let cmd = update(Msg::TimewDone(Ok("ok".into())), &mut m);
        assert!(matches!(cmd, Some(Cmd::Refresh { .. })));
        assert!(!m.pending);
    }

    #[test]
    fn timew_done_err_sets_toast_no_cmd() {
        let mut m = model_with(0);
        m.pending = true;
        let cmd = update(
            Msg::TimewDone(Err(TimewError::NonZeroExit {
                code: Some(2),
                stderr: "nothing tracked".into(),
            })),
            &mut m,
        );
        assert!(cmd.is_none());
        assert!(m.last_error.is_some());
        assert!(!m.pending);
    }

    #[test]
    fn auto_refresh_returns_refresh_with_current_range() {
        let mut m = model_with(0);
        m.range = crate::app::RangeKind::Week;
        let cmd = update(Msg::AutoRefresh, &mut m);
        assert!(matches!(
            cmd,
            Some(Cmd::Refresh { range: crate::app::RangeKind::Week })
        ));
    }

    #[test]
    fn prompt_left_moves_cursor_back() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        update(Msg::PromptChar('h'), &mut m);
        update(Msg::PromptChar('i'), &mut m);
        update(Msg::PromptLeft, &mut m);
        if let Mode::Prompt { cursor, buffer, .. } = &m.mode {
            assert_eq!(*cursor, 1);
            assert_eq!(buffer, "hi");
        } else {
            panic!();
        }
    }

    #[test]
    fn prompt_left_clamps_at_zero() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        update(Msg::PromptLeft, &mut m);
        update(Msg::PromptLeft, &mut m);
        if let Mode::Prompt { cursor, .. } = &m.mode {
            assert_eq!(*cursor, 0);
        }
    }

    #[test]
    fn prompt_right_clamps_at_end() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        update(Msg::PromptChar('a'), &mut m);
        update(Msg::PromptRight, &mut m);
        update(Msg::PromptRight, &mut m);
        if let Mode::Prompt { cursor, .. } = &m.mode {
            assert_eq!(*cursor, 1);
        }
    }

    #[test]
    fn prompt_home_end_jump_extremes() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        for c in "hello".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        update(Msg::PromptHome, &mut m);
        if let Mode::Prompt { cursor, .. } = &m.mode {
            assert_eq!(*cursor, 0);
        }
        update(Msg::PromptEnd, &mut m);
        if let Mode::Prompt { cursor, .. } = &m.mode {
            assert_eq!(*cursor, 5);
        }
    }

    #[test]
    fn prompt_insert_in_middle() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        for c in "ac".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        update(Msg::PromptLeft, &mut m);
        update(Msg::PromptChar('b'), &mut m);
        if let Mode::Prompt { buffer, cursor, .. } = &m.mode {
            assert_eq!(buffer, "abc");
            assert_eq!(*cursor, 2);
        }
    }

    #[test]
    fn prompt_backspace_in_middle() {
        let mut m = model_with(0);
        update(Msg::Action(Action::StartPrompt), &mut m);
        for c in "abc".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        update(Msg::PromptLeft, &mut m);  // cursor at 2 (between b and c)
        update(Msg::PromptBackspace, &mut m);
        if let Mode::Prompt { buffer, cursor, .. } = &m.mode {
            assert_eq!(buffer, "ac");
            assert_eq!(*cursor, 1);
        }
    }

    #[test]
    fn search_prompt_prefill_puts_cursor_at_end() {
        let mut m = model_with(0);
        m.search = "meet".into();
        update(Msg::Action(Action::SearchPrompt), &mut m);
        if let Mode::Prompt { cursor, buffer, .. } = &m.mode {
            assert_eq!(*cursor, 4);
            assert_eq!(buffer, "meet");
        }
    }

    #[test]
    fn untag_prompt_noop_when_no_selection() {
        let mut m = model_with(3);
        m.selected = None;
        update(Msg::Action(Action::UntagPrompt), &mut m);
        assert_eq!(m.mode, Mode::Normal);
    }

    #[test]
    fn untag_prompt_then_submit_emits_tag_remove() {
        let mut m = model_with(3);
        m.selected = Some(1);
        update(Msg::Action(Action::UntagPrompt), &mut m);
        for c in "old".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, Some(Cmd::TagRemove(2, "old".into())));
    }

    #[test]
    fn track_prompt_then_submit_parses_range_and_tags() {
        let mut m = model_with(0);
        update(Msg::Action(Action::TrackPrompt), &mut m);
        for c in "09:00-10:30 meeting CBF".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(
            cmd,
            Some(Cmd::Track {
                start: "09:00".into(),
                end: "10:30".into(),
                tags: vec!["meeting".into(), "CBF".into()],
            })
        );
    }

    #[test]
    fn track_prompt_accepts_spaces_around_dash() {
        let mut m = model_with(0);
        update(Msg::Action(Action::TrackPrompt), &mut m);
        for c in "09:00 - 10:30 a b".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(
            cmd,
            Some(Cmd::Track {
                start: "09:00".into(),
                end: "10:30".into(),
                tags: vec!["a".into(), "b".into()],
            })
        );
    }

    #[test]
    fn track_prompt_no_tags_ok() {
        let mut m = model_with(0);
        update(Msg::Action(Action::TrackPrompt), &mut m);
        for c in "09:00-10:30".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(
            cmd,
            Some(Cmd::Track {
                start: "09:00".into(),
                end: "10:30".into(),
                tags: vec![],
            })
        );
    }

    #[test]
    fn track_prompt_invalid_is_no_op() {
        let mut m = model_with(0);
        update(Msg::Action(Action::TrackPrompt), &mut m);
        for c in "garbage".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, None);
    }

    #[test]
    fn edit_prompt_move() {
        let mut m = model_with(3);
        m.selected = Some(0);
        update(Msg::Action(Action::EditPrompt), &mut m);
        for c in "move 14:00".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, Some(Cmd::MoveStart(1, "14:00".into())));
    }

    #[test]
    fn edit_prompt_shorten_lengthen() {
        let mut m = model_with(3);
        m.selected = Some(0);
        update(Msg::Action(Action::EditPrompt), &mut m);
        for c in "shorten 30min".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, Some(Cmd::Shorten(1, "30min".into())));

        update(Msg::Action(Action::EditPrompt), &mut m);
        for c in "lengthen 15min".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, Some(Cmd::Lengthen(1, "15min".into())));
    }

    #[test]
    fn edit_prompt_unknown_command_is_no_op() {
        let mut m = model_with(3);
        m.selected = Some(0);
        update(Msg::Action(Action::EditPrompt), &mut m);
        for c in "frobnicate 5min".chars() {
            update(Msg::PromptChar(c), &mut m);
        }
        let cmd = update(Msg::PromptSubmit, &mut m);
        assert_eq!(cmd, None);
    }
}
