use crate::app::RangeKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    Refresh { range: RangeKind },
    Start(Vec<String>),
    Stop,
    ContinueLast,
    ContinueAt(u32),
    TagAdd(u32, String),
    Delete(u32),
}
