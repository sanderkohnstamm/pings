mod app;
mod ping;
mod ui;

use std::io;
use std::process::Stdio;
use std::time::Duration;

use anyhow::Result;
use crossterm::{
    event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures::StreamExt;
use ratatui::{backend::CrosstermBackend, Terminal};
use tokio::sync::mpsc;
use tokio::time::interval;

use app::{App, InputMode};

#[tokio::main]
async fn main() -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut app = App::new(tx);
    app.load_config();

    let args: Vec<String> = std::env::args().skip(1).collect();
    for addr in &args {
        app.add_host(addr);
    }

    app.start_all_pings();

    let mut event_stream = EventStream::new();
    let mut tick = interval(Duration::from_millis(200));

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        tokio::select! {
            Some(Ok(event)) = event_stream.next() => {
                handle_event(&mut app, event);
            }
            Some(update) = rx.recv() => {
                app.update_ping(update);
            }
            _ = tick.tick() => {}
        }

        if let Some((addr, user)) = app.should_ssh.take() {
            disable_raw_mode()?;
            execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

            let _ = tokio::process::Command::new("ssh")
                .arg(format!("{}@{}", user, addr))
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()
                .await;

            enable_raw_mode()?;
            execute!(terminal.backend_mut(), EnterAlternateScreen)?;
            terminal.clear()?;
        }

        if app.should_quit {
            break;
        }
    }

    app.save_config();
    app.stop_all_pings();
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}

fn handle_event(app: &mut App, event: Event) {
    let Event::Key(key) = event else { return };
    if key.kind != KeyEventKind::Press {
        return;
    }

    match app.mode {
        InputMode::Normal => handle_normal_key(app, key),
        InputMode::AddingHost => handle_input_key(app, key, true),
        InputMode::SettingSshUser => handle_input_key(app, key, false),
    }
}

fn handle_normal_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.should_quit = true;
        }
        KeyCode::Char('a') => app.enter_add_mode(),
        KeyCode::Char('d') => app.remove_selected(),
        KeyCode::Char('s') => app.initiate_ssh(),
        KeyCode::Char('u') => app.enter_ssh_user_mode(),
        KeyCode::Up | KeyCode::Char('k') => app.select_prev(),
        KeyCode::Down | KeyCode::Char('j') => app.select_next(),
        _ => {}
    }
}

fn handle_input_key(app: &mut App, key: KeyEvent, is_add: bool) {
    match key.code {
        KeyCode::Enter => {
            let should_ssh = if is_add {
                app.add_host_from_input();
                false
            } else {
                app.set_ssh_user_from_input();
                app.ssh_after_user && !app.input.trim().is_empty()
            };
            app.mode = InputMode::Normal;
            app.input.clear();
            app.cursor = 0;
            app.ssh_after_user = false;
            if should_ssh {
                app.initiate_ssh();
            }
        }
        KeyCode::Esc => app.cancel_input(),
        KeyCode::Backspace => app.input_backspace(),
        KeyCode::Delete => app.input_delete(),
        KeyCode::Left => app.input_move_left(),
        KeyCode::Right => app.input_move_right(),
        KeyCode::Home => app.input_home(),
        KeyCode::End => app.input_end(),
        KeyCode::Char(c) => app.input_char(c),
        _ => {}
    }
}
