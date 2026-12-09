use std::io::{self, stdout};
use std::path::PathBuf;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};

/// Read-only review of the actual edits, including generated lockfiles.
pub fn review_diff(diff: &str) -> io::Result<bool> {
    enable_raw_mode()?;
    let result = (|| {
        stdout().execute(EnterAlternateScreen)?;
        let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
        let lines: Vec<Line> = diff.lines().map(|line| {
            let color = if line.starts_with('+') { Color::Green }
                else if line.starts_with('-') { Color::Red }
                else { Color::Reset };
            Line::styled(line.to_owned(), Style::default().fg(color))
        }).collect();
        let mut offset = 0usize;
        let mut horizontal = 0u16;
        loop {
            let height = terminal.size()?.height.saturating_sub(3).max(1) as usize;
            offset = offset.min(lines.len().saturating_sub(height));
            terminal.draw(|frame| {
                let chunks = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(frame.area());
                frame.render_widget(
                    Paragraph::new(lines.iter().skip(offset).take(height).cloned().collect::<Vec<_>>())
                        .scroll((0, horizontal))
                        .block(Block::bordered().title(" Review version and hook changes ")),
                    chunks[0],
                );
                frame.render_widget(Paragraph::new(
                    " ↑↓/jk PgUp/PgDn: scroll │ ←→: horizontal │ Enter: continue │ q/Esc: cancel and restore "
                ), chunks[1]);
            })?;
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press { continue; }
                match key.code {
                    KeyCode::Enter => return Ok(true),
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(false),
                    KeyCode::Down | KeyCode::Char('j') => offset = offset.saturating_add(1),
                    KeyCode::Up | KeyCode::Char('k') => offset = offset.saturating_sub(1),
                    KeyCode::PageDown => offset = offset.saturating_add(height),
                    KeyCode::PageUp => offset = offset.saturating_sub(height),
                    KeyCode::Home => offset = 0,
                    KeyCode::End => offset = lines.len().saturating_sub(height),
                    KeyCode::Left => horizontal = horizontal.saturating_sub(4),
                    KeyCode::Right => horizontal = horizontal.saturating_add(4),
                    _ => {}
                }
            }
        }
    })();
    let raw = disable_raw_mode();
    let screen = stdout().execute(LeaveAlternateScreen).map(|_| ());
    raw?;
    screen?;
    result
}

/// A proposed change to a file
#[derive(Clone)]
pub struct ProposedChange {
    pub path: PathBuf,
    pub line_idx: usize,
    pub old_line: String,
    pub new_line: String,
    pub context_before: Vec<String>,
    pub context_after: Vec<String>,
    pub selected: bool,
}

/// Run the TUI to select which changes to apply
/// Returns the indices of selected changes
pub fn select_changes(changes: &mut [ProposedChange]) -> io::Result<bool> {
    if changes.is_empty() {
        return Ok(true);
    }

    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;

    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut state = ListState::default();
    state.select(Some(0));

    let result = run_tui(&mut terminal, changes, &mut state);

    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;

    result
}

fn run_tui(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    changes: &mut [ProposedChange],
    state: &mut ListState,
) -> io::Result<bool> {
    loop {
        terminal.draw(|frame| draw(frame, changes, state))?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }

            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(false),
                KeyCode::Enter => return Ok(true),
                KeyCode::Up | KeyCode::Char('k') => {
                    let i = state.selected().unwrap_or(0);
                    let new_i = if i == 0 { changes.len() - 1 } else { i - 1 };
                    state.select(Some(new_i));
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    let i = state.selected().unwrap_or(0);
                    let new_i = if i >= changes.len() - 1 { 0 } else { i + 1 };
                    state.select(Some(new_i));
                }
                KeyCode::Char(' ') => {
                    if let Some(i) = state.selected() {
                        changes[i].selected = !changes[i].selected;
                    }
                }
                KeyCode::Char('a') => {
                    // Select all
                    for change in changes.iter_mut() {
                        change.selected = true;
                    }
                }
                KeyCode::Char('n') => {
                    // Deselect all
                    for change in changes.iter_mut() {
                        change.selected = false;
                    }
                }
                _ => {}
            }
        }
    }
}

fn draw(frame: &mut Frame, changes: &[ProposedChange], state: &mut ListState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(5),
            Constraint::Length(10),
            Constraint::Length(1),
        ])
        .split(frame.area());

    // Changes list
    let cwd = std::env::current_dir().unwrap_or_default();
    let items: Vec<ListItem> = changes
        .iter()
        .map(|change| {
            let checkbox = if change.selected { "[x] " } else { "[ ] " };
            let rel_path = change.path.strip_prefix(&cwd).unwrap_or(&change.path);
            let parent = rel_path
                .parent()
                .map(|p| p.to_string_lossy())
                .unwrap_or_default();
            let filename = rel_path
                .file_name()
                .map(|f| f.to_string_lossy())
                .unwrap_or_default();
            let line_num = change.line_idx + 1;

            let mut spans = vec![Span::raw(checkbox)];
            if !parent.is_empty() {
                spans.push(Span::styled(
                    format!("{}/", parent),
                    Style::default().fg(Color::Blue).add_modifier(Modifier::BOLD),
                ));
            }
            spans.push(Span::styled(
                filename.to_string(),
                Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(format!(":{}", line_num)));

            ListItem::new(Line::from(spans))
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" Changes (space: toggle, a: all, n: none) "))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED))
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, chunks[0], state);

    // Preview pane
    if let Some(i) = state.selected() {
        let change = &changes[i];
        let mut preview_lines: Vec<Line> = Vec::new();

        let start_line = change.line_idx.saturating_sub(change.context_before.len());

        // Context before
        for (offset, line) in change.context_before.iter().enumerate() {
            let line_num = start_line + offset + 1;
            preview_lines.push(Line::from(vec![
                Span::styled(format!("  {:4} │ ", line_num), Style::default().fg(Color::DarkGray)),
                Span::raw(line),
            ]));
        }

        let line_num = change.line_idx + 1;
        if change.selected {
            // Show diff: old line (red) and new line (green)
            preview_lines.push(Line::from(vec![
                Span::styled(format!("- {:4} │ ", line_num), Style::default().fg(Color::Red)),
                Span::styled(&change.old_line, Style::default().fg(Color::Red)),
            ]));
            preview_lines.push(Line::from(vec![
                Span::styled(format!("+ {:4} │ ", line_num), Style::default().fg(Color::Green)),
                Span::styled(&change.new_line, Style::default().fg(Color::Green)),
            ]));
        } else {
            // No change: show original line normally
            preview_lines.push(Line::from(vec![
                Span::styled(format!("  {:4} │ ", line_num), Style::default().fg(Color::DarkGray)),
                Span::raw(&change.old_line),
            ]));
        }

        // Context after
        for (offset, line) in change.context_after.iter().enumerate() {
            let line_num = change.line_idx + 2 + offset;
            preview_lines.push(Line::from(vec![
                Span::styled(format!("  {:4} │ ", line_num), Style::default().fg(Color::DarkGray)),
                Span::raw(line),
            ]));
        }

        let preview = Paragraph::new(preview_lines)
            .block(Block::default().borders(Borders::ALL).title(" Preview "))
            .wrap(Wrap { trim: false });

        frame.render_widget(preview, chunks[1]);
    }

    // Help line
    let help = Paragraph::new(" ↑↓/jk: navigate │ space: toggle │ a: all │ n: none │ enter: apply │ q/esc: cancel ");
    frame.render_widget(help, chunks[2]);
}
