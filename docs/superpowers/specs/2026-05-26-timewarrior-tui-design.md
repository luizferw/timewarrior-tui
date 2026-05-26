# timewarrior-tui — Design

**Date:** 2026-05-26
**Status:** Approved (brainstorming)
**Target version:** MVP / v0.1.0

## Goal

A terminal UI for [timewarrior](https://timewarrior.net/), in the spirit of `taskwarrior-tui`: a single-binary, keyboard-driven app for everyday time-tracking operations (start, stop, continue, tag, delete) with a live view of the day's intervals and current tracking session.

## Non-goals (v0.1.0)

- Reports / charts / summaries beyond the day/week interval list.
- Editing interval start/end times.
- Annotations (display only — no add/edit in MVP).
- Configuration viewer / editor.
- Hold/unhold, hints like `:month`, extensions.
- Multi-store or remote sync.

These are deferred to a later release ("Essencial + relatórios" scope).

## Stack and conventions

- **Language:** Rust (stable).
- **TUI:** `ratatui` + `crossterm`.
- **Serialization:** `serde` + `serde_json`.
- **Time:** `chrono` (UTC internally, local for display).
- **Arg splitting (prompt):** `shlex`.
- **Async model:** no `tokio`. Worker `std::thread` + `std::sync::mpsc` channel.
- **Integration with timew:** spawn the `timew` binary. Reads use `timew export <range>` (JSON); writes use direct subcommands (`start`, `stop`, `continue`, `tag`, `delete`).

## Architecture

Elm-style: `Model` + `Msg` + `update(Msg, &mut Model) -> Option<Cmd>` + `view(&Model)`. `update` is a pure function (apart from `&mut Model`) and is the primary unit-test surface.

### Module layout

```
timewarrior-tui/
├── Cargo.toml
├── README.md
└── src/
    ├── main.rs          # terminal setup/teardown, event loop, channel wiring
    ├── app.rs           # Model, Mode, AppState
    ├── update.rs        # update(Msg, &mut Model) -> Option<Cmd>
    ├── msg.rs           # enum Msg
    ├── cmd.rs           # enum Cmd + worker that executes them
    ├── timew/
    │   ├── mod.rs       # facade: list_day/list_week/start/stop/continue_last/tag_add/delete
    │   ├── exec.rs      # spawn timew, capture stdout/stderr, map exit code → Result
    │   └── model.rs     # struct Interval { id, start, end, tags, annotation }
    ├── view/
    │   ├── mod.rs       # dispatch by active view
    │   ├── intervals.rs # day/week table + tracking header + footer hints
    │   ├── tracking.rs  # "tracking now" header widget
    │   ├── prompt.rs    # input bar overlay
    │   └── help.rs      # keybinding overlay
    └── keymap.rs        # KeyEvent → Msg per Mode
```

### Runtime flow

1. `main.rs` sets up the alternate screen, raw mode, and a `crossterm` event poll.
2. Events become `Msg::KeyPressed(...)` / `Msg::Tick` / `Msg::Resize(...)`.
3. `update` mutates the `Model` and may return a `Cmd` (e.g. `RunTimew(args)` or `Refresh`).
4. A worker thread consumes `Cmd`s from an mpsc channel and posts results back as `Msg::TimewDone(Result<Output, TimewError>)` or `Msg::Refreshed(Vec<Interval>)`.
5. View renders from `Model` on every loop iteration.

### Model

```rust
pub struct Model {
    pub intervals: Vec<Interval>,     // current view's data
    pub range: Range,                 // Day | Week, with offset (today, today-1, ...)
    pub selected: Option<usize>,      // index into intervals
    pub tracking: Option<Interval>,   // active interval, if any
    pub mode: Mode,
    pub pending: bool,                // a Cmd is running
    pub last_error: Option<Toast>,    // shown in footer with TTL
    pub quit: bool,
}

pub enum Mode {
    Normal,
    Prompt { kind: PromptKind, buffer: String, cursor: usize },
    Confirm { action: ConfirmAction },
    Help,
}

pub enum PromptKind { Start, TagAdd { id: u32 }, Search }
pub enum ConfirmAction { DeleteInterval(u32) }
```

## Views (MVP)

### a) Intervals (default)

- Tracking header (1–2 lines): if active, shows tags + elapsed (live, 1s tick); otherwise "no active tracking".
- Table: columns `ID | Start | End | Duration | Tags`. Selected row highlighted. Long tag lists truncated with `…`.
- Footer: contextual hints (e.g. `s start | x stop | c continue | t tag | d delete | / search | w week | ? help | q quit`). When a `Cmd` is in flight, a small spinner replaces the leftmost hint.

### b) Prompt (overlay)

Single-line input bar pinned to the footer. Activated by `s`, `t`, `/`. `Enter` confirms, `Esc` cancels, `Ctrl-U` clears, `Ctrl-W` deletes word.

### c) Help (overlay)

Modal listing keybindings grouped (Navigation / Actions / Modes). Any key closes.

### Period

Starts at `:day`. `w` toggles to `:week`. `h` / `l` shift day-offset by -1/+1 when in `:day`. Range and offset compose into the `timew export` argument.

## Keybindings

### Normal

| Key | Action |
|---|---|
| `j` / `k` / `↓` / `↑` | move selection |
| `g` / `G` | first / last |
| `h` / `l` | day −1 / day +1 (when in `:day`) |
| `w` | toggle `:day` ↔ `:week` |
| `r` | manual refresh |
| `s` | start (opens prompt for tags) |
| `x` | stop current tracking |
| `c` | continue (last interval, or `@N` if a row is selected) |
| `t` | add tag to selected interval |
| `d` | delete selected (opens confirm) |
| `/` | filter by tag substring |
| `?` | help overlay |
| `q` / `Ctrl-C` | quit |

### Prompt

`Enter` confirms · `Esc` cancels · `Ctrl-U` clears · `Ctrl-W` deletes word.

### Confirm

`y` confirms · `n` / `Esc` cancels.

### Help

Any key closes.

## Data flow and integration with `timew`

### Reads (always JSON)

- `timew export :day` (or `:week`) → parsed with `serde_json` into `Vec<Interval>`.
- Refresh triggers: startup, after any successful write `Cmd`, manual `r`, and a slow background tick (15s) to catch external changes.

### Writes (direct subcommands)

| UI action | Command |
|---|---|
| start `<tags>` | `timew start <tags>` |
| stop | `timew stop` |
| continue (last) | `timew continue` |
| continue `@N` | `timew continue @N` |
| add tag `T` to `@N` | `timew tag @N T` |
| delete `@N` | `timew delete @N` |

IDs in JSON match timew's `@N` IDs (most recent first).

### Interval shape

```rust
pub struct Interval {
    pub id: u32,
    pub start: DateTime<Utc>,
    pub end: Option<DateTime<Utc>>,        // None = currently tracking
    pub tags: Vec<String>,
    pub annotation: Option<String>,
}
```

Dates parsed from timew's basic-ISO format `%Y%m%dT%H%M%SZ`. Stored as UTC, formatted in local time for display.

### Concurrency

A single worker thread owns command execution. While a `Cmd` is in flight, `Model.pending = true` (shows spinner). The result returns as `Msg::TimewDone(Result<Output, TimewError>)`. Errors set `last_error` (toast in footer, 3s TTL). Successful writes are followed by an automatic `Cmd::Refresh`.

## Errors and edge cases

### Categories

- **`timew` not on PATH** (probe at boot): fatal error screen with install instructions, exit 1.
- **`timew` exit ≠ 0**: stderr captured, first line shown as red toast (3s TTL); model unchanged.
- **Malformed JSON** (corrupted store or version drift): toast with parse error; intervals list cleared but app stays usable.
- **Empty period**: placeholder row "no intervals — press `s` to start tracking".

### Behavior

- **Start while tracking**: timew auto-stops the current; UI just refreshes.
- **Stop with nothing tracked**: timew errors; toast says "nothing being tracked".
- **Tags with spaces**: prompt accepts quotes (`"long tag" short`); `shlex` splits before argv.
- **Resize**: ratatui re-renders on resize event.
- **Long annotation / many tags**: truncated with `…` in the table. (Detail panel deferred.)

## Testing

### Unit (no TTY)

- `update.rs`: tables of `(Model, Msg) → (Model', Option<Cmd>)`. Covers every `Msg`: navigation, prompt open/close, mode transitions, applying `Refreshed(...)`, confirm flows. This is where ~80% of test value lives.
- `timew/model.rs`: parse fixture JSON (intervals with/without `end`, with annotation, empty tags, timezone variations).
- `keymap.rs`: table-driven `(Mode, KeyEvent) → Msg`.

### Integration

- `timew/exec.rs` against a real `timew` binary with an isolated store via `TIMEWARRIOR_DATA=$(mktemp -d)`. Each test sets up its own store, drives `start`/`stop`/`tag`/`delete` via the crate's API, and verifies through `timew export`.
- Gated by `#[ignore]` + feature `integration` so CI without `timew` is unaffected.

### Snapshot rendering (deferred)

Optional: `ratatui::backend::TestBackend` + `insta` for snapshot tests of `view` given a fixed `Model`. Worth adding once reports land.

### Out of scope for MVP

End-to-end event-loop tests and real thread spawning. Unit coverage of `update` + integration coverage of `timew/exec` is sufficient.

### Tooling

`cargo test` only. `insta` added later if/when we adopt snapshots. No filesystem mocks — temp stores are cheaper and more faithful.

## Open questions

None at design time. Deferred items (reports, edit, annotations write, detail panel) are tracked as v0.2.0 scope, not open questions.
