use crate::app::RangeKind;
use crate::msg::Msg;
use crate::timew;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cmd {
    Refresh { range: RangeKind },
    Start(Vec<String>),
    Stop,
    ContinueLast,
    ContinueAt(u32),
    TagAdd(u32, String),
    TagRemove(u32, String),
    Track { start: String, end: String, tags: Vec<String> },
    MoveStart(u32, String),
    Shorten(u32, String),
    Lengthen(u32, String),
    Delete(u32),
}

pub fn execute(cmd: Cmd) -> Msg {
    match cmd {
        Cmd::Refresh { range } => {
            let r = match range {
                RangeKind::Day => timew::Range::Day,
                RangeKind::Week => timew::Range::Week,
            };
            match timew::list(r) {
                Ok(v) => Msg::Refreshed(v),
                Err(e) => Msg::TimewDone(Err(e)),
            }
        }
        Cmd::Start(tags) => Msg::TimewDone(timew::start(&tags)),
        Cmd::Stop => Msg::TimewDone(timew::stop()),
        Cmd::ContinueLast => Msg::TimewDone(timew::continue_last()),
        Cmd::ContinueAt(id) => Msg::TimewDone(timew::continue_at(id)),
        Cmd::TagAdd(id, t) => Msg::TimewDone(timew::tag_add(id, &t)),
        Cmd::TagRemove(id, t) => Msg::TimewDone(timew::tag_remove(id, &t)),
        Cmd::Track { start, end, tags } => Msg::TimewDone(timew::track(&start, &end, &tags)),
        Cmd::MoveStart(id, when) => Msg::TimewDone(timew::move_start(id, &when)),
        Cmd::Shorten(id, dur) => Msg::TimewDone(timew::shorten(id, &dur)),
        Cmd::Lengthen(id, dur) => Msg::TimewDone(timew::lengthen(id, &dur)),
        Cmd::Delete(id) => Msg::TimewDone(timew::delete(id)),
    }
}
