use crate::app::{Model, Mode};
use crate::cmd::Cmd;
use crate::msg::{Action, Msg};

pub fn update(msg: Msg, model: &mut Model) -> Option<Cmd> {
    match msg {
        Msg::Action(a) => apply_action(a, model),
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
}
