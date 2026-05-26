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
