use crate::timew::Interval;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeKind {
    Day,
    Week,
}

impl RangeKind {
    pub fn toggled(self) -> Self {
        match self {
            RangeKind::Day => RangeKind::Week,
            RangeKind::Week => RangeKind::Day,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptKind {
    Start,
    TagAdd { id: u32 },
    TagRemove { id: u32 },
    Track,
    Edit { id: u32 },
    Search,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    DeleteInterval(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Prompt {
        kind: PromptKind,
        buffer: String,
        cursor: usize,    // byte index into buffer (UTF-8 safe insertion / deletion)
    },
    Confirm {
        action: ConfirmAction,
    },
    Help,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub created: Instant,
}

#[derive(Debug, Default)]
pub struct Model {
    pub intervals: Vec<Interval>,
    pub range: RangeKind,
    pub day_offset: i32,
    pub selected: Option<usize>,
    pub mode: Mode,
    pub pending: bool,
    pub last_error: Option<Toast>,
    pub search: String,
    pub quit: bool,
}

impl Default for RangeKind {
    fn default() -> Self {
        RangeKind::Day
    }
}

impl Default for Mode {
    fn default() -> Self {
        Mode::Normal
    }
}

impl Model {
    pub fn tracking(&self) -> Option<&Interval> {
        self.intervals.iter().find(|i| i.end.is_none())
    }

    pub fn visible_intervals(&self) -> Vec<&Interval> {
        if self.search.is_empty() {
            self.intervals.iter().collect()
        } else {
            let s = self.search.to_lowercase();
            self.intervals
                .iter()
                .filter(|i| i.tags.iter().any(|t| t.to_lowercase().contains(&s)))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn iv(id: u32, end: bool, tags: &[&str]) -> Interval {
        Interval {
            id,
            start: Utc.with_ymd_and_hms(2026, 5, 26, 10, 0, 0).unwrap(),
            end: if end {
                Some(Utc.with_ymd_and_hms(2026, 5, 26, 11, 0, 0).unwrap())
            } else {
                None
            },
            tags: tags.iter().map(|s| s.to_string()).collect(),
            annotation: None,
        }
    }

    #[test]
    fn default_model_is_normal_day_no_selection() {
        let m = Model::default();
        assert_eq!(m.mode, Mode::Normal);
        assert_eq!(m.range, RangeKind::Day);
        assert_eq!(m.day_offset, 0);
        assert_eq!(m.selected, None);
        assert!(!m.quit);
    }

    #[test]
    fn tracking_finds_open_interval() {
        let mut m = Model::default();
        m.intervals = vec![iv(1, true, &["a"]), iv(2, false, &["b"])];
        assert_eq!(m.tracking().unwrap().id, 2);
    }

    #[test]
    fn visible_intervals_filters_by_search() {
        let mut m = Model::default();
        m.intervals = vec![iv(1, true, &["meeting"]), iv(2, true, &["coding"])];
        m.search = "meet".into();
        let v = m.visible_intervals();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].id, 1);
    }
}
