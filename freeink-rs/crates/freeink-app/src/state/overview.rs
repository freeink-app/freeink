//! All pages of the open note at once, to open, sort and change them.

use super::{new_id, FreeInkApp};
use freeink_core::Page;
use std::collections::{BTreeSet, HashSet};

#[derive(Default)]
pub struct Overview {
    /// The places of the pages that are chosen. Empty again when the pages change from elsewhere.
    pub chosen: BTreeSet<usize>,
    /// The page that was chosen last, where a row of them begins with Shift.
    pub last: usize,
    /// The page that somebody drags. Those that are chosen come along.
    pub dragged: Option<usize>,
    /// The page that was last brought into view.
    pub seen: Option<usize>,
    /// When a pen was last there. Its drags move pages, those of a finger scroll.
    pub pen_at: Option<f64>,
}

impl FreeInkApp {
    pub fn toggle_overview(&mut self) {
        if self.overview.take().is_some() {
            return self.go_to_page(self.current_page_idx);
        }
        self.commit_text_edit();
        self.selection.clear();
        self.overview = Some(Overview::default());
    }

    pub fn open_from_overview(&mut self, idx: usize) {
        self.overview = None;
        self.go_to_page(idx);
    }

    /// The pages that are chosen, or none without an overview.
    fn pages_chosen(&self) -> BTreeSet<usize> {
        let chosen = self.overview.as_ref().map(|o| o.chosen.clone());
        chosen.unwrap_or_default()
    }

    /// Gives the note these pages, by their places now. One that is there twice is copied the
    /// second time, and `None` is a new page with the paper of the one before it.
    pub(super) fn arrange_pages(&mut self, order: &[Option<usize>]) {
        self.commit_text_edit();
        self.push_history();
        self.selection.clear();
        let old = std::mem::take(&mut self.current_note_mut().pages);
        let mut used = HashSet::new();
        let mut pages: Vec<Page> = Vec::with_capacity(order.len());
        for from in order {
            pages.push(match *from {
                Some(i) if used.insert(i) => old[i].clone(),
                Some(i) => freeink_core::duplicate_page(&old[i], new_id),
                None => {
                    let mut page = pages.last().unwrap_or(&old[0]).another();
                    page.id = Some(new_id());
                    page
                }
            });
        }
        self.current_note_mut().pages = pages;
        // The pictures go along with their pages.
        for views in [&mut self.views, &mut self.thumbs.views] {
            let mut old = std::mem::take(views);
            for (to, from) in order.iter().enumerate() {
                if let Some(view) = from.and_then(|from| old.remove(&from)) {
                    views.insert(to, view);
                }
            }
        }
        let here = self.current_page_idx;
        let place = order.iter().position(|&from| from == Some(here));
        let before = (0..here).filter(|i| used.contains(i)).count();
        self.go_to_page(place.unwrap_or(before.min(order.len() - 1)));
        self.mark_changed();
        let here = self.current_page_idx;
        if let Some(overview) = &mut self.overview {
            overview.chosen.clear();
            overview.seen = Some(here);
        }
    }

    /// Puts pages before the one that is at `to` now, or behind the last one.
    pub fn move_pages(&mut self, pages: &BTreeSet<usize>, to: usize) {
        let count = self.current_note().pages.len();
        let stays = |i: &usize| !pages.contains(i);
        let order: Vec<_> = (0..to)
            .filter(stays)
            .chain(pages.iter().copied())
            .chain((to..count).filter(stays))
            .map(Some)
            .collect();
        if order.iter().copied().eq((0..count).map(Some)) {
            return;
        }
        let chosen = self.pages_chosen();
        self.arrange_pages(&order);
        let is_chosen = |place: &usize| order[*place].is_some_and(|from| chosen.contains(&from));
        if let Some(overview) = &mut self.overview {
            overview.chosen = (0..count).filter(is_chosen).collect();
        }
    }

    pub fn insert_page(&mut self, at: usize) {
        let mut order: Vec<_> = (0..self.current_note().pages.len()).map(Some).collect();
        order.insert(at, None);
        self.arrange_pages(&order);
    }

    pub fn duplicate_chosen(&mut self) {
        let chosen = self.pages_chosen();
        if chosen.is_empty() {
            return;
        }
        let times = |i| 1 + usize::from(chosen.contains(&i));
        let pages = 0..self.current_note().pages.len();
        let order: Vec<_> = pages
            .flat_map(|i| std::iter::repeat_n(Some(i), times(i)))
            .collect();
        self.arrange_pages(&order);
    }

    /// A note keeps at least one page.
    pub fn can_delete_chosen(&self) -> bool {
        let count = self.pages_chosen().len();
        (1..self.current_note().pages.len()).contains(&count)
    }

    pub fn delete_chosen(&mut self) {
        if !self.can_delete_chosen() {
            return;
        }
        let chosen = self.pages_chosen();
        let pages = 0..self.current_note().pages.len();
        let order: Vec<_> = pages.filter(|i| !chosen.contains(i)).map(Some).collect();
        self.arrange_pages(&order);
    }

    /// The keys that work on pages here. The tools have nothing to draw on.
    pub fn overview_keys(&mut self, i: &egui::InputState) {
        use egui::Key;
        let count = self.current_note().pages.len();
        let is_word = self.word.is_some();
        let Some(overview) = &mut self.overview else {
            return;
        };
        if i.key_pressed(Key::Escape) && !overview.chosen.is_empty() {
            overview.chosen.clear();
        } else if i.key_pressed(Key::Escape) || i.key_pressed(Key::G) {
            self.toggle_overview();
        } else if is_word {
            // Word makes the pages.
        } else if i.modifiers.command && i.key_pressed(Key::A) {
            overview.chosen = (0..count).collect();
        } else if i.modifiers.command && i.key_pressed(Key::D) {
            self.duplicate_chosen();
        } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
            self.delete_chosen();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::app;
    use freeink_core::{Note, PageTemplate, LANDSCAPE_H, PAGE_H};

    #[test]
    fn pages_are_moved_copied_added_and_deleted_in_one_step_each() {
        let mut app = app();
        app.add_note(Note::new(new_id(), "pages", PageTemplate::Ruled, 1));
        (0..4).for_each(|_| app.add_page());
        let ids = |app: &FreeInkApp| -> Vec<String> {
            let pages = app.current_note().pages.iter();
            pages.map(|p| p.id.clone().unwrap()).collect()
        };
        let old = ids(&app);
        let pick = |order: &[usize]| order.iter().map(|&i| old[i].clone()).collect::<Vec<_>>();
        app.go_to_page(3);
        app.toggle_overview();
        let choose = |app: &mut FreeInkApp, pages: &[usize]| {
            app.overview.as_mut().unwrap().chosen = pages.iter().copied().collect();
        };
        choose(&mut app, &[1, 3]);
        let chosen = app.pages_chosen();
        app.move_pages(&chosen, 0);
        assert_eq!(ids(&app), pick(&[1, 3, 0, 2, 4]));
        assert_eq!(app.pages_chosen(), BTreeSet::from([0, 1]), "still chosen");
        assert_eq!(app.current_page_idx, 1, "the page somebody was on");
        app.move_pages(&BTreeSet::from([0]), 5);
        assert_eq!(ids(&app), pick(&[3, 0, 2, 4, 1]));
        app.save_pending();
        app.move_pages(&BTreeSet::from([2]), 3);
        assert!(app.unsaved.is_empty(), "it was let go where it had been");
        app.undo();
        app.undo();
        assert_eq!(ids(&app), old);
        assert!(app.pages_chosen().is_empty());

        choose(&mut app, &[0, 4]);
        app.set_paper(&[0, 4], Some(PageTemplate::Dots), None);
        app.duplicate_chosen();
        let now = ids(&app);
        assert_eq!((now.len(), &now[0], &now[5]), (7, &old[0], &old[4]));
        assert_eq!(app.current_note().pages[6].template, PageTemplate::Dots);
        assert_eq!(now.iter().collect::<HashSet<_>>().len(), 7);
        app.insert_page(1);
        assert_eq!(app.current_note().pages[1].template, PageTemplate::Dots);
        choose(&mut app, &(0..8).collect::<Vec<_>>());
        app.delete_chosen();
        assert_eq!(app.current_note().pages.len(), 8, "one has to stay");
        choose(&mut app, &(1..8).collect::<Vec<_>>());
        app.delete_chosen();
        assert_eq!((ids(&app), app.current_page_idx), (pick(&[0]), 0));

        // Landscape paper: the next page has it, too, and one with ink further down does not get it.
        let line = |y| {
            let line = [(100., y), (300., y)];
            freeink_core::line_ink(Some(new_id()), &line, "#000000", 3.)
        };
        for y in [300., 900.] {
            app.append_page();
            app.current_page_mut().items = vec![line(y).into()];
        }
        app.set_paper(&[0, 1, 2], None, Some(true));
        app.append_page();
        let heights: Vec<_> = (0..4).map(|i| app.page_size(i).1).collect();
        assert_eq!(heights, [LANDSCAPE_H, LANDSCAPE_H, PAGE_H, PAGE_H]);
        app.current_note_mut().pages.pop();
        app.select_page(1);
        app.append_page();
        assert!(app.current_page().landscape);
        let file = serde_json::to_string(app.current_page()).unwrap();
        assert!(freeink_core::validate_page(&file).unwrap().landscape);

        // It is saved like that.
        app.save_pending();
        let note = app.current_note().clone();
        let mut read = note.clone();
        read.pages.clear();
        let read = app.store.as_ref().unwrap().read_copy(&read).unwrap();
        assert_eq!(read.pages, note.pages);
    }
}
