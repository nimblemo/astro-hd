//! Simple paged output of long text in the terminal.
//!
//! Works like `more`: the text is printed in chunks, after each chunk a
//! prompt is shown and a key press is awaited.
//! If stdout or stdin is not a terminal (redirect, pipe), the text is
//! printed in full without paging.

use std::io::{self, IsTerminal, Write};

use crossterm::cursor::MoveToColumn;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{self, Clear, ClearType};
use terminal_size::{terminal_size, Height, Width};

/// Print text page by page when possible and needed.
pub fn page(text: &str) -> io::Result<()> {
    let stdout = io::stdout();
    if !stdout.is_terminal() || !io::stdin().is_terminal() {
        print!("{}", text);
        return Ok(());
    }

    let (width, height) = match terminal_size() {
        Some((Width(w), Height(h))) => (w as usize, h as usize),
        None => (80, 24),
    };
    // The last screen line is reserved for the prompt.
    let page_height = height.saturating_sub(1).max(1);

    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= page_height {
        print!("{}", text);
        return Ok(());
    }

    let mut out = stdout.lock();
    let total = lines.len();
    let mut offset = 0;
    let mut step = page_height;

    loop {
        let end = (offset + step).min(total);
        for line in &lines[offset..end] {
            writeln!(out, "{}", line)?;
        }
        offset = end;

        if offset >= total {
            break;
        }

        let prompt = prompt_line(offset, total, width);
        write!(out, "{}", prompt)?;
        out.flush()?;

        let key = read_key()?;
        // Erase the prompt line, returning to the blank line under the text.
        execute!(out, MoveToColumn(0), Clear(ClearType::CurrentLine))?;

        match key.code {
            KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
                out.flush()?;
                return Ok(());
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                out.flush()?;
                return Ok(());
            }
            KeyCode::Enter | KeyCode::Char('j') => step = 1,
            KeyCode::Char(' ') | KeyCode::Char('f') | KeyCode::PageDown => step = page_height,
            _ => step = 0,
        }
    }

    writeln!(out)?;
    Ok(())
}

/// Wait for a key press in raw mode, then restore the terminal.
///
/// If raw mode is unavailable (e.g. a restricted IDE terminal), the fallback
/// is to wait for Enter in the normal mode.
fn read_key() -> io::Result<KeyEvent> {
    let guard = match RawModeGuard::enter() {
        Ok(guard) => guard,
        Err(_) => {
            let mut line = String::new();
            io::stdin().read_line(&mut line)?;
            if line.trim().eq_ignore_ascii_case("q") {
                return Ok(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE));
            }
            return Ok(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        }
    };

    loop {
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                drop(guard);
                return Ok(key);
            }
            // Ignore window resizes and other events.
            _ => continue,
        }
    }
}

fn prompt_line(shown: usize, total: usize, width: usize) -> String {
    let percent = shown * 100 / total;
    let prompt = rust_i18n::t!("pager.prompt", percent = percent).to_string();
    // The prompt must not wrap, otherwise its line cannot be erased.
    prompt.chars().take(width.saturating_sub(1)).collect()
}

/// Reliably disables raw mode when the function returns.
struct RawModeGuard;

impl RawModeGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}
