use crate::app::{Model, Mode};
use crate::cmd::Cmd;
use crate::msg::{Action, Msg};

pub fn update(msg: Msg, model: &mut Model) -> Option<Cmd> {
    match msg {
        Msg::Action(a) => apply_action(a, model),
        Msg::PromptChar(c) => {
            if let Mode::Prompt { buffer, .. } = &mut model.mode {
                buffer.push(c);
            }
            None
        }
        Msg::PromptBackspace => {
            if let Mode::Prompt { buffer, .. } = &mut model.mode {
                buffer.pop();
            }
            None
        }
        Msg::PromptClear => {
            if let Mode::Prompt { buffer, .. } = &mut model.mode {
                buffer.clear();
            }
            None
        }
        Msg::PromptDeleteWord => {
            if let Mode::Prompt { buffer, .. } = &mut model.mode {
                let trimmed = buffer.trim_end_matches(' ');
                let cut = trimmed.rfind(' ').map_or(0, |i| i + 1);
                buffer.truncate(cut);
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
        Mode::Prompt { kind, buffer } => (kind, buffer),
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
        crate::app::PromptKind::Search => {
            model.search = buffer;
            None
        }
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
            };
            None
        }
        Action::TagPrompt => {
            if let Some(id) = current_id(model) {
                model.mode = Mode::Prompt {
                    kind: crate::app::PromptKind::TagAdd { id },
                    buffer: String::new(),
                };
            }
            None
        }
        Action::SearchPrompt => {
            model.mode = Mode::Prompt {
                kind: crate::app::PromptKind::Search,
                buffer: model.search.clone(),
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
            Mode::Prompt { buffer, kind: PromptKind::Search } => assert_eq!(buffer, "meet"),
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
}
