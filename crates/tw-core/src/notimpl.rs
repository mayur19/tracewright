//! Marker error for features that are planned but not built yet. Every
//! instance names the task in `docs/TASKS.md` that will build it.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotImplemented {
    pub task: &'static str,
    pub what: &'static str,
}

impl NotImplemented {
    pub const fn new(task: &'static str, what: &'static str) -> Self {
        NotImplemented { task, what }
    }
}

impl fmt::Display for NotImplemented {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not implemented: {} ({})", self.what, self.task)
    }
}

impl std::error::Error for NotImplemented {}
