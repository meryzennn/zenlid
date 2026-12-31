//! A short list of tasks, and the line in which a new one is typed.

use serde::{Deserialize, Serialize};

/// Longest task, in characters.
pub const LONGEST: usize = 120;
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub text: String,
    /// When it was finished, in Unix seconds.
    #[serde(default)]
    pub done: Option<i64>,
}

/// Open tasks with the newest first, and then the finished ones with the latest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    tasks: Vec<Task>,
}

impl Todo {
    #[must_use]
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    /// Returns the ID of the new task. A blank line is none, and a full list takes no more.
    pub fn add(&mut self, text: &str) -> Option<u64> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() || self.tasks.len() >= MOST {
            return None;
        }
        let id = self.tasks.iter().map(|task| task.id).max().unwrap_or(0) + 1;
        let task = Task {
            id,
            text: text.chars().take(LONGEST).collect(),
            done: None,
        };
        self.tasks.insert(0, task);
        Some(id)
    }

    /// Finishes a task or opens it again, and moves it to the top of its group.
    pub fn toggle(&mut self, id: u64, now: i64) -> Option<bool> {
        let mut task = self.remove(id)?;
        let done = task.done.is_none();
        task.done = done.then_some(now);
        let at = if done { self.open() } else { 0 };
        self.tasks.insert(at, task);
        Some(done)
    }

    pub fn remove(&mut self, id: u64) -> Option<Task> {
        let at = self.tasks.iter().position(|task| task.id == id)?;
        Some(self.tasks.remove(at))
    }

    /// Removes the tasks that were finished before a moment. Returns whether there were any.
    pub fn forget(&mut self, before: i64) -> bool {
        let count = self.tasks.len();
        self.tasks
            .retain(|task| task.done.is_none_or(|at| at >= before));
        self.tasks.len() != count
    }

    #[must_use]
    pub fn open(&self) -> usize {
        self.tasks.iter().filter(|task| task.done.is_none()).count()
    }
}

/// One line of text with a caret.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    text: Vec<char>,
    /// Characters before the caret.
    at: usize,
}

impl Field {
    #[must_use]
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// The part before the caret, to find its place on the screen.
    #[must_use]
    pub fn before(&self) -> String {
        self.text[..self.at].iter().collect()
    }

    /// Takes typed or pasted text. Line breaks become spaces.
    pub fn insert(&mut self, text: &str) {
        for c in text.chars() {
            if self.text.len() >= LONGEST {
                break;
            }
            let c = if c.is_whitespace() { ' ' } else { c };
            if !c.is_control() {
                self.text.insert(self.at, c);
                self.at += 1;
            }
        }
    }

    pub fn backspace(&mut self) {
        if self.at > 0 {
            self.at -= 1;
            self.text.remove(self.at);
        }
    }

    pub fn delete(&mut self) {
        if self.at < self.text.len() {
            self.text.remove(self.at);
        }
    }

    /// Removes the word before the caret.
    pub fn backspace_word(&mut self) {
        while self.at > 0 && self.text[self.at - 1] == ' ' {
            self.backspace();
        }
        while self.at > 0 && self.text[self.at - 1] != ' ' {
            self.backspace();
        }
    }

    /// Moves the caret. A large number goes to an end.
    pub fn go(&mut self, steps: isize) {
        self.at = self.at.saturating_add_signed(steps).min(self.text.len());
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(todo: &Todo) -> Vec<(&str, bool)> {
        todo.tasks()
            .iter()
            .map(|task| (task.text.as_str(), task.done.is_some()))
            .collect()
    }

    #[test]
    fn finished_tasks_go_below_open_ones_and_leave_the_next_day() {
        let mut todo = Todo::default();
        let [a, b, c] = ["a", "  b \n b ", "c"].map(|text| todo.add(text).unwrap());
        assert_eq!(todo.add(" \t "), None);
        assert_eq!(todo.toggle(c, 100), Some(true));
        assert_eq!(todo.toggle(a, 200), Some(true));
        assert_eq!(list(&todo), [("b b", false), ("a", true), ("c", true)]);
        assert_eq!(todo.toggle(c, 300), Some(false));
        assert_eq!(list(&todo), [("c", false), ("b b", false), ("a", true)]);
        assert!(!todo.forget(200) && todo.forget(201));
        assert_eq!((todo.open(), todo.tasks().len()), (2, 2));
        assert_eq!(todo.toggle(a, 1), None);
        // An ID is never used twice while the list still knows it.
        assert!(todo.add("d").unwrap() > b);
        let saved = serde_json::to_string(&todo).unwrap();
        assert_eq!(serde_json::from_str::<Todo>(&saved).unwrap(), todo);
    }

    #[test]
    fn the_line_edits_at_its_caret() {
        let mut field = Field::default();
        field.insert("buy mil\r\nk\u{7}");
        assert_eq!(field.text(), "buy mil  k");
        field.go(-1);
        field.backspace();
        field.backspace();
        assert_eq!(
            (field.before().as_str(), field.text().as_str()),
            ("buy mil", "buy milk")
        );
        field.go(isize::MIN);
        field.backspace();
        field.delete();
        field.insert("B");
        field.go(isize::MAX);
        field.insert(" é😀");
        field.backspace();
        assert_eq!(field.text(), "Buy milk é");
        field.backspace_word();
        assert_eq!(field.text(), "Buy milk ");
        field.backspace_word();
        assert_eq!(field.text(), "Buy ");
        field.insert(&"x".repeat(500));
        assert_eq!(field.text().chars().count(), LONGEST);
    }
}
