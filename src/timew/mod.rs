pub mod exec;
pub mod model;

pub use exec::TimewError;
pub use model::Interval;

use exec::run_timew;

pub enum Range {
    Day,
    Week,
}

impl Range {
    fn as_arg(&self) -> &'static str {
        match self {
            Range::Day => ":day",
            Range::Week => ":week",
        }
    }
}

pub fn list(range: Range) -> Result<Vec<Interval>, TimewError> {
    let out = run_timew(&["export", range.as_arg()])?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(trimmed)?)
}

pub fn start(tags: &[String]) -> Result<String, TimewError> {
    let mut args = vec!["start"];
    for t in tags {
        args.push(t.as_str());
    }
    run_timew(&args)
}

pub fn stop() -> Result<String, TimewError> {
    run_timew(&["stop"])
}

pub fn continue_last() -> Result<String, TimewError> {
    run_timew(&["continue"])
}

pub fn continue_at(id: u32) -> Result<String, TimewError> {
    let at = format!("@{id}");
    run_timew(&["continue", &at])
}

pub fn tag_add(id: u32, tag: &str) -> Result<String, TimewError> {
    let at = format!("@{id}");
    run_timew(&["tag", &at, tag])
}

pub fn delete(id: u32) -> Result<String, TimewError> {
    let at = format!("@{id}");
    run_timew(&["delete", &at])
}

pub fn is_available() -> bool {
    !matches!(run_timew(&["--version"]), Err(TimewError::NotFound))
}
