use anyhow::Result;
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, Write},
    path::{Component, Path},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

struct TerminalGuard;
impl TerminalGuard {
    fn enter() -> Result<Self> {
        terminal::enable_raw_mode()?;
        if let Err(error) = execute!(
            io::stdout(),
            EnterAlternateScreen,
            Hide,
            Clear(ClearType::All)
        ) {
            let _ = terminal::disable_raw_mode();
            return Err(error.into());
        }
        Ok(Self)
    }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

pub fn form_with_validation<F>(
    title: &str,
    labels: &[&str],
    secrets: &[bool],
    defaults: &[String],
    validate: F,
) -> Result<Option<Vec<String>>>
where
    F: Fn(&[String]) -> Result<()>,
{
    let _guard = TerminalGuard::enter()?;
    let mut values: Vec<Vec<char>> = labels
        .iter()
        .enumerate()
        .map(|(i, _)| {
            defaults
                .get(i)
                .cloned()
                .unwrap_or_default()
                .chars()
                .collect()
        })
        .collect();
    let mut cursors: Vec<usize> = values.iter().map(Vec::len).collect();
    let mut focus = 0usize;
    let mut frame = DrawState::default();
    let mut validation_error: Option<String> = None;
    loop {
        let mut lines = vec![
            title.to_string(),
            String::new(),
            "Use ↑/↓ or Tab to move. ←/→ moves the text cursor. Enter advances.".into(),
        ];
        lines.push("Ctrl+S saves · Esc/Ctrl+C cancels".into());
        for (i, label) in labels.iter().enumerate() {
            let rendered: Vec<char> = if secrets.get(i).copied().unwrap_or(false) {
                vec!['•'; values[i].len()]
            } else {
                values[i].clone()
            };
            let mark = if focus == i { ">" } else { " " };
            let value = if focus == i {
                let cursor = cursors[i].min(rendered.len());
                format!(
                    "{}▏{}",
                    rendered.iter().take(cursor).collect::<String>(),
                    rendered.iter().skip(cursor).collect::<String>()
                )
            } else {
                rendered.iter().collect()
            };
            lines.push(format!("{mark} {label:<26} {value}"));
        }
        if let Some(error) = &validation_error {
            lines.push(format!("Validation failed: {error}"));
        }
        lines.push(String::new());
        lines.push(format!(
            "{}  {}",
            if focus == labels.len() {
                "> [ Save ]"
            } else {
                "  [ Save ]"
            },
            if focus == labels.len() + 1 {
                "> [ Cancel ]"
            } else {
                "  [ Cancel ]"
            }
        ));
        frame.draw(&lines)?;
        match event::read()? {
            Event::Key(key) => match key.code {
                KeyCode::Esc => return Ok(None),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(None);
                }
                KeyCode::Tab => focus = (focus + 1) % (labels.len() + 2),
                KeyCode::BackTab => {
                    focus = if focus == 0 {
                        labels.len() + 1
                    } else {
                        focus - 1
                    }
                }
                KeyCode::Up => focus = focus.saturating_sub(1),
                KeyCode::Down => focus = (focus + 1).min(labels.len() + 1),
                KeyCode::Enter if focus == labels.len() => {
                    let submitted = collect_form_values(&values);
                    match validate(&submitted) {
                        Ok(()) => return Ok(Some(submitted)),
                        Err(error) => validation_error = Some(format!("{error:#}")),
                    }
                }
                KeyCode::Enter if focus == labels.len() + 1 => return Ok(None),
                KeyCode::Enter => focus = (focus + 1).min(labels.len()),
                KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    let submitted = collect_form_values(&values);
                    match validate(&submitted) {
                        Ok(()) => return Ok(Some(submitted)),
                        Err(error) => validation_error = Some(format!("{error:#}")),
                    }
                }
                KeyCode::Left if focus < labels.len() => {
                    cursors[focus] = cursors[focus].saturating_sub(1)
                }
                KeyCode::Right if focus < labels.len() => {
                    cursors[focus] = (cursors[focus] + 1).min(values[focus].len())
                }
                KeyCode::Home if focus < labels.len() => cursors[focus] = 0,
                KeyCode::End if focus < labels.len() => cursors[focus] = values[focus].len(),
                KeyCode::Backspace if focus < labels.len() && cursors[focus] > 0 => {
                    cursors[focus] -= 1;
                    values[focus].remove(cursors[focus]);
                    validation_error = None;
                }
                KeyCode::Delete if focus < labels.len() && cursors[focus] < values[focus].len() => {
                    values[focus].remove(cursors[focus]);
                    validation_error = None;
                }
                KeyCode::Char(ch)
                    if focus < labels.len()
                        && !key.modifiers.contains(KeyModifiers::CONTROL)
                        && !key.modifiers.contains(KeyModifiers::ALT) =>
                {
                    values[focus].insert(cursors[focus], ch);
                    cursors[focus] += 1;
                    validation_error = None;
                }
                _ => {}
            },
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn collect_form_values(values: &[Vec<char>]) -> Vec<String> {
    values.iter().map(|value| value.iter().collect()).collect()
}

#[derive(Clone)]
pub struct SessionChoice {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub updated: String,
    pub created: String,
    pub archived: bool,
}

pub fn session_picker(sessions: &[SessionChoice], current_dir: &str) -> Result<Option<usize>> {
    let _guard = TerminalGuard::enter()?;
    let mut filters = [0usize, 0usize, 0usize]; // directory, status, sort
    let mut filter_focus = 0usize;
    let mut selected = 0usize;
    let mut search = String::new();
    let mut frame = DrawState::default();
    loop {
        let mut rows: Vec<usize> = sessions
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let cwd_ok = filters[0] == 1 || s.cwd == current_dir;
                let status_ok = s.archived == (filters[1] == 1);
                let query = search.to_lowercase();
                let search_ok = query.is_empty()
                    || s.title.to_lowercase().contains(&query)
                    || s.cwd.to_lowercase().contains(&query)
                    || s.id.to_lowercase().contains(&query);
                (cwd_ok && status_ok && search_ok).then_some(i)
            })
            .collect();
        rows.sort_by(|a, b| {
            let (sa, sb) = (&sessions[*a], &sessions[*b]);
            if filters[2] == 0 {
                sb.updated.cmp(&sa.updated)
            } else {
                sb.created.cmp(&sa.created)
            }
        });
        selected = selected.min(rows.len().saturating_sub(1));
        let filter_labels = [
            ["Cwd", "All"].as_slice(),
            ["Active", "Archived"].as_slice(),
            ["Updated", "Created"].as_slice(),
        ];
        let names = ["Filter", "Status", "Sort"];
        let filter_row = (0..3)
            .map(|i| {
                let options = filter_labels[i]
                    .iter()
                    .enumerate()
                    .map(|(option, label)| {
                        if option == filters[i] {
                            format!("[{label}]")
                        } else {
                            (*label).to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("  ");
                let focus = if i == filter_focus { "› " } else { "  " };
                format!("{focus}{}: {options}", names[i])
            })
            .collect::<Vec<_>>()
            .join("    ");
        let search_line = if search.is_empty() {
            "Type to search".to_string()
        } else {
            format!("Search: {search}")
        };
        let mut lines = vec![
            "Resume a previous session".into(),
            String::new(),
            filter_row,
            String::new(),
            search_line,
        ];
        let (_, height) = terminal::size()?;
        let visible = (height as usize).saturating_sub(11).max(1);
        if rows.is_empty() {
            lines.push("No sessions match the current filters.".into());
        } else {
            let width = terminal::size()?.0 as usize;
            let path_width = (width / 4).clamp(8, 32);
            let title_width = width.saturating_sub(16 + path_width).max(10);
            lines.push(format!(
                "  {} {} {}",
                pad_display("TIME", 12),
                pad_display("SESSION NAME", title_width),
                "PATH"
            ));
            let start = selected.saturating_sub(visible.saturating_sub(1));
            for (position, index) in rows.iter().enumerate().skip(start).take(visible) {
                let s = &sessions[*index];
                let mark = if position == selected { ">" } else { " " };
                let time = pad_display(&format_age(&s.updated), 12);
                let title = pad_display(&truncate_display(&s.title, title_width), title_width);
                let path = shorten_path(&s.cwd, path_width);
                lines.push(format!("{mark} {time} {title} {path}"));
            }
            lines.push(String::new());
            lines.push(
                "enter resume    esc cancel    tab focus filter    ←/→ change option    ↑/↓ browse"
                    .into(),
            );
        }
        frame.draw(&lines)?;
        match event::read()? {
            Event::Key(KeyEvent {
                code: KeyCode::Esc, ..
            }) => return Ok(None),
            Event::Key(KeyEvent {
                code: KeyCode::Char('c'),
                modifiers: KeyModifiers::CONTROL,
                ..
            }) => return Ok(None),
            Event::Key(KeyEvent {
                code: KeyCode::Tab, ..
            }) => filter_focus = (filter_focus + 1) % 3,
            Event::Key(KeyEvent {
                code: KeyCode::BackTab,
                ..
            }) => {
                filter_focus = if filter_focus == 0 {
                    2
                } else {
                    filter_focus - 1
                }
            }
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                ..
            }) => {
                filters[filter_focus] = filters[filter_focus].saturating_sub(1);
                selected = 0;
            }
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                ..
            }) => {
                filters[filter_focus] =
                    (filters[filter_focus] + 1) % filter_labels[filter_focus].len();
                selected = 0;
            }
            Event::Key(KeyEvent {
                code: KeyCode::Up, ..
            }) if !rows.is_empty() => selected = selected.saturating_sub(1),
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                ..
            }) if !rows.is_empty() => selected = (selected + 1).min(rows.len() - 1),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) if !rows.is_empty() => return Ok(Some(rows[selected])),
            Event::Key(KeyEvent {
                code: KeyCode::Backspace,
                ..
            }) => {
                search.pop();
                selected = 0;
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char('u'),
                modifiers: KeyModifiers::CONTROL,
                ..
            }) => {
                search.clear();
                selected = 0;
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(ch),
                modifiers,
                ..
            }) if !modifiers.contains(KeyModifiers::CONTROL)
                && !modifiers.contains(KeyModifiers::ALT) =>
            {
                search.push(ch);
                selected = 0;
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

fn truncate_display(text: &str, width: usize) -> String {
    if display_width(text) <= width {
        return text.to_string();
    }
    if width == 0 {
        return String::new();
    }
    let mut output = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let ch_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + ch_width > width.saturating_sub(1) {
            break;
        }
        output.push(ch);
        used += ch_width;
    }
    output.push('…');
    output
}

fn pad_display(text: &str, width: usize) -> String {
    let text = truncate_display(text, width);
    let padding = width.saturating_sub(display_width(&text));
    format!("{text}{}", " ".repeat(padding))
}

fn shorten_path(path: &str, width: usize) -> String {
    let parts: Vec<String> = Path::new(path)
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let tail = match parts.as_slice() {
        [] => path.to_string(),
        [last] => last.clone(),
        _ => format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1]),
    };
    if display_width(&tail) <= width {
        tail
    } else {
        truncate_display(parts.last().map(String::as_str).unwrap_or(path), width)
    }
}

#[derive(Default)]
struct DrawState {
    previous: Vec<String>,
    size: Option<(u16, u16)>,
}

impl DrawState {
    fn draw(&mut self, lines: &[String]) -> Result<()> {
        let (width, height) = terminal::size()?;
        let resized = self.size != Some((width, height));
        let mut out = io::stdout();
        if resized {
            execute!(out, Clear(ClearType::All))?;
        }
        let line_count = self.previous.len().max(lines.len()).min(height as usize);
        for row in 0..line_count {
            let line = lines.get(row);
            if !resized && self.previous.get(row) == line {
                continue;
            }
            execute!(out, MoveTo(0, row as u16), Clear(ClearType::CurrentLine))?;
            if let Some(line) = line {
                let clipped = truncate_display(line, width.saturating_sub(1) as usize);
                if line.starts_with("Validation failed: ") {
                    execute!(
                        out,
                        crossterm::style::SetForegroundColor(crossterm::style::Color::Red)
                    )?;
                    write!(out, "{clipped}")?;
                    execute!(out, crossterm::style::ResetColor)?;
                } else if line.starts_with("> ") {
                    execute!(
                        out,
                        crossterm::style::SetBackgroundColor(crossterm::style::Color::Rgb {
                            r: 85,
                            g: 155,
                            b: 210,
                        }),
                        crossterm::style::SetForegroundColor(crossterm::style::Color::Black)
                    )?;
                    write!(out, "{clipped}")?;
                    execute!(out, crossterm::style::ResetColor)?;
                } else {
                    write!(out, "{clipped}")?;
                }
            }
        }
        out.flush()?;
        self.previous = lines.to_vec();
        self.size = Some((width, height));
        Ok(())
    }
}

fn format_age(timestamp: &str) -> String {
    let Ok(timestamp) = timestamp.parse::<u64>() else {
        return timestamp.to_string();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let age = now.saturating_sub(timestamp);
    if age < 60 {
        format!("{age}s ago")
    } else if age < 3600 {
        format!("{}m ago", age / 60)
    } else if age < 86_400 {
        format!("{}h ago", age / 3600)
    } else {
        format!("{}d ago", age / 86_400)
    }
}
