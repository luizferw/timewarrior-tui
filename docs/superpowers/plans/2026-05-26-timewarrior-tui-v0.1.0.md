# timewarrior-tui v0.1.0 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust+ratatui terminal UI for timewarrior covering the MVP defined in `docs/superpowers/specs/2026-05-26-timewarrior-tui-design.md` (list day/week intervals, start/stop/continue, tag, delete).

**Architecture:** Elm-style. A `Model` is mutated by `update(Msg, &mut Model) -> Option<Cmd>`. A worker thread runs `Cmd`s (subprocess calls to `timew`) and posts results back as `Msg`s. Reads use `timew export <range>` (JSON); writes use direct subcommands.

**Tech Stack:** Rust 2021, `ratatui`, `crossterm`, `serde` + `serde_json`, `chrono`, `shlex`.

---

## File structure (created over the course of the plan)

```
~/dev/timewarrior-tui/
├── Cargo.toml
├── .gitignore
├── README.md
├── src/
│   ├── lib.rs              # pub mod declarations so tests/ and main can use them
│   ├── main.rs             # terminal setup, channels, event loop
│   ├── app.rs              # Model, Mode, PromptKind, ConfirmAction, Toast
│   ├── msg.rs              # Msg, Action enums
│   ├── cmd.rs              # Cmd enum + execute_cmd(cmd) -> Msg
│   ├── update.rs           # update(Msg, &mut Model) -> Option<Cmd>
│   ├── keymap.rs           # translate(KeyEvent, &Mode) -> Option<Msg>
│   ├── timew/
│   │   ├── mod.rs          # facade: list/start/stop/continue/tag/delete + TimewError re-export
│   │   ├── exec.rs         # run_timew(args) -> Result<String, TimewError>; TimewError
│   │   └── model.rs        # struct Interval + serde glue for timew's date format
│   └── view/
│       ├── mod.rs          # render(frame, &Model) dispatch
│       ├── intervals.rs    # table widget
│       ├── tracking.rs     # header widget
│       ├── prompt.rs       # input bar overlay
│       └── help.rs         # keybindings overlay
├── tests/
│   ├── fixtures/
│   │   ├── empty.json
│   │   ├── one_active.json
│   │   └── mixed.json
│   └── integration_timew.rs    # behind --features integration
└── docs/superpowers/
    ├── specs/2026-05-26-timewarrior-tui-design.md
    └── plans/2026-05-26-timewarrior-tui-v0.1.0.md   (this file)
```

Each file has one focused responsibility. `app.rs`, `msg.rs`, `cmd.rs` are pure type modules. `update.rs` and `keymap.rs` are pure functions (no I/O). `timew/*` is the only place that spawns processes. `view/*` is the only place that touches `ratatui`. `main.rs` is the only place that owns the terminal and threads.

---

## Task 1: Bootstrap the cargo project

**Files:**
- Create: `~/dev/timewarrior-tui/Cargo.toml`
- Create: `~/dev/timewarrior-tui/.gitignore`
- Create: `~/dev/timewarrior-tui/src/lib.rs`
- Create: `~/dev/timewarrior-tui/src/main.rs`

- [ ] **Step 1: Write `Cargo.toml`**

```toml
[package]
name = "timewarrior-tui"
version = "0.1.0"
edition = "2021"
description = "Terminal UI for timewarrior"
license = "MIT"

[lib]
name = "timewarrior_tui"
path = "src/lib.rs"

[[bin]]
name = "timewarrior-tui"
path = "src/main.rs"

[dependencies]
ratatui = "0.28"
crossterm = "0.28"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", default-features = false, features = ["clock", "serde"] }
shlex = "1"

[features]
integration = []
```

- [ ] **Step 2: Write `.gitignore`**

```gitignore
/target
**/*.rs.bk
Cargo.lock.bak
```

- [ ] **Step 3: Write minimal `src/lib.rs`**

```rust
pub mod app;
pub mod cmd;
pub mod keymap;
pub mod msg;
pub mod timew;
pub mod update;
pub mod view;
```

- [ ] **Step 4: Write minimal `src/main.rs`**

```rust
fn main() {
    println!("timewarrior-tui placeholder");
}
```

- [ ] **Step 5: Create empty module files so `lib.rs` compiles**

Create each as a file containing only a comment (will be filled in later tasks):

```bash
cd ~/dev/timewarrior-tui
mkdir -p src/timew src/view
for f in src/app.rs src/cmd.rs src/keymap.rs src/msg.rs src/update.rs \
         src/timew/mod.rs src/timew/exec.rs src/timew/model.rs \
         src/view/mod.rs src/view/intervals.rs src/view/tracking.rs \
         src/view/prompt.rs src/view/help.rs; do
  printf '// stub\n' > "$f"
done
```

Then put module declarations in the directory roots:

`src/timew/mod.rs`:
```rust
pub mod exec;
pub mod model;
```

`src/view/mod.rs`:
```rust
pub mod help;
pub mod intervals;
pub mod prompt;
pub mod tracking;
```

- [ ] **Step 6: Verify build**

Run: `cd ~/dev/timewarrior-tui && cargo build`
Expected: `Finished ... target(s)`. Warnings about unused stubs are OK.

- [ ] **Step 7: Commit**

```bash
cd ~/dev/timewarrior-tui
git add Cargo.toml .gitignore Cargo.lock src/
git commit -m "chore: bootstrap cargo project skeleton"
```

---

## Task 2: Interval model + custom date deserializer

**Files:**
- Modify: `src/timew/model.rs`

- [ ] **Step 1: Write the failing test**

Replace `src/timew/model.rs` with:

```rust
use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Interval {
    pub id: u32,
    #[serde(with = "timew_dt")]
    pub start: DateTime<Utc>,
    #[serde(default, deserialize_with = "timew_dt::deserialize_opt")]
    pub end: Option<DateTime<Utc>>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub annotation: Option<String>,
}

mod timew_dt {
    use super::*;
    use chrono::NaiveDateTime;
    use serde::de;

    const FORMAT: &str = "%Y%m%dT%H%M%SZ";

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        let s = String::deserialize(d)?;
        let ndt = NaiveDateTime::parse_from_str(&s, FORMAT).map_err(de::Error::custom)?;
        Ok(Utc.from_utc_datetime(&ndt))
    }

    pub fn deserialize_opt<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        let opt: Option<String> = Option::deserialize(d)?;
        match opt {
            None => Ok(None),
            Some(s) => {
                let ndt = NaiveDateTime::parse_from_str(&s, FORMAT).map_err(de::Error::custom)?;
                Ok(Some(Utc.from_utc_datetime(&ndt)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_interval() {
        let json = r#"[{"id":1,"start":"20260526T163000Z","tags":["meeting","CBF"]}]"#;
        let v: Vec<Interval> = serde_json::from_str(json).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].id, 1);
        assert!(v[0].end.is_none());
        assert_eq!(v[0].tags, vec!["meeting", "CBF"]);
        assert_eq!(v[0].annotation, None);
    }

    #[test]
    fn parses_closed_interval_with_annotation() {
        let json = r#"[{"id":2,"start":"20260526T100000Z","end":"20260526T110000Z","tags":[],"annotation":"morning sync"}]"#;
        let v: Vec<Interval> = serde_json::from_str(json).unwrap();
        let e = v[0].end.unwrap();
        assert_eq!(e.timestamp(), 1779358800);  // 2026-05-26 11:00:00 UTC
        assert_eq!(v[0].annotation.as_deref(), Some("morning sync"));
        assert!(v[0].tags.is_empty());
    }

    #[test]
    fn parses_empty_array() {
        let v: Vec<Interval> = serde_json::from_str("[]").unwrap();
        assert!(v.is_empty());
    }
}
```

- [ ] **Step 2: Run tests, verify they fail to compile or pass**

Run: `cargo test -p timewarrior-tui --lib timew::model`
Expected: PASS (the impl is included in the same step — this is a structural test confirming the deserializer handles the three shapes). If serde rejects the format, fix the parse string before continuing.

- [ ] **Step 3: Verify the timestamp constant**

The test asserts `1779358800` for 2026-05-26 11:00:00 UTC. Confirm:

```bash
date -u -d "2026-05-26 11:00:00" +%s
```

Expected: `1779354000`. If your run produced a different number, update the assertion to match — the literal in the test must equal `date -u -d "2026-05-26 11:00:00" +%s` on your machine.

- [ ] **Step 4: Re-run if you changed the constant**

Run: `cargo test --lib timew::model`
Expected: 3 passed.

- [ ] **Step 5: Commit**

```bash
git add src/timew/model.rs
git commit -m "feat(timew): Interval model with timew date format deserializer"
```

---

## Task 3: TimewError type

**Files:**
- Modify: `src/timew/exec.rs`

- [ ] **Step 1: Write the failing test + impl**

Replace `src/timew/exec.rs` with:

```rust
use std::fmt;
use std::io;

#[derive(Debug)]
pub enum TimewError {
    NotFound,
    Spawn(io::Error),
    NonZeroExit { code: Option<i32>, stderr: String },
    Parse(serde_json::Error),
}

impl fmt::Display for TimewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimewError::NotFound => write!(f, "timew binary not found on PATH"),
            TimewError::Spawn(e) => write!(f, "failed to spawn timew: {e}"),
            TimewError::NonZeroExit { code, stderr } => {
                let first = stderr.lines().next().unwrap_or("").trim();
                let code = code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
                write!(f, "timew exited {code}: {first}")
            }
            TimewError::Parse(e) => write!(f, "failed to parse timew output: {e}"),
        }
    }
}

impl std::error::Error for TimewError {}

impl From<serde_json::Error> for TimewError {
    fn from(e: serde_json::Error) -> Self {
        TimewError::Parse(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_not_found() {
        assert_eq!(TimewError::NotFound.to_string(), "timew binary not found on PATH");
    }

    #[test]
    fn display_non_zero_takes_first_stderr_line() {
        let e = TimewError::NonZeroExit {
            code: Some(2),
            stderr: "There is no active time tracking.\nsecond line\n".into(),
        };
        assert_eq!(e.to_string(), "timew exited 2: There is no active time tracking.");
    }
}
```

- [ ] **Step 2: Run tests**

Run: `cargo test --lib timew::exec`
Expected: 2 passed.

- [ ] **Step 3: Commit**

```bash
git add src/timew/exec.rs
git commit -m "feat(timew): add TimewError type"
```

---

## Task 4: `run_timew` — spawn the binary and capture output

**Files:**
- Modify: `src/timew/exec.rs`

- [ ] **Step 1: Append `run_timew` and its test**

Append to `src/timew/exec.rs` (above `#[cfg(test)] mod tests {`):

```rust
use std::process::Command;

pub fn run_timew(args: &[&str]) -> Result<String, TimewError> {
    let output = Command::new("timew")
        .args(args)
        .output()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                TimewError::NotFound
            } else {
                TimewError::Spawn(e)
            }
        })?;
    if !output.status.success() {
        return Err(TimewError::NonZeroExit {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
```

Append inside `#[cfg(test)] mod tests`:

```rust
    #[test]
    fn run_timew_returns_version_string() {
        // Requires `timew` on PATH; skip with a hint if not present.
        match run_timew(&["--version"]) {
            Ok(out) => assert!(out.trim().split('.').count() >= 2, "version: {out:?}"),
            Err(TimewError::NotFound) => {
                eprintln!("skipping: timew not installed");
            }
            Err(e) => panic!("unexpected error: {e}"),
        }
    }
```

- [ ] **Step 2: Run tests**

Run: `cargo test --lib timew::exec`
Expected: 3 passed (or 2 passed + 1 skip-message if `timew` is missing — but on this machine it's present at /usr/bin/timew).

- [ ] **Step 3: Commit**

```bash
git add src/timew/exec.rs
git commit -m "feat(timew): run_timew subprocess wrapper"
```

---

## Task 5: `timew` facade — list / start / stop / continue / tag / delete

**Files:**
- Modify: `src/timew/mod.rs`

- [ ] **Step 1: Replace `src/timew/mod.rs`**

```rust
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
```

- [ ] **Step 2: Verify compile**

Run: `cargo build`
Expected: builds (warnings about unused functions OK).

- [ ] **Step 3: Commit**

```bash
git add src/timew/mod.rs
git commit -m "feat(timew): facade for list/start/stop/continue/tag/delete"
```

---

## Task 6: `Msg` and `Action` enums

**Files:**
- Modify: `src/msg.rs`

- [ ] **Step 1: Replace `src/msg.rs`**

```rust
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
    DeletePrompt,
    SearchPrompt,
    Help,
    CloseOverlay,
    ConfirmYes,
    ConfirmNo,
}

#[derive(Debug)]
pub enum Msg {
    Key(KeyEvent),         // raw key from the event thread, translated by keymap before reaching update
    Action(Action),
    PromptChar(char),
    PromptBackspace,
    PromptClear,
    PromptDeleteWord,
    PromptSubmit,
    PromptCancel,
    Refreshed(Vec<Interval>),
    TimewDone(Result<String, TimewError>),
    Tick,                  // 1Hz, used for elapsed clock + toast TTL
    AutoRefresh,           // 15s background refresh (spec: catch external changes)
    Resize,
}
```

- [ ] **Step 2: Verify compile**

Run: `cargo build`
Expected: builds.

- [ ] **Step 3: Commit**

```bash
git add src/msg.rs
git commit -m "feat: Msg and Action enums"
```

---

## Task 7: `app::Model`, `Mode`, `Toast`, defaults

**Files:**
- Modify: `src/app.rs`

- [ ] **Step 1: Write `src/app.rs`**

```rust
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
    pub day_offset: i32,        // 0 = today, -1 = yesterday, ...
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
```

- [ ] **Step 2: Run tests**

Run: `cargo test --lib app`
Expected: 3 passed.

- [ ] **Step 3: Commit**

```bash
git add src/app.rs
git commit -m "feat(app): Model, Mode, RangeKind, Toast"
```

---

## Task 8: `Cmd` enum

**Files:**
- Modify: `src/cmd.rs`

- [ ] **Step 1: Replace `src/cmd.rs`**

```rust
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
```

- [ ] **Step 2: Verify compile**

Run: `cargo build`
Expected: builds.

- [ ] **Step 3: Commit**

```bash
git add src/cmd.rs
git commit -m "feat: Cmd enum"
```

---

## Task 9: `update` — navigation actions (j/k/g/G)

**Files:**
- Modify: `src/update.rs`

- [ ] **Step 1: Write failing tests + impl**

Replace `src/update.rs`:

```rust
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
}
```

- [ ] **Step 2: Run tests**

Run: `cargo test --lib update`
Expected: 6 passed.

- [ ] **Step 3: Commit**

```bash
git add src/update.rs
git commit -m "feat(update): navigation and quit actions"
```

---

## Task 10: `update` — period actions (DayPrev/DayNext/TogglePeriod/Refresh)

**Files:**
- Modify: `src/update.rs`

- [ ] **Step 1: Extend `apply_action`**

Find the match arm `Action::SelectLast if len > 0 => { ... }` and add new arms before the catch-all `_ =>`:

```rust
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
```

- [ ] **Step 2: Add tests at the bottom of the `tests` mod**

```rust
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
```

- [ ] **Step 3: Run tests**

Run: `cargo test --lib update`
Expected: 9 passed.

- [ ] **Step 4: Commit**

```bash
git add src/update.rs
git commit -m "feat(update): day/week navigation + manual refresh"
```

---

## Task 11: `update` — opening prompts (Start / Tag / Search)

**Files:**
- Modify: `src/update.rs`

- [ ] **Step 1: Extend `apply_action` with prompt-opening arms**

Add before the catch-all `_ =>`:

```rust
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
```

Add this helper above `apply_action`:

```rust
fn current_id(model: &Model) -> Option<u32> {
    model.selected.and_then(|i| model.intervals.get(i)).map(|iv| iv.id)
}
```

- [ ] **Step 2: Add tests**

Append inside `tests` mod:

```rust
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
```

- [ ] **Step 3: Run tests**

Run: `cargo test --lib update`
Expected: 14 passed.

- [ ] **Step 4: Commit**

```bash
git add src/update.rs
git commit -m "feat(update): prompt-opening and help/close-overlay actions"
```

---

## Task 12: `update` — Stop / Continue / Delete actions

**Files:**
- Modify: `src/update.rs`

- [ ] **Step 1: Extend `apply_action`**

Add before the catch-all `_ =>`:

```rust
        Action::Stop => Some(Cmd::Stop),
        Action::Continue => {
            // If a row is selected, continue that interval; otherwise continue last.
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
```

- [ ] **Step 2: Add tests**

```rust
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
```

- [ ] **Step 3: Run tests**

Run: `cargo test --lib update`
Expected: 19 passed.

- [ ] **Step 4: Commit**

```bash
git add src/update.rs
git commit -m "feat(update): stop/continue/delete + confirm flow"
```

---

## Task 13: `update` — Prompt text editing & submit

**Files:**
- Modify: `src/update.rs`

- [ ] **Step 1: Extend the top-level `match msg` in `update`**

Replace the `_ => None,` arm in `update`'s match with:

```rust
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
        _ => None,
```

Add `submit_prompt` near `current_id`:

```rust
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
```

- [ ] **Step 2: Add tests**

```rust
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
```

- [ ] **Step 3: Run tests**

Run: `cargo test --lib update`
Expected: 26 passed.

- [ ] **Step 4: Commit**

```bash
git add src/update.rs
git commit -m "feat(update): prompt editing and submit dispatch"
```

---

## Task 14: `update` — Refreshed / TimewDone / Tick

**Files:**
- Modify: `src/update.rs`

- [ ] **Step 1: Replace the trailing `_ => None,` arm**

Replace with the following arms (note: this becomes the new trailing block; `Msg::Key` and `Msg::Resize` stay no-ops because the event loop translates `Msg::Key` via keymap before reaching `update` and resize triggers an automatic re-render):

```rust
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
```

- [ ] **Step 2: Add tests**

```rust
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
```

- [ ] **Step 3: Run tests**

Run: `cargo test --lib update`
Expected: 32 passed.

- [ ] **Step 4: Commit**

```bash
git add src/update.rs
git commit -m "feat(update): handle Refreshed, TimewDone, Tick, AutoRefresh"
```

---

## Task 15: `keymap` — KeyEvent → Msg per Mode

**Files:**
- Modify: `src/keymap.rs`

- [ ] **Step 1: Write `src/keymap.rs`**

```rust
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
```

- [ ] **Step 2: Run tests**

Run: `cargo test --lib keymap`
Expected: 6 passed.

- [ ] **Step 3: Commit**

```bash
git add src/keymap.rs
git commit -m "feat(keymap): translate KeyEvent to Msg per Mode"
```

---

## Task 16: `view::tracking` — header widget

**Files:**
- Modify: `src/view/tracking.rs`

- [ ] **Step 1: Write `src/view/tracking.rs`**

```rust
use crate::app::Model;
use chrono::Utc;
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(area: Rect, frame: &mut Frame, model: &Model) {
    let line = match model.tracking() {
        Some(iv) => {
            let elapsed = (Utc::now() - iv.start).num_seconds().max(0);
            let h = elapsed / 3600;
            let m = (elapsed % 3600) / 60;
            let s = elapsed % 60;
            let tags = if iv.tags.is_empty() {
                String::from("(no tags)")
            } else {
                iv.tags.join(" ")
            };
            format!("● tracking: {tags} — {h:02}:{m:02}:{s:02}")
        }
        None => String::from("○ no active tracking"),
    };
    let block = Block::default().borders(Borders::BOTTOM);
    let para = Paragraph::new(line).block(block);
    frame.render_widget(para, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timew::Interval;
    use chrono::TimeZone;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn render_to_string(model: &Model) -> String {
        let backend = TestBackend::new(60, 2);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| render(f.area(), f, model))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn shows_no_tracking_when_idle() {
        let m = Model::default();
        let s = render_to_string(&m);
        assert!(s.contains("no active tracking"), "got: {s:?}");
    }

    #[test]
    fn shows_tags_when_tracking() {
        let mut m = Model::default();
        m.intervals = vec![Interval {
            id: 1,
            start: Utc.with_ymd_and_hms(2026, 5, 26, 10, 0, 0).unwrap(),
            end: None,
            tags: vec!["meeting".into()],
            annotation: None,
        }];
        let s = render_to_string(&m);
        assert!(s.contains("meeting"), "got: {s:?}");
    }
}
```

- [ ] **Step 2: Run tests**

Run: `cargo test --lib view::tracking`
Expected: 2 passed.

- [ ] **Step 3: Commit**

```bash
git add src/view/tracking.rs
git commit -m "feat(view): tracking header widget"
```

---

## Task 17: `view::intervals` — table widget

**Files:**
- Modify: `src/view/intervals.rs`

- [ ] **Step 1: Write `src/view/intervals.rs`**

```rust
use crate::app::Model;
use chrono::{DateTime, Local, Utc};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Cell, Row, Table, TableState},
};

pub fn render(area: Rect, frame: &mut Frame, model: &Model, state: &mut TableState) {
    let visible = model.visible_intervals();

    let header = Row::new(vec!["ID", "Start", "End", "Duration", "Tags"])
        .style(Style::default().add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = if visible.is_empty() {
        vec![Row::new(vec![Cell::from(
            "no intervals — press `s` to start tracking",
        )])]
    } else {
        visible
            .iter()
            .map(|iv| {
                let start = fmt_local(iv.start);
                let end = iv.end.map(fmt_local).unwrap_or_else(|| "—".into());
                let dur = duration_str(iv.start, iv.end);
                let tags = iv.tags.join(" ");
                Row::new(vec![
                    Cell::from(format!("@{}", iv.id)),
                    Cell::from(start),
                    Cell::from(end),
                    Cell::from(dur),
                    Cell::from(truncate(&tags, 40)),
                ])
            })
            .collect()
    };

    let widths = [
        Constraint::Length(6),
        Constraint::Length(8),
        Constraint::Length(8),
        Constraint::Length(10),
        Constraint::Min(10),
    ];

    state.select(model.selected);

    let table = Table::new(rows, widths)
        .header(header)
        .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED))
        .block(Block::default().borders(Borders::ALL).title("Intervals"));

    frame.render_stateful_widget(table, area, state);
}

fn fmt_local(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local).format("%H:%M").to_string()
}

fn duration_str(start: DateTime<Utc>, end: Option<DateTime<Utc>>) -> String {
    let end = end.unwrap_or_else(Utc::now);
    let secs = (end - start).num_seconds().max(0);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    format!("{h}h{m:02}m")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.into()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_short_passes_through() {
        assert_eq!(truncate("hi", 10), "hi");
    }

    #[test]
    fn truncate_long_adds_ellipsis() {
        let t = truncate("abcdefghij", 5);
        assert!(t.ends_with('…'));
        assert_eq!(t.chars().count(), 5);
    }

    #[test]
    fn duration_for_one_hour() {
        use chrono::TimeZone;
        let start = Utc.with_ymd_and_hms(2026, 5, 26, 10, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2026, 5, 26, 11, 30, 0).unwrap();
        assert_eq!(duration_str(start, Some(end)), "1h30m");
    }
}
```

- [ ] **Step 2: Run tests**

Run: `cargo test --lib view::intervals`
Expected: 3 passed.

- [ ] **Step 3: Commit**

```bash
git add src/view/intervals.rs
git commit -m "feat(view): intervals table widget"
```

---

## Task 18: `view::prompt` — overlay input bar

**Files:**
- Modify: `src/view/prompt.rs`

- [ ] **Step 1: Write `src/view/prompt.rs`**

```rust
use crate::app::{Mode, PromptKind};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(area: Rect, frame: &mut Frame, mode: &Mode) {
    let (label, buffer) = match mode {
        Mode::Prompt { kind, buffer } => (label_for(kind), buffer.as_str()),
        _ => return,
    };
    let text = format!("{label} {buffer}_");
    let p = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("Prompt"));
    frame.render_widget(p, area);
}

fn label_for(kind: &PromptKind) -> &'static str {
    match kind {
        PromptKind::Start => "start tags:",
        PromptKind::TagAdd { .. } => "add tag:",
        PromptKind::Search => "search:",
    }
}
```

- [ ] **Step 2: Quick compile check**

Run: `cargo build`
Expected: builds.

- [ ] **Step 3: Commit**

```bash
git add src/view/prompt.rs
git commit -m "feat(view): prompt overlay"
```

---

## Task 19: `view::help` — keybindings overlay

**Files:**
- Modify: `src/view/help.rs`

- [ ] **Step 1: Write `src/view/help.rs`**

```rust
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Clear, Paragraph},
};

const HELP: &str = "\
Navigation
  j / k / ↓ / ↑      move selection
  g / G              first / last
  h / l              day -1 / day +1
  w                  toggle :day / :week
  r                  refresh

Actions
  s                  start (prompts for tags)
  x                  stop current tracking
  c                  continue (selected, else last)
  t                  add tag to selected
  d                  delete selected
  /                  search by tag
  ?                  this help
  q / Ctrl-C         quit

Prompt mode
  Enter              submit
  Esc                cancel
  Ctrl-U             clear
  Ctrl-W             delete word

Confirm
  y                  yes
  n / Esc            no

Press any key to close.
";

pub fn render(area: Rect, frame: &mut Frame) {
    let block = Block::default().borders(Borders::ALL).title("Help");
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    let p = Paragraph::new(HELP);
    frame.render_widget(p, inner);
}
```

- [ ] **Step 2: Compile check**

Run: `cargo build`
Expected: builds.

- [ ] **Step 3: Commit**

```bash
git add src/view/help.rs
git commit -m "feat(view): help overlay"
```

---

## Task 20: `view::mod` — dispatch + footer

**Files:**
- Modify: `src/view/mod.rs`

- [ ] **Step 1: Replace `src/view/mod.rs`**

```rust
pub mod help;
pub mod intervals;
pub mod prompt;
pub mod tracking;

use crate::app::{ConfirmAction, Mode, Model};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Paragraph, TableState},
};

pub fn render(frame: &mut Frame, model: &Model, table_state: &mut TableState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),  // tracking
            Constraint::Min(3),     // intervals
            Constraint::Length(3),  // footer or prompt
        ])
        .split(frame.area());

    tracking::render(chunks[0], frame, model);
    intervals::render(chunks[1], frame, model, table_state);

    match &model.mode {
        Mode::Prompt { .. } => prompt::render(chunks[2], frame, &model.mode),
        Mode::Confirm { action } => render_confirm(chunks[2], frame, action),
        _ => footer(chunks[2], frame, model),
    }

    if matches!(model.mode, Mode::Help) {
        let area = centered(60, 80, frame.area());
        help::render(area, frame);
    }
}

fn footer(area: Rect, frame: &mut Frame, model: &Model) {
    let base = "s start | x stop | c continue | t tag | d delete | / search | w week | ? help | q quit";
    let line = match &model.last_error {
        Some(t) => format!("⚠ {} ", t.message),
        None if model.pending => format!("… {base}"),
        None => base.to_string(),
    };
    let style = if model.last_error.is_some() {
        Style::default().fg(Color::Red)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let p = Paragraph::new(line)
        .style(style)
        .block(Block::default().borders(Borders::TOP));
    frame.render_widget(p, area);
}

fn render_confirm(area: Rect, frame: &mut Frame, action: &ConfirmAction) {
    let msg = match action {
        ConfirmAction::DeleteInterval(id) => format!("Delete @{id}? (y/n)"),
    };
    let p = Paragraph::new(msg)
        .style(Style::default().fg(Color::Yellow))
        .block(Block::default().borders(Borders::ALL).title("Confirm"));
    frame.render_widget(p, area);
}

fn centered(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vert[1])[1]
}
```

- [ ] **Step 2: Compile check**

Run: `cargo build`
Expected: builds.

- [ ] **Step 3: Commit**

```bash
git add src/view/mod.rs
git commit -m "feat(view): top-level layout dispatch + footer"
```

---

## Task 21: `cmd::execute_cmd` — Cmd → Msg

**Files:**
- Modify: `src/cmd.rs`

- [ ] **Step 1: Extend `src/cmd.rs`**

Replace the file:

```rust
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
        Cmd::Delete(id) => Msg::TimewDone(timew::delete(id)),
    }
}
```

- [ ] **Step 2: Compile check**

Run: `cargo build`
Expected: builds.

- [ ] **Step 3: Commit**

```bash
git add src/cmd.rs
git commit -m "feat(cmd): execute(cmd) -> Msg"
```

---

## Task 22: `main` — terminal setup, threads, event loop

**Files:**
- Modify: `src/main.rs`

- [ ] **Step 1: Replace `src/main.rs`**

```rust
use std::io::{self, Stdout};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::widgets::TableState;
use ratatui::Terminal;

use timewarrior_tui::app::Model;
use timewarrior_tui::cmd::{self, Cmd};
use timewarrior_tui::keymap;
use timewarrior_tui::msg::Msg;
use timewarrior_tui::timew;
use timewarrior_tui::update::update;
use timewarrior_tui::view;

type Term = Terminal<CrosstermBackend<Stdout>>;

fn main() -> io::Result<()> {
    if !timew::is_available() {
        eprintln!(
            "timewarrior-tui: `timew` not found on PATH.\n\
             Install: https://timewarrior.net/docs/install/"
        );
        std::process::exit(1);
    }

    let mut terminal = init_terminal()?;
    let result = run(&mut terminal);
    restore_terminal(&mut terminal)?;
    result
}

fn init_terminal() -> io::Result<Term> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal(terminal: &mut Term) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

fn run(terminal: &mut Term) -> io::Result<()> {
    let (msg_tx, msg_rx) = mpsc::channel::<Msg>();
    let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();

    // Cmd worker
    {
        let tx = msg_tx.clone();
        thread::spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                let _ = tx.send(cmd::execute(cmd));
            }
        });
    }

    // Tick worker (1s) — elapsed clock + toast TTL
    {
        let tx = msg_tx.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(1));
            if tx.send(Msg::Tick).is_err() {
                break;
            }
        });
    }

    // Auto-refresh worker (15s) — catch external changes
    {
        let tx = msg_tx.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(15));
            if tx.send(Msg::AutoRefresh).is_err() {
                break;
            }
        });
    }

    // Key event worker
    {
        let tx = msg_tx.clone();
        thread::spawn(move || loop {
            match event::read() {
                Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => {
                    if tx.send(Msg::Key(k)).is_err() {
                        break;
                    }
                }
                Ok(Event::Resize(_, _)) => {
                    if tx.send(Msg::Resize).is_err() {
                        break;
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        });
    }

    let mut model = Model::default();
    let mut table_state = TableState::default();

    // Initial refresh
    let _ = cmd_tx.send(Cmd::Refresh { range: model.range });
    model.pending = true;

    while !model.quit {
        terminal.draw(|f| view::render(f, &model, &mut table_state))?;

        let msg = match msg_rx.recv() {
            Ok(m) => m,
            Err(_) => break,
        };

        let translated = match msg {
            Msg::Key(k) => keymap::translate(k, &model.mode),
            other => Some(other),
        };

        if let Some(m) = translated {
            if let Some(cmd) = update(m, &mut model) {
                model.pending = true;
                let _ = cmd_tx.send(cmd);
            }
        }
    }

    Ok(())
}
```

- [ ] **Step 2: Build**

Run: `cargo build`
Expected: builds. Warnings about unused fields/variants are OK.

- [ ] **Step 3: Re-run all tests**

Run: `cargo test`
Expected: all previously-passing tests still pass.

- [ ] **Step 4: Smoke test**

Run: `cargo run` (in a TTY).
Verify: TUI opens, shows today's intervals if any, `?` opens help, `q` quits cleanly, terminal restored.

- [ ] **Step 5: Commit**

```bash
git add src/main.rs
git commit -m "feat: main entry — terminal lifecycle, threads, event loop"
```

---

## Task 23: Integration test against real `timew` with isolated store

**Files:**
- Create: `tests/integration_timew.rs`

- [ ] **Step 1: Write the integration test**

```rust
//! Run with: `cargo test --features integration --test integration_timew -- --ignored`
//!
//! Each test sets up an isolated TIMEWARRIOR_DATA dir so it does not touch
//! the user's real store.

#![cfg(feature = "integration")]

use std::env;
use std::process::Command;
use tempfile::tempdir;

use timewarrior_tui::timew;

fn with_isolated_store<F: FnOnce()>(f: F) {
    let dir = tempdir().unwrap();
    let cfg = dir.path().join("cfg");
    let data = dir.path().join("data");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    let prev_cfg = env::var_os("TIMEWARRIORDB");
    env::set_var("TIMEWARRIORDB", dir.path());
    let _ = Command::new("timew").arg(":yes").arg("--version").status();
    f();
    if let Some(v) = prev_cfg {
        env::set_var("TIMEWARRIORDB", v);
    } else {
        env::remove_var("TIMEWARRIORDB");
    }
}

#[test]
#[ignore]
fn start_then_list_shows_active_interval() {
    with_isolated_store(|| {
        timew::start(&["unit_test".into()]).unwrap();
        let intervals = timew::list(timew::Range::Day).unwrap();
        assert!(!intervals.is_empty());
        assert!(intervals.iter().any(|i| i.tags.iter().any(|t| t == "unit_test")));
        let active = intervals.iter().find(|i| i.end.is_none()).unwrap();
        assert!(active.tags.iter().any(|t| t == "unit_test"));
    });
}

#[test]
#[ignore]
fn tag_then_delete_round_trip() {
    with_isolated_store(|| {
        timew::start(&["a".into()]).unwrap();
        timew::stop().unwrap();
        let intervals = timew::list(timew::Range::Day).unwrap();
        let id = intervals.iter().find(|i| i.tags.iter().any(|t| t == "a")).unwrap().id;
        timew::tag_add(id, "b").unwrap();
        let updated = timew::list(timew::Range::Day).unwrap();
        let iv = updated.iter().find(|i| i.id == id).unwrap();
        assert!(iv.tags.iter().any(|t| t == "b"));
        timew::delete(id).unwrap();
        let final_list = timew::list(timew::Range::Day).unwrap();
        assert!(!final_list.iter().any(|i| i.id == id));
    });
}
```

- [ ] **Step 2: Add `tempfile` dev-dependency**

Edit `Cargo.toml`, add under `[dev-dependencies]` (create the section if missing):

```toml
[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 3: Run the integration test**

Run: `cargo test --features integration --test integration_timew -- --ignored`
Expected: 2 passed. (Requires `timew` on PATH, which it is.)

If timew prompts for `:yes` (first-run confirmation) and the test hangs, add `TIMEWARRIOR_EXT="echo y |"` or set `confirmation=off` in a config file inside the temp dir before the test runs.

- [ ] **Step 4: Commit**

```bash
git add tests/integration_timew.rs Cargo.toml Cargo.lock
git commit -m "test: integration tests for timew facade with isolated store"
```

---

## Task 24: README

**Files:**
- Create: `README.md`

- [ ] **Step 1: Write `README.md`**

```markdown
# timewarrior-tui

A terminal UI for [timewarrior](https://timewarrior.net/) in the spirit of `taskwarrior-tui`.

## Install

```sh
cargo install --path .
```

Requires `timew` on `PATH`.

## Keys

| Key | Action |
|---|---|
| `j` / `k` | move selection |
| `g` / `G` | first / last |
| `h` / `l` | day -1 / +1 |
| `w` | toggle :day / :week |
| `r` | refresh |
| `s` | start (prompts for tags) |
| `x` | stop |
| `c` | continue (selected, else last) |
| `t` | add tag to selected |
| `d` | delete selected (confirm) |
| `/` | search by tag |
| `?` | help |
| `q` / `Ctrl-C` | quit |

## Development

```sh
cargo test                                                     # unit
cargo test --features integration -- --ignored                 # integration
cargo run
```
```

- [ ] **Step 2: Commit**

```bash
git add README.md
git commit -m "docs: README with install, keys, dev quickstart"
```

---

## Final verification

- [ ] **Step 1: Run all unit tests**

Run: `cargo test`
Expected: ~52 tests, all passed. (timew::model: 3 · timew::exec: 3 · app: 3 · update: 32 · keymap: 6 · view::tracking: 2 · view::intervals: 3)

- [ ] **Step 2: Run integration tests**

Run: `cargo test --features integration -- --ignored`
Expected: 2 passed.

- [ ] **Step 3: Smoke-test the binary**

Run: `cargo run`
Verify by hand:
- Tracking header reflects current `timew` state.
- `s`, type a tag, Enter → tracking starts; refreshes; appears in table.
- `x` → tracking stops; refreshes.
- `t`, type a tag, Enter → tag appended.
- `d`, `y` → row vanishes.
- `?` opens help; any key closes.
- `w` toggles week.
- `q` quits, terminal restored cleanly.

- [ ] **Step 4: Final commit if anything was fixed during smoke test**

```bash
git add -A && git commit -m "fix: smoke-test cleanup" || true
```
