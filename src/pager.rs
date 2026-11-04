//! Простая постраничная выдача длинного текста в терминале.
//!
//! Работает по принципу `more`: текст печатается порциями, после каждой
//! порции выводится подсказка и ожидается нажатие клавиши.
//! Если stdout или stdin не являются терминалом (перенаправление, пайп),
//! текст выводится целиком без пагинации.

use std::io::{self, IsTerminal, Write};

use crossterm::cursor::MoveToColumn;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{self, Clear, ClearType};
use terminal_size::{terminal_size, Height, Width};

/// Вывести текст постранично, если это возможно и нужно.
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
    // Последняя строка экрана отводится под подсказку.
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
        // Стереть строку подсказки, вернувшись на пустую строку под текстом.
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

/// Дождаться нажатия клавиши в raw-режиме, затем вернуть терминал в обычный режим.
///
/// Если raw-режим недоступен (например, ограниченный терминал IDE),
/// работает запасной вариант: ожидание Enter в обычном режиме.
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
            // Изменение размера окна и прочие события игнорируем.
            _ => continue,
        }
    }
}

fn prompt_line(shown: usize, total: usize, width: usize) -> String {
    let percent = shown * 100 / total;
    let prompt = rust_i18n::t!("pager.prompt", percent = percent).to_string();
    // Подсказка не должна переноситься: иначе её строку не получится стереть.
    prompt.chars().take(width.saturating_sub(1)).collect()
}

/// Гарантированно выключает raw-режим при выходе из функции.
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
