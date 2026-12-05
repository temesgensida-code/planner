use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    Low,
    Medium,
    High,
}

impl Priority {
    pub fn next(self) -> Self {
        match self {
            Priority::Low => Priority::Medium,
            Priority::Medium => Priority::High,
            Priority::High => Priority::Low,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Medium => "med",
            Priority::High => "high",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub title: String,
    pub done: bool,
    pub priority: Priority,
    pub due: Option<NaiveDate>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Milestone {
    pub title: String,
    pub done: bool,
    pub due: Option<NaiveDate>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Countdown {
    pub label: String,
    pub ends_at: DateTime<Local>,
    #[serde(default)]
    pub fired: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Project {
    pub name: String,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub milestones: Vec<Milestone>,
    #[serde(default)]
    pub countdowns: Vec<Countdown>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub plan: String,
}

impl Project {
    pub fn new(name: &str) -> Self {
        Project { name: name.to_string(), ..Default::default() }
    }
    pub fn progress(&self) -> (usize, usize) {
        let done = self.tasks.iter().filter(|t| t.done).count();
        (done, self.tasks.len())
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Data {
    pub projects: Vec<Project>,
}
