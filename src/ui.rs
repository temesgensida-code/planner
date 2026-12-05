use chrono::{Local, NaiveDate};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState,
    Wrap,
};
use ratatui::Frame;

use crate::app::*;
use crate::model::*;

// Sleek minimalist monochrome palette: obsidian canvas, layered charcoal surfaces, crisp whites.
const BG: Color = Color::Rgb(11, 11, 13);
const SURFACE: Color = Color::Rgb(18, 18, 21);
const SURFACE_ALT: Color = Color::Rgb(24, 24, 28);
const SEL_BG: Color = Color::Rgb(36, 36, 42);
const PILL_BG: Color = Color::Rgb(32, 32, 38);
const BORDER: Color = Color::Rgb(46, 46, 54);
const BORDER_HI: Color = Color::Rgb(195, 195, 206);
const DIVIDER: Color = Color::Rgb(38, 38, 45);
const MUTED: Color = Color::Rgb(96, 96, 108);
const SUBTLE: Color = Color::Rgb(150, 150, 162);
const FG: Color = Color::Rgb(226, 226, 232);
const WHITE: Color = Color::Rgb(252, 252, 255);

fn truncate_str(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max_chars {
        text.to_string()
    } else if max_chars == 1 {
        "…".to_string()
    } else {
        let mut out: String = text.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    f.render_widget(Block::default().style(Style::default().bg(BG)), area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(area);

    draw_header(f, rows[0], app);

    let sidebar_w = 32.min(area.width / 3);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(sidebar_w), Constraint::Min(20)])
        .split(rows[1]);

    draw_projects(f, cols[0], app);
    draw_details(f, cols[1], app);
    draw_footer(f, rows[2], app);

    let has_modal = matches!(
        app.input,
        Input::Prompt(..) | Input::ConfirmDelete | Input::Help
    ) || app.alert.is_some();

    if has_modal {
        draw_backdrop(f, area);
    }

    match &app.input {
        Input::Prompt(kind, buf) => draw_prompt(f, area, *kind, buf),
        Input::ConfirmDelete => draw_confirm(f, area, app),
        Input::Help => draw_help(f, area),
        _ => {}
    }
    if let Some(msg) = &app.alert {
        draw_alert(f, area, msg);
    }
}

fn draw_backdrop(f: &mut Frame, area: Rect) {
    let buf = f.buffer_mut();
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_fg(Color::Rgb(54, 54, 62));
                cell.set_bg(Color::Rgb(8, 8, 10));
            }
        }
    }
}

fn draw_hairline(f: &mut Frame, area: Rect) {
    let line = "─".repeat(area.width as usize);
    f.render_widget(
        Paragraph::new(Span::styled(line, Style::default().fg(DIVIDER).bg(BG))),
        area,
    );
}

fn next_active_countdown(app: &App) -> Option<(String, i64)> {
    let now = Local::now();
    app.data
        .projects
        .iter()
        .flat_map(|p| p.countdowns.iter())
        .filter_map(|c| {
            let rem = (c.ends_at - now).num_seconds();
            if rem > 0 {
                Some((c.label.clone(), rem))
            } else {
                None
            }
        })
        .min_by_key(|(_, rem)| *rem)
}

fn draw_header(f: &mut Frame, area: Rect, app: &App) {
    let bar_area = Rect { height: 1, ..area };
    let rule_area = Rect {
        y: area.y + 1,
        height: 1,
        ..area
    };

    f.render_widget(
        Block::default().style(Style::default().bg(SURFACE_ALT)),
        bar_area,
    );

    let now = Local::now().format("%a %d %b  %H:%M").to_string();
    let total: usize = app.data.projects.iter().map(|p| p.tasks.len()).sum();
    let done: usize = app.data.projects.iter().map(|p| p.progress().0).sum();
    let left = Line::from(vec![
        Span::styled("  ◆ ", Style::default().fg(WHITE).bg(SURFACE_ALT).add_modifier(Modifier::BOLD)),
        Span::styled("PLANNER", Style::default().fg(WHITE).bg(SURFACE_ALT).add_modifier(Modifier::BOLD)),
        Span::styled(
            format!("   {} projects · {}/{} done", app.data.projects.len(), done, total),
            Style::default().fg(MUTED).bg(SURFACE_ALT),
        ),
    ]);
    f.render_widget(Paragraph::new(left), bar_area);

    let mut right_spans: Vec<Span> = Vec::new();
    if let Some((label, rem)) = next_active_countdown(app) {
        let short_label = truncate_str(&label, 18);
        right_spans.push(Span::styled(
            format!(" ▶ {} {} ", short_label, fmt_remaining(rem)),
            Style::default()
                .fg(WHITE)
                .bg(PILL_BG)
                .add_modifier(Modifier::BOLD),
        ));
        right_spans.push(Span::styled("   ", Style::default().bg(SURFACE_ALT)));
    }
    right_spans.push(Span::styled(
        format!("{}  ", now),
        Style::default().fg(SUBTLE).bg(SURFACE_ALT),
    ));

    f.render_widget(
        Paragraph::new(Line::from(right_spans)).alignment(Alignment::Right),
        bar_area,
    );
    draw_hairline(f, rule_area);
}

fn panel(title: &str, active: bool) -> Block<'static> {
    let border = if active { BORDER_HI } else { BORDER };
    let tstyle = if active {
        Style::default()
            .fg(WHITE)
            .bg(SURFACE)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(SUBTLE).bg(SURFACE)
    };
    let dot = if active { "● " } else { "○ " };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border).bg(SURFACE))
        .title(Line::from(vec![
            Span::styled(" ", Style::default().bg(SURFACE)),
            Span::styled(dot, Style::default().fg(if active { WHITE } else { MUTED }).bg(SURFACE)),
            Span::styled(format!("{} ", title), tstyle),
        ]))
        .style(Style::default().bg(SURFACE))
}

fn thin_bar(done: usize, total: usize, width: usize) -> (String, String) {
    if width == 0 {
        return (String::new(), String::new());
    }
    if total == 0 {
        return (String::new(), "─".repeat(width));
    }
    let filled = (done * width) / total;
    ("━".repeat(filled), "─".repeat(width - filled))
}

fn project_has_overdue(p: &Project, today: NaiveDate) -> bool {
    p.tasks
        .iter()
        .any(|t| !t.done && t.due.is_some_and(|d| d < today))
        || p.milestones
            .iter()
            .any(|m| !m.done && m.due.is_some_and(|d| d < today))
}

fn draw_scrollbar(f: &mut Frame, area: Rect, total_lines: usize, scroll: usize) {
    if area.height == 0 || total_lines <= area.height as usize {
        return;
    }
    let mut state = ScrollbarState::new(total_lines.saturating_sub(area.height as usize))
        .position(scroll);
    let sb = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(Some("│"))
        .thumb_symbol("┃")
        .track_style(Style::default().fg(DIVIDER).bg(SURFACE))
        .thumb_style(Style::default().fg(MUTED).bg(SURFACE));
    f.render_stateful_widget(sb, area, &mut state);
}

fn draw_projects(f: &mut Frame, area: Rect, app: &App) {
    let active = app.focus == Focus::Projects;
    let block = panel("Projects", active);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let list_area = inner.inner(Margin {
        horizontal: 0,
        vertical: 1,
    });
    if list_area.width < 6 || list_area.height == 0 {
        return;
    }

    let today = Local::now().date_naive();
    let w = list_area.width as usize;
    let mut lines: Vec<Line> = Vec::new();

    for (i, p) in app.data.projects.iter().enumerate() {
        let sel = i == app.project_sel;
        let (d, t) = p.progress();
        let overdue = project_has_overdue(p, today);
        let bg = if sel { SEL_BG } else { SURFACE };
        let marker = if sel { "▌" } else { " " };
        let name_style = if sel {
            Style::default()
                .fg(WHITE)
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(FG).bg(bg)
        };

        let ratio = format!("{}/{}", d, t);
        let badge = if overdue { "!" } else { "" };
        let right_len = ratio.len() + if overdue { 2 } else { 0 } + 1;
        let max_name = w.saturating_sub(3 + right_len);
        let name = truncate_str(&p.name, max_name);
        let used = 2 + name.chars().count() + right_len;
        let pad = " ".repeat(w.saturating_sub(used));

        let mut row1 = vec![
            Span::styled(format!("{} ", marker), Style::default().fg(WHITE).bg(bg)),
            Span::styled(name, name_style),
            Span::styled(pad, Style::default().bg(bg)),
        ];
        if overdue {
            row1.push(Span::styled(
                format!("{} ", badge),
                Style::default()
                    .fg(WHITE)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ));
        }
        row1.push(Span::styled(
            format!("{} ", ratio),
            Style::default().fg(if sel { SUBTLE } else { MUTED }).bg(bg),
        ));
        lines.push(Line::from(row1));

        let pct = if t == 0 { 0 } else { d * 100 / t };
        let pct_str = format!(" {:>3}% ", pct);
        let bw = w.saturating_sub(2 + pct_str.len() + 1).min(18);
        let (filled, empty) = thin_bar(d, t, bw);
        let pad2 = " ".repeat(w.saturating_sub(2 + bw + pct_str.len()));

        lines.push(Line::from(vec![
            Span::styled("  ", Style::default().bg(bg)),
            Span::styled(
                filled,
                Style::default().fg(if sel { WHITE } else { SUBTLE }).bg(bg),
            ),
            Span::styled(empty, Style::default().fg(DIVIDER).bg(bg)),
            Span::styled(pad2, Style::default().bg(bg)),
            Span::styled(
                pct_str,
                Style::default().fg(if sel { SUBTLE } else { MUTED }).bg(bg),
            ),
        ]));
        lines.push(Line::from(Span::styled("", Style::default().bg(SURFACE))));
    }

    let sel_line = app.project_sel * 3;
    let scroll = scroll_for(sel_line, list_area.height as usize, lines.len());
    f.render_widget(
        Paragraph::new(lines)
            .scroll((scroll as u16, 0))
            .style(Style::default().bg(SURFACE)),
        list_area,
    );
    draw_scrollbar(f, list_area, app.data.projects.len() * 3, scroll);
}

fn draw_details(f: &mut Frame, area: Rect, app: &App) {
    let active = app.focus == Focus::Details;
    let name = app
        .project()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "No project".into());
    let block = panel(&name, active);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3)])
        .split(inner.inner(Margin {
            horizontal: 2,
            vertical: 1,
        }));

    // Underline-accented tab bar + full-width hairline divider
    let tab_row = Rect {
        height: 1,
        ..parts[0]
    };
    let underline_row = Rect {
        y: parts[0].y + 1,
        height: 1,
        ..parts[0]
    };

    let mut tab_spans: Vec<Span> = Vec::new();
    let mut rule_spans: Vec<Span> = Vec::new();
    let mut used_w = 0usize;

    for (i, t) in Tab::ALL.iter().enumerate() {
        let on = *t == app.tab;
        let label = format!(" {} {} ", i + 1, t.title());
        let len = label.chars().count();
        used_w += len;

        tab_spans.push(if on {
            Span::styled(
                label,
                Style::default()
                    .fg(WHITE)
                    .bg(SURFACE)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled(label, Style::default().fg(MUTED).bg(SURFACE))
        });

        rule_spans.push(if on {
            Span::styled("━".repeat(len), Style::default().fg(WHITE).bg(SURFACE))
        } else {
            Span::styled("─".repeat(len), Style::default().fg(DIVIDER).bg(SURFACE))
        });

        if i + 1 < Tab::ALL.len() {
            tab_spans.push(Span::styled("  ", Style::default().bg(SURFACE)));
            rule_spans.push(Span::styled("──", Style::default().fg(DIVIDER).bg(SURFACE)));
            used_w += 2;
        }
    }

    let rem_w = (parts[0].width as usize).saturating_sub(used_w);
    if rem_w > 0 {
        rule_spans.push(Span::styled(
            "─".repeat(rem_w),
            Style::default().fg(DIVIDER).bg(SURFACE),
        ));
    }

    f.render_widget(
        Paragraph::new(Line::from(tab_spans)).style(Style::default().bg(SURFACE)),
        tab_row,
    );
    f.render_widget(
        Paragraph::new(Line::from(rule_spans)).style(Style::default().bg(SURFACE)),
        underline_row,
    );

    let body = parts[1];
    let Some(p) = app.project() else {
        empty_hint(f, body, "Press N to create your first project.");
        return;
    };
    match app.tab {
        Tab::Tasks => draw_tasks(f, body, app, p),
        Tab::Milestones => draw_milestones(f, body, app, p),
        Tab::Countdowns => draw_countdowns(f, body, app, p),
        Tab::Notes => draw_text(f, body, app, &p.notes, "No notes yet. Press Enter to write."),
        Tab::Plan => draw_text(
            f,
            body,
            app,
            &p.plan,
            "No plan yet. Press Enter to write implementation steps.",
        ),
    }
}

fn due_text(d: Option<NaiveDate>) -> (String, Color) {
    match d {
        None => (String::new(), MUTED),
        Some(d) => {
            let days = (d - Local::now().date_naive()).num_days();
            let txt = match days {
                i64::MIN..=-1 => format!("{}d overdue", -days),
                0 => "today".to_string(),
                1 => "tomorrow".to_string(),
                _ => format!("in {}d", days),
            };
            let c = if days < 0 {
                WHITE
            } else if days <= 1 {
                FG
            } else {
                MUTED
            };
            (format!("{} · {}", d.format("%d %b"), txt), c)
        }
    }
}

fn empty_hint(f: &mut Frame, area: Rect, msg: &str) {
    f.render_widget(
        Paragraph::new(Span::styled(msg.to_string(), Style::default().fg(MUTED).bg(SURFACE)))
            .style(Style::default().bg(SURFACE)),
        area,
    );
}

fn draw_tasks(f: &mut Frame, area: Rect, app: &App, p: &Project) {
    if p.tasks.is_empty() {
        return empty_hint(f, area, "No tasks yet. Press n to add one.");
    }
    let active = app.focus == Focus::Details;
    let total = p.tasks.len();
    let has_sb = total > area.height as usize;
    let w = area.width.saturating_sub(if has_sb { 2 } else { 0 }) as usize;
    let mut lines = Vec::with_capacity(total);

    for (i, t) in p.tasks.iter().enumerate() {
        let sel = active && i == app.item_sel;
        let bg = if sel { SEL_BG } else { SURFACE };
        let (due, due_c) = due_text(t.due);
        let check = if t.done { "◉" } else { "○" };
        let title_style = if t.done {
            Style::default()
                .fg(MUTED)
                .bg(bg)
                .add_modifier(Modifier::CROSSED_OUT)
        } else if sel {
            Style::default()
                .fg(WHITE)
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(FG).bg(bg)
        };

        let due_col = if due.is_empty() {
            String::new()
        } else {
            format!("{}  ", due)
        };
        let pri_pill = format!(" {:<4} ", t.priority.label().to_uppercase());
        let (pri_fg, pri_bg) = match t.priority {
            Priority::High => (BG, WHITE),
            Priority::Medium => (FG, PILL_BG),
            Priority::Low => (MUTED, PILL_BG),
        };
        let pri_style = if t.done {
            Style::default().fg(MUTED).bg(bg)
        } else {
            Style::default()
                .fg(pri_fg)
                .bg(pri_bg)
                .add_modifier(if t.priority == Priority::High {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                })
        };

        let right_w = due_col.chars().count() + pri_pill.len() + 1;
        let max_title = w.saturating_sub(4 + right_w);
        let title = truncate_str(&t.title, max_title);
        let used = 4 + title.chars().count() + right_w;
        let pad = " ".repeat(w.saturating_sub(used));

        lines.push(Line::from(vec![
            Span::styled(if sel { "▌ " } else { "  " }, Style::default().fg(WHITE).bg(bg)),
            Span::styled(
                format!("{} ", check),
                Style::default()
                    .fg(if t.done { MUTED } else { WHITE })
                    .bg(bg),
            ),
            Span::styled(title, title_style),
            Span::styled(pad, Style::default().bg(bg)),
            Span::styled(due_col, Style::default().fg(due_c).bg(bg)),
            Span::styled(pri_pill, pri_style),
            Span::styled(" ", Style::default().bg(bg)),
        ]));
    }
    let scroll = scroll_for(app.item_sel, area.height as usize, lines.len());
    f.render_widget(
        Paragraph::new(lines)
            .scroll((scroll as u16, 0))
            .style(Style::default().bg(SURFACE)),
        area,
    );
    draw_scrollbar(f, area, total, scroll);
}

fn draw_milestones(f: &mut Frame, area: Rect, app: &App, p: &Project) {
    if p.milestones.is_empty() {
        return empty_hint(f, area, "No milestones yet. Press n to add one.");
    }
    let active = app.focus == Focus::Details;
    let total_lines = p.milestones.len() * 2 - 1;
    let has_sb = total_lines > area.height as usize;
    let w = area.width.saturating_sub(if has_sb { 2 } else { 0 }) as usize;
    let mut lines = Vec::new();
    let last = p.milestones.len() - 1;

    for (i, m) in p.milestones.iter().enumerate() {
        let sel = active && i == app.item_sel;
        let bg = if sel { SEL_BG } else { SURFACE };
        let (due, due_c) = due_text(m.due);
        let node = if m.done { "◆" } else { "◇" };
        let title_style = if m.done {
            Style::default().fg(MUTED).bg(bg)
        } else if sel {
            Style::default()
                .fg(WHITE)
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(FG).bg(bg)
        };
        let due_str = if due.is_empty() {
            String::new()
        } else {
            format!("{} ", due)
        };
        let max_title = w.saturating_sub(4 + due_str.chars().count() + 1);
        let title = truncate_str(&m.title, max_title);
        let used = 4 + title.chars().count() + due_str.chars().count();
        let pad = " ".repeat(w.saturating_sub(used));

        lines.push(Line::from(vec![
            Span::styled(if sel { "▌ " } else { "  " }, Style::default().fg(WHITE).bg(bg)),
            Span::styled(
                format!("{} ", node),
                Style::default()
                    .fg(if m.done { SUBTLE } else { WHITE })
                    .bg(bg),
            ),
            Span::styled(title, title_style),
            Span::styled(pad, Style::default().bg(bg)),
            Span::styled(due_str, Style::default().fg(due_c).bg(bg)),
        ]));
        if i != last {
            lines.push(Line::from(Span::styled(
                "  │",
                Style::default().fg(DIVIDER).bg(SURFACE),
            )));
        }
    }
    let sel_line = app.item_sel * 2;
    let scroll = scroll_for(sel_line, area.height as usize, lines.len());
    f.render_widget(
        Paragraph::new(lines)
            .scroll((scroll as u16, 0))
            .style(Style::default().bg(SURFACE)),
        area,
    );
    draw_scrollbar(f, area, total_lines, scroll);
}

fn fmt_remaining(secs: i64) -> String {
    let s = secs.max(0);
    let (d, h, m, sec) = (s / 86400, (s % 86400) / 3600, (s % 3600) / 60, s % 60);
    if d > 0 {
        format!("{}d {:02}:{:02}:{:02}", d, h, m, sec)
    } else {
        format!("{:02}:{:02}:{:02}", h, m, sec)
    }
}

fn draw_countdowns(f: &mut Frame, area: Rect, app: &App, p: &Project) {
    if p.countdowns.is_empty() {
        return empty_hint(
            f,
            area,
            "No countdowns. Press n and type:  Deep work @ 25m",
        );
    }
    let active = app.focus == Focus::Details;
    let now = Local::now();
    let total_lines = p.countdowns.len() * 3;
    let has_sb = total_lines > area.height as usize;
    let w = area.width.saturating_sub(if has_sb { 2 } else { 0 }) as usize;
    let mut lines = Vec::new();

    for (i, c) in p.countdowns.iter().enumerate() {
        let sel = active && i == app.item_sel;
        let bg = if sel { SEL_BG } else { SURFACE };
        let remaining = (c.ends_at - now).num_seconds();
        let over = remaining <= 0;
        let time = if over {
            " time's up ".to_string()
        } else {
            format!(" {} ", fmt_remaining(remaining))
        };
        let label_style = if over {
            Style::default().fg(MUTED).bg(bg)
        } else if sel {
            Style::default()
                .fg(WHITE)
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(FG).bg(bg)
        };
        let max_label = w.saturating_sub(4 + time.chars().count() + 2);
        let label = truncate_str(&c.label, max_label);
        let used = 4 + label.chars().count() + time.chars().count() + 1;
        let pad = " ".repeat(w.saturating_sub(used));

        lines.push(Line::from(vec![
            Span::styled(if sel { "▌ " } else { "  " }, Style::default().fg(WHITE).bg(bg)),
            Span::styled(
                if over { "■ " } else { "▶ " },
                Style::default()
                    .fg(if over { MUTED } else { WHITE })
                    .bg(bg),
            ),
            Span::styled(label, label_style),
            Span::styled(pad, Style::default().bg(bg)),
            Span::styled(
                time,
                Style::default()
                    .fg(if over { MUTED } else { WHITE })
                    .bg(if over { bg } else { PILL_BG })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ", Style::default().bg(bg)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("    ", Style::default().bg(SURFACE)),
            Span::styled(
                format!("ends {}", c.ends_at.format("%a %d %b, %H:%M:%S")),
                Style::default().fg(MUTED).bg(SURFACE),
            ),
        ]));
        lines.push(Line::from(Span::styled("", Style::default().bg(SURFACE))));
    }
    let scroll = scroll_for(app.item_sel * 3, area.height as usize, lines.len());
    f.render_widget(
        Paragraph::new(lines)
            .scroll((scroll as u16, 0))
            .style(Style::default().bg(SURFACE)),
        area,
    );
    draw_scrollbar(f, area, total_lines, scroll);
}

fn draw_text(f: &mut Frame, area: Rect, app: &App, text: &str, empty: &str) {
    if app.input == Input::Editor {
        let ed = &app.editor;
        let h = area.height.saturating_sub(1) as usize;
        let mut top = ed.top;
        if ed.row < top {
            top = ed.row;
        }
        if ed.row >= top + h {
            top = ed.row + 1 - h;
        }
        let lines: Vec<Line> = ed
            .lines
            .iter()
            .skip(top)
            .take(h)
            .enumerate()
            .map(|(i, l)| {
                let is_cur = top + i == ed.row;
                let ln_fg = if is_cur { SUBTLE } else { BORDER };
                Line::from(vec![
                    Span::styled(
                        format!("{:>3} │ ", top + i + 1),
                        Style::default().fg(ln_fg).bg(SURFACE),
                    ),
                    Span::styled(l.clone(), Style::default().fg(FG).bg(SURFACE)),
                ])
            })
            .collect();
        let body = Rect {
            height: area.height.saturating_sub(1),
            ..area
        };
        f.render_widget(
            Paragraph::new(lines).style(Style::default().bg(SURFACE)),
            body,
        );
        let hint = Rect {
            y: area.y + area.height.saturating_sub(1),
            height: 1,
            ..area
        };
        f.render_widget(
            Paragraph::new(Span::styled(
                " EDITING · Esc to save and close ",
                Style::default()
                    .fg(WHITE)
                    .bg(SEL_BG)
                    .add_modifier(Modifier::BOLD),
            ))
            .style(Style::default().bg(SEL_BG)),
            hint,
        );
        let cx = area.x + 6 + ed.col as u16;
        let cy = area.y + (ed.row - top) as u16;
        if cx < area.x + area.width && cy < area.y + area.height {
            f.set_cursor_position((cx, cy));
        }
        return;
    }
    if text.trim().is_empty() {
        return empty_hint(f, area, empty);
    }
    f.render_widget(
        Paragraph::new(text.to_string())
            .wrap(Wrap { trim: false })
            .style(Style::default().fg(FG).bg(SURFACE)),
        area,
    );
}

fn scroll_for(sel: usize, height: usize, total: usize) -> usize {
    if height == 0 || total <= height {
        return 0;
    }
    sel.saturating_sub(height - 1).min(total - height)
}

fn draw_footer(f: &mut Frame, area: Rect, app: &App) {
    let rule_area = Rect { height: 1, ..area };
    let bar_area = Rect {
        y: area.y + 1,
        height: 1,
        ..area
    };

    draw_hairline(f, rule_area);
    f.render_widget(
        Block::default().style(Style::default().bg(SURFACE_ALT)),
        bar_area,
    );

    let keys: &[(&str, &str)] = match app.input {
        Input::Editor => &[("Esc", "save & close")],
        Input::Prompt(..) => &[("Enter", "confirm"), ("Esc", "cancel")],
        _ => &[
            ("↑↓", "move"),
            ("←→", "switch"),
            ("n", "new"),
            ("␣", "toggle"),
            ("e", "edit"),
            ("d", "due"),
            ("p", "priority"),
            ("x", "delete"),
            ("?", "help"),
            ("q", "quit"),
        ],
    };

    let mut spans = vec![Span::styled("  ", Style::default().bg(SURFACE_ALT))];
    for (k, d) in keys {
        spans.push(Span::styled(
            format!(" {} ", k),
            Style::default()
                .fg(FG)
                .bg(PILL_BG)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {}  ", d),
            Style::default().fg(MUTED).bg(SURFACE_ALT),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), bar_area);

    if !app.status.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(
                format!("{}  ", app.status),
                Style::default()
                    .fg(WHITE)
                    .bg(SURFACE_ALT)
                    .add_modifier(Modifier::BOLD),
            ))
            .alignment(Alignment::Right),
            bar_area,
        );
    }
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

fn modal(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_HI).bg(SURFACE_ALT))
        .title(Span::styled(
            format!(" {} ", title),
            Style::default()
                .fg(WHITE)
                .bg(SURFACE_ALT)
                .add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(SURFACE_ALT))
}

fn draw_prompt(f: &mut Frame, area: Rect, kind: PromptKind, buf: &str) {
    let r = centered(area, 64, 7);
    f.render_widget(Clear, r);
    let block = modal(kind.title());
    let inner = block.inner(r);
    f.render_widget(block, r);
    let body = inner.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });
    let lines = vec![
        Line::from(vec![
            Span::styled("› ", Style::default().fg(SUBTLE).bg(SURFACE_ALT)),
            Span::styled(
                buf.to_string(),
                Style::default()
                    .fg(WHITE)
                    .bg(SURFACE_ALT)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            kind.hint().to_string(),
            Style::default().fg(MUTED).bg(SURFACE_ALT),
        )),
    ];
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(SURFACE_ALT)),
        body,
    );
    f.set_cursor_position((body.x + 2 + buf.chars().count() as u16, body.y));
}

fn draw_confirm(f: &mut Frame, area: Rect, app: &App) {
    let what = if app.focus == Focus::Projects {
        format!(
            "project \"{}\"",
            app.project().map(|p| p.name.as_str()).unwrap_or("")
        )
    } else {
        "this item".to_string()
    };
    let r = centered(area, 52, 6);
    f.render_widget(Clear, r);
    let block = modal("Delete");
    let inner = block.inner(r);
    f.render_widget(block, r);
    let body = inner.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });
    let lines = vec![
        Line::from(Span::styled(
            format!("Delete {}?", what),
            Style::default()
                .fg(WHITE)
                .bg(SURFACE_ALT)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "y / Enter to confirm · any other key cancels",
            Style::default().fg(MUTED).bg(SURFACE_ALT),
        )),
    ];
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(SURFACE_ALT)),
        body,
    );
}

fn draw_help(f: &mut Frame, area: Rect) {
    let rows = [
        ("↑ ↓", "move selection"),
        ("← →", "switch tabs / pane"),
        ("Tab", "toggle project list and details"),
        ("1–5", "jump to Tasks, Milestones, Countdowns, Notes, Plan"),
        ("n", "new item (project when list is focused)"),
        ("N", "new project"),
        ("Enter / e", "edit item, notes or plan"),
        ("Space", "tick task or milestone"),
        ("p", "cycle task priority"),
        ("d", "set due date"),
        ("K / J", "move item up / down"),
        ("x", "delete"),
        ("r", "rename project"),
        ("q / Ctrl+C", "quit"),
    ];
    let r = centered(area, 72, rows.len() as u16 + 4);
    f.render_widget(Clear, r);
    let block = modal("Shortcuts");
    let inner = block.inner(r);
    f.render_widget(block, r);
    let body = inner.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });
    let mut lines = Vec::with_capacity(rows.len());
    for (k, d) in rows {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<16}", k),
                Style::default()
                    .fg(WHITE)
                    .bg(SURFACE_ALT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(d, Style::default().fg(SUBTLE).bg(SURFACE_ALT)),
        ]));
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(SURFACE_ALT)),
        body,
    );
}

fn draw_alert(f: &mut Frame, area: Rect, msg: &str) {
    let r = centered(area, 58, 9);
    f.render_widget(Clear, r);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(WHITE).bg(SURFACE_ALT))
        .style(Style::default().bg(SURFACE_ALT));
    let inner = block.inner(r);
    f.render_widget(block, r);

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  ⏰  TIME'S UP  ",
            Style::default()
                .fg(BG)
                .bg(WHITE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            msg.to_string(),
            Style::default()
                .fg(WHITE)
                .bg(SURFACE_ALT)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "press any key to dismiss",
            Style::default().fg(MUTED).bg(SURFACE_ALT),
        )),
    ];
    f.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .style(Style::default().bg(SURFACE_ALT)),
        inner,
    );
}
