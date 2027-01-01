use std::collections::{HashMap, HashSet};

type Pending<'a> = HashMap<usize, &'a str>;

/// Ensures that each result bound to a name is handled exactly once.
#[derive(Default)]
pub(super) struct ResultTracker<'a> {
    unhandled: Pending<'a>,
    next_id: usize,
    /// Results captured by each enclosing function, which it may not use.
    captured: Vec<HashSet<usize>>,
}

impl<'a> ResultTracker<'a> {
    pub(super) fn track(&mut self, name: &'a str) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.unhandled.insert(id, name);
        id
    }

    pub(super) fn consume(&mut self, id: usize, name: &str) -> Result<(), String> {
        if self.unhandled.remove(&id).is_some() {
            Ok(())
        } else if self.captured.last().is_some_and(|ids| ids.contains(&id)) {
            Err(format!("result binding '{name}' cannot be captured by a function"))
        } else {
            Err(format!("result binding '{name}' was already used"))
        }
    }

    /// Checks a result at the end of the scope that bound it.
    pub(super) fn close(&mut self, id: usize) -> Result<(), String> {
        match self.unhandled.remove(&id) {
            Some(name) => Err(format!("result binding '{name}' must be handled or propagated")),
            None => Ok(()),
        }
    }

    pub(super) fn require_handled(&self, operation: &str) -> Result<(), String> {
        match self.unhandled.values().next() {
            Some(name) => Err(format!("result binding '{name}' must be handled before {operation}")),
            None => Ok(()),
        }
    }

    pub(super) fn snapshot(&self) -> Pending<'a> {
        self.unhandled.clone()
    }

    pub(super) fn restore(&mut self, pending: Pending<'a>) {
        self.unhandled = pending;
    }

    /// Keeps results unhandled if another branch left them that way.
    pub(super) fn join(&mut self, other: Pending<'a>) {
        self.unhandled.extend(other);
    }

    pub(super) fn enter_function(&mut self, captured: HashSet<usize>) -> Pending<'a> {
        self.captured.push(captured);
        std::mem::take(&mut self.unhandled)
    }

    pub(super) fn leave_function(&mut self, outer: Pending<'a>) {
        self.captured.pop();
        self.unhandled = outer;
    }
}
