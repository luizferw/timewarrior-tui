use crate::timew::{Interval, TimewError};
use crossterm::event::KeyEvent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    SelectNext,
    SelectPrev,
    SelectFirst,
    SelectLast,
    DayPrev,
    DayNext,
    TogglePeriod,
    Refresh,
    StartPrompt,
    Stop,
    Continue,
    TagPrompt,
    UntagPrompt,
    TrackPrompt,
    EditPrompt,
    DeletePrompt,
    SearchPrompt,
    Help,
    CloseOverlay,
    ConfirmYes,
    ConfirmNo,
}

#[derive(Debug)]
pub enum Msg {
    Key(KeyEvent),
    Action(Action),
    PromptChar(char),
    PromptBackspace,
    PromptClear,
    PromptDeleteWord,
    PromptLeft,
    PromptRight,
    PromptHome,
    PromptEnd,
    PromptSubmit,
    PromptCancel,
    Refreshed(Vec<Interval>),
    TimewDone(Result<String, TimewError>),
    Tick,
    AutoRefresh,
    Resize,
}
