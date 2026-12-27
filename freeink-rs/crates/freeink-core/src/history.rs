use crate::model::{Item, Page};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub const MAX_HISTORY: usize = 45;

/// A snapshot shares its items with the page until an edit replaces them.
pub type PageSnapshot = Page;

impl From<&Page> for PageSnapshot {
    fn from(page: &Page) -> Self {
        page.clone()
    }
}

#[derive(Debug, Clone)]
pub struct HistorySnapshot {
    pub pages: Vec<Arc<PageSnapshot>>,
}

/// Zero-copy-on-unchanged-item undo/redo stack mirroring `snapshotPages` in JS.
#[derive(Debug, Default)]
pub struct HistoryStack {
    past: VecDeque<HistorySnapshot>,
    future: Vec<HistorySnapshot>,
}

impl HistoryStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn last(&self) -> Option<&HistorySnapshot> {
        self.past.back()
    }

    pub fn push(&mut self, snapshot: HistorySnapshot) {
        if self.past.len() >= MAX_HISTORY {
            self.past.pop_front();
        }
        self.past.push_back(snapshot);
        self.future.clear();
    }

    pub fn undo(&mut self, current: HistorySnapshot) -> Option<HistorySnapshot> {
        let prev = self.past.pop_back()?;
        self.future.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: HistorySnapshot) -> Option<HistorySnapshot> {
        let next = self.future.pop()?;
        self.past.push_back(current);
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }

    /// Another device changed the note from `before` to `after`. No step may take that back.
    pub fn carry(&mut self, before: &[Page], after: &[Page]) {
        if !self.can_undo() && !self.can_redo() {
            return;
        }
        let old: HashMap<_, _> = before.iter().map(|p| (&p.id, p)).collect();
        let positions: HashMap<_, _> = after.iter().enumerate().map(|(i, p)| (&p.id, i)).collect();
        let mut changed = HashMap::new();
        let mut added = Vec::new();
        for (i, page) in after.iter().enumerate() {
            match old.get(&page.id) {
                Some(previous) if !previous.same_content(page) => {
                    changed.insert(&page.id, (*previous, page));
                }
                None => added.push((i, Arc::new(page.clone()))),
                _ => {}
            }
        }
        let same_order = before.iter().map(|p| &p.id).eq(after.iter().map(|p| &p.id));
        for step in self.past.iter_mut().chain(&mut self.future) {
            let pages = &mut step.pages;
            for page in pages.iter_mut() {
                if let Some((before, after)) = changed.get(&page.id) {
                    carry_items(page, before, after);
                }
            }
            if same_order {
                continue;
            }
            let follows = pages.iter().map(|p| &p.id).eq(before.iter().map(|p| &p.id));
            for (n, new) in &added {
                if pages.iter().any(|p| p.id == new.id) {
                    continue;
                }
                let at = match n.checked_sub(1) {
                    None => 0,
                    Some(i) => pages
                        .iter()
                        .position(|p| p.id == after[i].id)
                        .map_or(pages.len(), |i| i + 1),
                };
                pages.insert(at, Arc::clone(new));
            }
            let stays = |p: &Arc<Page>| positions.contains_key(&p.id) || !old.contains_key(&p.id);
            if pages.iter().any(stays) {
                pages.retain(stays);
            }
            if follows {
                pages.sort_by_key(|p| positions.get(&p.id));
            }
        }
    }
}

fn carry_items(step: &mut Arc<Page>, before: &Page, after: &Page) {
    let step = Arc::make_mut(step);
    if step.template == before.template {
        step.template = after.template;
    }
    if step.pdf == before.pdf {
        step.pdf = after.pdf.clone();
    }
    fn by_id(page: &Page) -> HashMap<Option<String>, &Arc<Item>> {
        page.items
            .iter()
            .map(|i| (i.id().map(String::from), i))
            .collect()
    }
    let (old, mut new) = (by_id(before), by_id(after));
    step.items.retain_mut(|item| {
        let id = item.id().map(String::from);
        match (old.get(&id).copied(), new.remove(&id)) {
            (Some(old), Some(new)) if item == old => *item = Arc::clone(new),
            (Some(_), None) => return false,
            _ => {}
        }
        true
    });
    let added = after.items.iter().filter(|item| {
        let id = item.id().map(String::from);
        new.contains_key(&id) && !old.contains_key(&id)
    });
    step.items.extend(added.map(Arc::clone));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Item, PageTemplate};

    fn page(id: &str, items: &[(&str, &str)]) -> Page {
        let text = |(id, text): &(&str, &str)| -> Arc<Item> {
            let json = serde_json::json!({"kind": "text", "id": id, "text": text, "x": 1, "y": 1});
            Arc::new(serde_json::from_value(json).unwrap())
        };
        let mut page = Page::new(PageTemplate::Ruled);
        page.id = Some(id.into());
        page.items = items.iter().map(text).collect();
        page
    }

    fn texts(pages: &[Arc<PageSnapshot>]) -> Vec<String> {
        let texts = |page: &PageSnapshot| -> String {
            let items = page.items.iter().map(|item| match &**item {
                Item::Text { text, .. } => text.as_str(),
                _ => "?",
            });
            items.collect::<Vec<_>>().join(" ")
        };
        let id = |page: &PageSnapshot| page.id.clone().unwrap();
        let pages = pages.iter().map(|p| format!("{}: {}", id(p), texts(p)));
        pages.collect()
    }

    #[test]
    fn a_remote_edit_reaches_redo_and_keeps_unchanged_pages_shared() {
        let mut history = HistoryStack::new();
        let before = [page("1", &[]), page("2", &[])];
        let shared = Arc::new(before[0].clone());
        let step = HistorySnapshot {
            pages: vec![shared.clone(), Arc::new(before[1].clone())],
        };
        history.push(step.clone());
        let current = history.undo(step).unwrap();
        let after = [before[0].clone(), page("2", &[("a", "remote")])];
        history.carry(&before, &after);
        let redo = history.redo(current).unwrap();
        assert!(Arc::ptr_eq(&shared, &redo.pages[0]));
        assert_eq!(texts(&redo.pages), ["1: ", "2: remote"]);
    }

    #[test]
    fn undo_keeps_what_another_device_did() {
        let mut history = HistoryStack::new();
        let steps = |pages: &[Page]| HistorySnapshot {
            pages: pages.iter().map(|p| Arc::new(p.into())).collect(),
        };
        let mut step = |pages: Vec<Page>| history.push(steps(&pages));
        // Here somebody erased z, wrote b, changed c, and added page 3.
        let first = [("a", "a"), ("c", "c"), ("x", "x"), ("z", "z")];
        step(vec![page("1", &first), page("2", &[("m", "m")])]);
        let now = [("a", "a"), ("b", "b"), ("c", "C"), ("x", "x")];
        let last = vec![page("1", &now), page("2", &[("m", "m")]), page("3", &[])];
        step(last.clone());
        // Another device wrote n and o, changed a and c, erased x, and moved, added and deleted pages.
        let there = [("a", "A"), ("b", "b"), ("c", "Cc"), ("o", "o")];
        let after = [page("4", &[]), page("3", &[("n", "n")]), page("1", &there)];
        history.carry(&last, &after);

        let current = steps(&after);
        let step = history.undo(current).unwrap();
        assert_eq!(texts(&step.pages), texts(&steps(&after).pages));
        let step = history.undo(step).unwrap();
        assert_eq!(texts(&step.pages), ["4: ", "1: A c z o"]);
        assert!(history.can_redo());
    }
}
