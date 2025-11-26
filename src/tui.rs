use std::io;
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    prelude::*,
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};

use crate::model::Vault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditField {
    Username,
    Password,
}

#[derive(Debug)]
enum Mode {
    Normal,
    Editing {
        username: String,
        password: String,
        focus: EditField,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditAction {
    None,
    Save,
    Cancel,
}

pub fn run_tui(vault: &mut Vault) -> Result<bool> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut selected = 0usize;
    let mut show_password = false;
    let mut filter = String::new();
    let mut mode = Mode::Normal;
    let mut dirty = false;

    let mut last_tick = Instant::now();
    let tick_rate = Duration::from_millis(250);

    let res = loop {
        let filtered = filtered_indices(vault, &filter);
        if !filtered.is_empty() && selected >= filtered.len() {
            selected = filtered.len().saturating_sub(1);
        }

        terminal.draw(|f| {
            let size = f.area();
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints(
                    [
                        Constraint::Min(1),           // main
                        Constraint::Length(1),        // status bar
                    ]
                    .as_ref(),
                )
                .split(size);

            let main_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(35), Constraint::Percentage(65)].as_ref())
                .split(chunks[0]);

            // Left: list
            let items: Vec<ListItem> = filtered
                .iter()
                .enumerate()
                .map(|(i, &idx)| {
                    let entry = &vault.entries[idx];
                    let mut line = entry.site.clone();
                    if !entry.tags.is_empty() {
                        line.push_str(&format!(" [{}]", entry.tags.join(", ")));
                    }
                    let item = ListItem::new(line);
                    if i == selected {
                        item.style(Style::default().fg(Color::Cyan))
                    } else {
                        item
                    }
                })
                .collect();

            let mut list_state = ListState::default();
            if !filtered.is_empty() {
                list_state.select(Some(selected));
            }
            let list = List::new(items)
                .block(Block::default().borders(Borders::ALL).title("Entries"))
                .highlight_style(Style::default().bg(Color::DarkGray))
                .highlight_symbol(">> ");
            f.render_stateful_widget(list, main_chunks[0], &mut list_state);

            // Right: details / editing
            let detail_text = if let Some(&idx) = filtered.get(selected) {
                let entry = &vault.entries[idx];
                match &mode {
                    Mode::Editing {
                        username,
                        password,
                        focus,
                    } => {
                        let focus_label = match focus {
                            EditField::Username => "Editing username",
                            EditField::Password => "Editing password",
                        };
                        let masked_pwd = "*".repeat(password.chars().count().max(1));
                        format!(
                            "{focus_label}\nSite: {}\nUsername: {}\nPassword: {}",
                            entry.site,
                            username,
                            masked_pwd
                        )
                    }
                    Mode::Normal => {
                        let pwd = if show_password {
                            entry.password.clone()
                        } else {
                            "*".repeat(entry.password.chars().count().max(1))
                        };
                        let tags = if entry.tags.is_empty() {
                            "-".to_string()
                        } else {
                            entry.tags.join(", ")
                        };
                        format!(
                            "Site: {}\nUsername: {}\nPassword: {}\nTags: {}",
                            entry.site, entry.username, pwd, tags
                        )
                    }
                }
            } else if vault.entries.is_empty() {
                "No entries in this vault.".to_string()
            } else {
                "No entries match the current filter.".to_string()
            };

            let para = Paragraph::new(detail_text)
                .wrap(Wrap { trim: true })
                .block(Block::default().borders(Borders::ALL).title("Details"));
            f.render_widget(para, main_chunks[1]);

            // Status bar
            let status = match &mode {
                Mode::Normal => format!(
                    "[q/Esc] quit  [j/k/↑/↓] move  [p] toggle password  [d] delete  [e] edit  \
                     [type] filter=\"{}\"  [Backspace] delete char  [Ctrl+u] clear",
                    filter
                ),
                Mode::Editing { focus, .. } => format!(
                    "Editing {:?} | type to change, Backspace delete | Tab switch field | Enter save | Esc cancel",
                    focus
                ),
            };
            let status_para = Paragraph::new(status)
                .style(Style::default().fg(Color::Black).bg(Color::Gray))
                .block(Block::default());
            f.render_widget(status_para, chunks[1]);
        })?;

        let timeout = tick_rate
            .checked_sub(last_tick.elapsed())
            .unwrap_or_else(|| Duration::from_secs(0));

        let should_break = if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    let mode_ref = &mut mode;
                    match mode_ref {
                        Mode::Normal => {
                            let filtered_now = filtered_indices(vault, &filter);
                            handle_normal_key(
                                key,
                                &mut selected,
                                &filtered_now,
                                &mut filter,
                                &mut show_password,
                                vault,
                                &mut dirty,
                                mode_ref,
                            )
                        }
                        Mode::Editing {
                            username,
                            password,
                            focus,
                        } => {
                            let action = handle_edit_key(key, username, password, focus);
                            match action {
                                EditAction::Cancel => {
                                    *mode_ref = Mode::Normal;
                                }
                                EditAction::Save => {
                                    if let Some(&actual_idx) = filtered.get(selected) {
                                        if let Some(entry) = vault.entries.get_mut(actual_idx) {
                                            entry.username = username.clone();
                                            entry.password = password.clone();
                                            dirty = true;
                                        }
                                    }
                                    *mode_ref = Mode::Normal;
                                }
                                EditAction::None => {}
                            }
                            false
                        }
                    }
                }
                _ => false,
            }
        } else {
            false
        };

        if should_break {
            break Ok(dirty);
        }

        if last_tick.elapsed() >= tick_rate {
            last_tick = Instant::now();
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    res
}

fn filtered_indices(vault: &Vault, filter: &str) -> Vec<usize> {
    if filter.is_empty() {
        return (0..vault.entries.len()).collect();
    }
    let needle = filter.to_lowercase();
    vault
        .entries
        .iter()
        .enumerate()
        .filter_map(|(idx, e)| {
            let haystack = format!(
                "{} {} {}",
                e.site,
                e.username,
                e.tags.join(" ")
            )
            .to_lowercase();
            if haystack.contains(&needle) {
                Some(idx)
            } else {
                None
            }
        })
        .collect()
}

fn handle_normal_key(
    key: event::KeyEvent,
    selected: &mut usize,
    filtered: &[usize],
    filter: &mut String,
    show_password: &mut bool,
    vault: &mut Vault,
    dirty: &mut bool,
    mode: &mut Mode,
) -> bool {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => return true,
        KeyCode::Up | KeyCode::Char('k') => {
            if !filtered.is_empty() {
                *selected = selected.saturating_sub(1);
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if !filtered.is_empty() {
                *selected = (*selected + 1).min(filtered.len().saturating_sub(1));
            }
        }
        KeyCode::Char('p') => {
            *show_password = !*show_password;
        }
        KeyCode::Char('d') => {
            if let Some(&actual_idx) = filtered.get(*selected) {
                vault.entries.remove(actual_idx);
                *dirty = true;
                if *selected >= filtered.len().saturating_sub(1) {
                    *selected = selected.saturating_sub(1);
                }
            }
        }
        KeyCode::Char('e') => {
            if let Some(&actual_idx) = filtered.get(*selected) {
                if let Some(entry) = vault.entries.get(actual_idx) {
                    *mode = Mode::Editing {
                        username: entry.username.clone(),
                        password: entry.password.clone(),
                        focus: EditField::Username,
                    };
                }
            }
        }
        KeyCode::Backspace => {
            filter.pop();
            *selected = 0;
        }
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            filter.clear();
            *selected = 0;
        }
        KeyCode::Char(c) => {
            if key.modifiers.is_empty() {
                filter.push(c);
                *selected = 0;
            }
        }
        _ => {}
    }
    false
}

fn handle_edit_key(
    key: event::KeyEvent,
    username: &mut String,
    password: &mut String,
    focus: &mut EditField,
) -> EditAction {
    let buffer = match focus {
        EditField::Username => username,
        EditField::Password => password,
    };

    match key.code {
        KeyCode::Esc => EditAction::Cancel,
        KeyCode::Tab => {
            *focus = match focus {
                EditField::Username => EditField::Password,
                EditField::Password => EditField::Username,
            };
            EditAction::None
        }
        KeyCode::Enter => EditAction::Save,
        KeyCode::Backspace => {
            buffer.pop();
            EditAction::None
        }
        KeyCode::Char(c) => {
            if key.modifiers.is_empty() {
                buffer.push(c);
            }
            EditAction::None
        }
        _ => EditAction::None,
    }
}
