use chrono::{Duration, Local, NaiveDate};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::model::*;
use crate::{sound, storage};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    Projects,
    Details,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Tasks,
    Milestones,
    Countdowns,
    Notes,
    Plan,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Tasks, Tab::Milestones, Tab::Countdowns, Tab::Notes, Tab::Plan];
    pub fn title(self) -> &'static str {
        match self {
            Tab::Tasks => "Tasks",
            Tab::Milestones => "Milestones",
            Tab::Countdowns => "Countdowns",
            Tab::Notes => "Notes",
            Tab::Plan => "Plan",
        }
    }
    pub fn index(self) -> usize {
        Tab::ALL.iter().position(|t| *t == self).unwrap()
    }
    fn step(self, d: i32) -> Tab {
        let n = Tab::ALL.len() as i32;
        Tab::ALL[((self.index() as i32 + d).rem_euclid(n)) as usize]
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Input {
    None,
    /// Single-line text prompt: (what we are creating/editing, buffer)
    Prompt(PromptKind, String),
    /// Multi-line editor for notes / plan
    Editor,
    ConfirmDelete,
    Help,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PromptKind {
    NewProject,
    RenameProject,
    NewTask,
    EditTask,
    NewMilestone,
    EditMilestone,
    NewCountdown,
    Due,
}

impl PromptKind {
    pub fn title(self) -> &'static str {
        match self {
            PromptKind::NewProject => "New project",
            PromptKind::RenameProject => "Rename project",
            PromptKind::NewTask => "New task",
            PromptKind::EditTask => "Edit task",
            PromptKind::NewMilestone => "New milestone",
            PromptKind::EditMilestone => "Edit milestone",
            PromptKind::NewCountdown => "New countdown",
            PromptKind::Due => "Due date",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            PromptKind::NewCountdown => "label @ 25m   (units: s, m, h, d — e.g. \"Deep work @ 1h30m\")",
            PromptKind::Due => "YYYY-MM-DD, +3d for relative, or empty to clear",
            _ => "Enter to confirm · Esc to cancel",
        }
    }
}

pub struct Editor {
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
    pub top: usize,
}

impl Editor {
    pub fn from(text: &str) -> Self {
        let mut lines: Vec<String> = text.split('\n').map(|s| s.to_string()).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        let row = lines.len() - 1;
        let col = lines[row].chars().count();
        Editor { lines, row, col, top: 0 }
    }
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }
    fn byte(&self, row: usize, col: usize) -> usize {
        self.lines[row].char_indices().nth(col).map(|(i, _)| i).unwrap_or(self.lines[row].len())
    }
    fn len(&self, row: usize) -> usize {
        self.lines[row].chars().count()
    }
    pub fn key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                let b = self.byte(self.row, self.col);
                self.lines[self.row].insert(b, c);
                self.col += 1;
            }
            KeyCode::Enter => {
                let b = self.byte(self.row, self.col);
                let rest = self.lines[self.row].split_off(b);
                self.lines.insert(self.row + 1, rest);
                self.row += 1;
                self.col = 0;
            }
            KeyCode::Tab => {
                for _ in 0..2 {
                    let b = self.byte(self.row, self.col);
                    self.lines[self.row].insert(b, ' ');
                    self.col += 1;
                }
            }
            KeyCode::Backspace => {
                if self.col > 0 {
                    let b = self.byte(self.row, self.col - 1);
                    self.lines[self.row].remove(b);
                    self.col -= 1;
                } else if self.row > 0 {
                    let cur = self.lines.remove(self.row);
                    self.row -= 1;
                    self.col = self.len(self.row);
                    self.lines[self.row].push_str(&cur);
                }
            }
            KeyCode::Delete => {
                if self.col < self.len(self.row) {
                    let b = self.byte(self.row, self.col);
                    self.lines[self.row].remove(b);
                } else if self.row + 1 < self.lines.len() {
                    let next = self.lines.remove(self.row + 1);
                    self.lines[self.row].push_str(&next);
                }
            }
            KeyCode::Left => {
                if self.col > 0 {
                    self.col -= 1;
                } else if self.row > 0 {
                    self.row -= 1;
                    self.col = self.len(self.row);
                }
            }
            KeyCode::Right => {
                if self.col < self.len(self.row) {
                    self.col += 1;
                } else if self.row + 1 < self.lines.len() {
                    self.row += 1;
                    self.col = 0;
                }
            }
            KeyCode::Up => {
                if self.row > 0 {
                    self.row -= 1;
                    self.col = self.col.min(self.len(self.row));
                }
            }
            KeyCode::Down => {
                if self.row + 1 < self.lines.len() {
                    self.row += 1;
                    self.col = self.col.min(self.len(self.row));
                }
            }
            KeyCode::Home => self.col = 0,
            KeyCode::End => self.col = self.len(self.row),
            _ => {}
        }
    }
}

pub struct App {
    pub data: Data,
    pub focus: Focus,
    pub tab: Tab,
    pub project_sel: usize,
    pub item_sel: usize,
    pub input: Input,
    pub editor: Editor,
    pub should_quit: bool,
    pub alert: Option<String>,
    pub alert_until: Option<chrono::DateTime<Local>>,
    pub status: String,
    dirty: bool,
}

impl App {
    pub fn load() -> Self {
        let mut data = storage::load();
        if data.projects.is_empty() {
            let mut p = Project::new("Welcome");
            p.tasks.push(Task { title: "Press n to add a task".into(), done: false, priority: Priority::High, due: None });
            p.tasks.push(Task { title: "Press Space to tick a task off".into(), done: false, priority: Priority::Medium, due: None });
            p.tasks.push(Task { title: "Press ? for every shortcut".into(), done: false, priority: Priority::Low, due: None });
            p.notes = "Notes live here. Press Enter on this tab to edit.\n".into();
            p.plan = "Write implementation steps here.\n\n1. Sketch the idea\n2. Break it down\n3. Ship it".into();
            data.projects.push(p);
        }
        App {
            data,
            focus: Focus::Projects,
            tab: Tab::Tasks,
            project_sel: 0,
            item_sel: 0,
            input: Input::None,
            editor: Editor::from(""),
            should_quit: false,
            alert: None,
            alert_until: None,
            status: String::new(),
            dirty: false,
        }
    }

    pub fn save(&self) {
        storage::save(&self.data);
    }

    pub fn project(&self) -> Option<&Project> {
        self.data.projects.get(self.project_sel)
    }
    fn project_mut(&mut self) -> Option<&mut Project> {
        self.data.projects.get_mut(self.project_sel)
    }

    pub fn item_count(&self) -> usize {
        match (self.project(), self.tab) {
            (Some(p), Tab::Tasks) => p.tasks.len(),
            (Some(p), Tab::Milestones) => p.milestones.len(),
            (Some(p), Tab::Countdowns) => p.countdowns.len(),
            _ => 0,
        }
    }

    fn clamp(&mut self) {
        if self.data.projects.is_empty() {
            self.project_sel = 0;
        } else if self.project_sel >= self.data.projects.len() {
            self.project_sel = self.data.projects.len() - 1;
        }
        let n = self.item_count();
        if n == 0 {
            self.item_sel = 0;
        } else if self.item_sel >= n {
            self.item_sel = n - 1;
        }
    }

    /// Called every frame: fires countdown alerts, expires the banner, autosaves.
    pub fn tick(&mut self) {
        let now = Local::now();
        let mut fired: Vec<String> = Vec::new();
        for p in self.data.projects.iter_mut() {
            for c in p.countdowns.iter_mut() {
                if !c.fired && c.ends_at <= now {
                    c.fired = true;
                    fired.push(format!("{}  ·  {}", c.label, p.name));
                }
            }
        }
        if !fired.is_empty() {
            self.alert = Some(fired.join("   |   "));
            self.alert_until = None; // stays until dismissed
            sound::alert();
            self.dirty = true;
        }
        if self.dirty {
            self.save();
            self.dirty = false;
        }
    }

    pub fn on_key(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }
        // Dismiss the alert banner with any key (the key is consumed).
        if self.alert.is_some() {
            self.alert = None;
            return;
        }
        self.status.clear();
        match self.input.clone() {
            Input::None => self.key_normal(k),
            Input::Prompt(kind, buf) => self.key_prompt(k, kind, buf),
            Input::Editor => self.key_editor(k),
            Input::ConfirmDelete => self.key_confirm(k),
            Input::Help => self.input = Input::None,
        }
        self.clamp();
        self.dirty = true;
    }

    fn key_normal(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.input = Input::Help,
            KeyCode::Tab => {
                self.focus = if self.focus == Focus::Projects { Focus::Details } else { Focus::Projects };
            }
            KeyCode::Left => {
                if self.focus == Focus::Details {
                    if self.tab.index() == 0 {
                        self.focus = Focus::Projects;
                    } else {
                        self.tab = self.tab.step(-1);
                        self.item_sel = 0;
                    }
                }
            }
            KeyCode::Right => {
                if self.focus == Focus::Projects {
                    self.focus = Focus::Details;
                } else {
                    self.tab = self.tab.step(1);
                    self.item_sel = 0;
                }
            }
            KeyCode::Up => match self.focus {
                Focus::Projects => {
                    self.project_sel = self.project_sel.saturating_sub(1);
                    self.item_sel = 0;
                }
                Focus::Details => self.item_sel = self.item_sel.saturating_sub(1),
            },
            KeyCode::Down => match self.focus {
                Focus::Projects => {
                    if self.project_sel + 1 < self.data.projects.len() {
                        self.project_sel += 1;
                    }
                    self.item_sel = 0;
                }
                Focus::Details => {
                    if self.item_sel + 1 < self.item_count() {
                        self.item_sel += 1;
                    }
                }
            },
            KeyCode::Char('1') => self.jump(Tab::Tasks),
            KeyCode::Char('2') => self.jump(Tab::Milestones),
            KeyCode::Char('3') => self.jump(Tab::Countdowns),
            KeyCode::Char('4') => self.jump(Tab::Notes),
            KeyCode::Char('5') => self.jump(Tab::Plan),
            KeyCode::Char('n') => self.new_item(),
            KeyCode::Char('N') => self.input = Input::Prompt(PromptKind::NewProject, String::new()),
            KeyCode::Char('r') => {
                if self.focus == Focus::Projects {
                    if let Some(p) = self.project() {
                        self.input = Input::Prompt(PromptKind::RenameProject, p.name.clone());
                    }
                }
            }
            KeyCode::Char('e') | KeyCode::Enter => self.edit_item(),
            KeyCode::Char(' ') => self.toggle(),
            KeyCode::Char('p') => self.cycle_priority(),
            KeyCode::Char('d') => self.ask_due(),
            KeyCode::Char('x') | KeyCode::Delete => {
                if self.focus == Focus::Projects || self.item_count() > 0 {
                    self.input = Input::ConfirmDelete;
                }
            }
            KeyCode::Char('K') => self.reorder(-1),
            KeyCode::Char('J') => self.reorder(1),
            _ => {}
        }
    }

    fn jump(&mut self, t: Tab) {
        self.tab = t;
        self.focus = Focus::Details;
        self.item_sel = 0;
    }

    fn new_item(&mut self) {
        if self.focus == Focus::Projects {
            self.input = Input::Prompt(PromptKind::NewProject, String::new());
            return;
        }
        let kind = match self.tab {
            Tab::Tasks => PromptKind::NewTask,
            Tab::Milestones => PromptKind::NewMilestone,
            Tab::Countdowns => PromptKind::NewCountdown,
            Tab::Notes | Tab::Plan => {
                self.open_editor();
                return;
            }
        };
        self.input = Input::Prompt(kind, String::new());
    }

    fn open_editor(&mut self) {
        if let Some(p) = self.project() {
            let text = if self.tab == Tab::Notes { p.notes.clone() } else { p.plan.clone() };
            self.editor = Editor::from(&text);
            self.input = Input::Editor;
        }
    }

    fn edit_item(&mut self) {
        if self.focus == Focus::Projects {
            self.focus = Focus::Details;
            return;
        }
        let i = self.item_sel;
        match self.tab {
            Tab::Tasks => {
                if let Some(t) = self.project().and_then(|p| p.tasks.get(i)) {
                    self.input = Input::Prompt(PromptKind::EditTask, t.title.clone());
                }
            }
            Tab::Milestones => {
                if let Some(m) = self.project().and_then(|p| p.milestones.get(i)) {
                    self.input = Input::Prompt(PromptKind::EditMilestone, m.title.clone());
                }
            }
            Tab::Countdowns => {}
            Tab::Notes | Tab::Plan => self.open_editor(),
        }
    }

    fn toggle(&mut self) {
        if self.focus != Focus::Details {
            return;
        }
        let i = self.item_sel;
        let tab = self.tab;
        if let Some(p) = self.project_mut() {
            match tab {
                Tab::Tasks => {
                    if let Some(t) = p.tasks.get_mut(i) {
                        t.done = !t.done;
                    }
                }
                Tab::Milestones => {
                    if let Some(m) = p.milestones.get_mut(i) {
                        m.done = !m.done;
                    }
                }
                _ => {}
            }
        }
    }

    fn cycle_priority(&mut self) {
        let i = self.item_sel;
        if self.focus == Focus::Details && self.tab == Tab::Tasks {
            if let Some(t) = self.project_mut().and_then(|p| p.tasks.get_mut(i)) {
                t.priority = t.priority.next();
            }
        }
    }

    fn ask_due(&mut self) {
        if self.focus != Focus::Details {
            return;
        }
        let i = self.item_sel;
        let cur = match self.tab {
            Tab::Tasks => self.project().and_then(|p| p.tasks.get(i)).map(|t| t.due),
            Tab::Milestones => self.project().and_then(|p| p.milestones.get(i)).map(|m| m.due),
            _ => None,
        };
        if let Some(d) = cur {
            let s = d.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
            self.input = Input::Prompt(PromptKind::Due, s);
        }
    }

    fn reorder(&mut self, d: i32) {
        let i = self.item_sel;
        let tab = self.tab;
        let focus = self.focus;
        let psel = self.project_sel;
        let to = i as i32 + d;
        if to < 0 {
            return;
        }
        let to = to as usize;
        if focus == Focus::Projects {
            let to = psel as i32 + d;
            if to >= 0 && (to as usize) < self.data.projects.len() {
                self.data.projects.swap(psel, to as usize);
                self.project_sel = to as usize;
            }
            return;
        }
        let mut moved = false;
        if let Some(p) = self.project_mut() {
            match tab {
                Tab::Tasks if to < p.tasks.len() => {
                    p.tasks.swap(i, to);
                    moved = true;
                }
                Tab::Milestones if to < p.milestones.len() => {
                    p.milestones.swap(i, to);
                    moved = true;
                }
                _ => {}
            }
        }
        if moved {
            self.item_sel = to;
        }
    }

    fn key_prompt(&mut self, k: KeyEvent, kind: PromptKind, mut buf: String) {
        match k.code {
            KeyCode::Esc => self.input = Input::None,
            KeyCode::Enter => {
                self.input = Input::None;
                self.commit(kind, buf.trim().to_string());
            }
            KeyCode::Backspace => {
                buf.pop();
                self.input = Input::Prompt(kind, buf);
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                buf.push(c);
                self.input = Input::Prompt(kind, buf);
            }
            _ => {}
        }
    }

    fn commit(&mut self, kind: PromptKind, text: String) {
        let i = self.item_sel;
        match kind {
            PromptKind::NewProject => {
                if !text.is_empty() {
                    self.data.projects.push(Project::new(&text));
                    self.project_sel = self.data.projects.len() - 1;
                    self.item_sel = 0;
                }
            }
            PromptKind::RenameProject => {
                if !text.is_empty() {
                    if let Some(p) = self.project_mut() {
                        p.name = text;
                    }
                }
            }
            PromptKind::NewTask => {
                if !text.is_empty() {
                    if let Some(p) = self.project_mut() {
                        p.tasks.push(Task { title: text, done: false, priority: Priority::Medium, due: None });
                    }
                    self.item_sel = self.item_count().saturating_sub(1);
                }
            }
            PromptKind::EditTask => {
                if !text.is_empty() {
                    if let Some(t) = self.project_mut().and_then(|p| p.tasks.get_mut(i)) {
                        t.title = text;
                    }
                }
            }
            PromptKind::NewMilestone => {
                if !text.is_empty() {
                    if let Some(p) = self.project_mut() {
                        p.milestones.push(Milestone { title: text, done: false, due: None });
                    }
                    self.item_sel = self.item_count().saturating_sub(1);
                }
            }
            PromptKind::EditMilestone => {
                if !text.is_empty() {
                    if let Some(m) = self.project_mut().and_then(|p| p.milestones.get_mut(i)) {
                        m.title = text;
                    }
                }
            }
            PromptKind::NewCountdown => match parse_countdown(&text) {
                Some((label, secs)) => {
                    if let Some(p) = self.project_mut() {
                        p.countdowns.push(Countdown {
                            label,
                            ends_at: Local::now() + Duration::seconds(secs),
                            fired: false,
                        });
                    }
                    self.item_sel = self.item_count().saturating_sub(1);
                }
                None => self.status = "Couldn't read that. Try:  Deep work @ 25m".into(),
            },
            PromptKind::Due => {
                let parsed = parse_due(&text);
                match parsed {
                    Ok(d) => {
                        let tab = self.tab;
                        if let Some(p) = self.project_mut() {
                            match tab {
                                Tab::Tasks => {
                                    if let Some(t) = p.tasks.get_mut(i) {
                                        t.due = d;
                                    }
                                }
                                Tab::Milestones => {
                                    if let Some(m) = p.milestones.get_mut(i) {
                                        m.due = d;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    Err(_) => self.status = "Use YYYY-MM-DD or +3d".into(),
                }
            }
        }
    }

    fn key_editor(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => {
                let text = self.editor.text();
                let tab = self.tab;
                if let Some(p) = self.project_mut() {
                    if tab == Tab::Notes {
                        p.notes = text;
                    } else {
                        p.plan = text;
                    }
                }
                self.input = Input::None;
                self.status = "Saved".into();
            }
            _ => self.editor.key(k),
        }
    }

    fn key_confirm(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Char('y') | KeyCode::Enter => {
                self.input = Input::None;
                self.delete();
            }
            _ => self.input = Input::None,
        }
    }

    fn delete(&mut self) {
        let i = self.item_sel;
        if self.focus == Focus::Projects {
            if self.project_sel < self.data.projects.len() {
                self.data.projects.remove(self.project_sel);
            }
            return;
        }
        let tab = self.tab;
        if let Some(p) = self.project_mut() {
            match tab {
                Tab::Tasks if i < p.tasks.len() => {
                    p.tasks.remove(i);
                }
                Tab::Milestones if i < p.milestones.len() => {
                    p.milestones.remove(i);
                }
                Tab::Countdowns if i < p.countdowns.len() => {
                    p.countdowns.remove(i);
                }
                _ => {}
            }
        }
    }
}

/// "Deep work @ 1h30m" -> ("Deep work", 5400). Without a label, uses "Countdown".
pub fn parse_countdown(s: &str) -> Option<(String, i64)> {
    let (label, dur) = match s.rsplit_once('@') {
        Some((l, d)) => (l.trim().to_string(), d.trim().to_string()),
        None => (String::new(), s.trim().to_string()),
    };
    let secs = parse_duration(&dur)?;
    if secs <= 0 {
        return None;
    }
    let label = if label.is_empty() { "Countdown".to_string() } else { label };
    Some((label, secs))
}

pub fn parse_duration(s: &str) -> Option<i64> {
    let mut total = 0i64;
    let mut num = String::new();
    let mut seen = false;
    for ch in s.chars().filter(|c| !c.is_whitespace()) {
        if ch.is_ascii_digit() {
            num.push(ch);
        } else {
            let n: i64 = num.parse().ok()?;
            num.clear();
            total += match ch.to_ascii_lowercase() {
                's' => n,
                'm' => n * 60,
                'h' => n * 3600,
                'd' => n * 86400,
                _ => return None,
            };
            seen = true;
        }
    }
    if !num.is_empty() {
        // bare number means minutes
        total += num.parse::<i64>().ok()? * 60;
        seen = true;
    }
    if seen { Some(total) } else { None }
}

pub fn parse_due(s: &str) -> Result<Option<NaiveDate>, ()> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    if let Some(rest) = s.strip_prefix('+') {
        let secs = parse_duration(rest).ok_or(())?;
        return Ok(Some((Local::now() + Duration::seconds(secs)).date_naive()));
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map(Some).map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durations() {
        assert_eq!(parse_duration("25m"), Some(1500));
        assert_eq!(parse_duration("1h30m"), Some(5400));
        assert_eq!(parse_duration("90s"), Some(90));
        assert_eq!(parse_duration("2d"), Some(172800));
        assert_eq!(parse_duration("10"), Some(600));
        assert_eq!(parse_duration("abc"), None);
    }
    #[test]
    fn countdowns() {
        assert_eq!(parse_countdown("Deep work @ 25m"), Some(("Deep work".into(), 1500)));
        assert_eq!(parse_countdown("45m"), Some(("Countdown".into(), 2700)));
        assert_eq!(parse_countdown("x @ 0m"), None);
    }
    #[test]
    fn due() {
        assert!(parse_due("").unwrap().is_none());
        assert!(parse_due("2026-12-25").unwrap().is_some());
        assert!(parse_due("+3d").unwrap().is_some());
        assert!(parse_due("nope").is_err());
    }
}
