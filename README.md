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
| `T` | untag (remove tag) from selected |
| `n` | new retroactive interval (prompt) |
| `e` | edit selected (move/shorten/lengthen) |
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
