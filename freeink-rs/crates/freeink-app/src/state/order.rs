//! The order in which the start page and the sidebar show the notes.

use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

use super::{now_ms, FreeInkApp};
use freeink_core::Note;

/// Where the library remembers when each note was opened here. Other computers do not hear of it.
const META: &str = "opened";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Order {
    /// The notes stay where somebody dragged them.
    Own,
    Modified,
    Opened,
    Created,
    Name,
    Pages,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sorting {
    pub by: Order,
    /// The other way round than what somebody expects first: A before Z, but new before old.
    pub reversed: bool,
}

impl Sorting {
    pub const fn by(by: Order) -> Self {
        let reversed = false;
        Self { by, reversed }
    }
}

/// How the start page shows the notes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub sorting: Sorting,
    pub is_list: bool,
    /// From 0, for the most notes at once, to `Home::LARGEST`.
    pub size: usize,
}

impl Home {
    pub const LARGEST: usize = 3;
}

impl Default for Home {
    fn default() -> Self {
        Self {
            sorting: Sorting::by(Order::Modified),
            is_list: false,
            size: 1,
        }
    }
}

/// Lower case and without Vietnamese accents, which few people type in a search.
pub fn plain(text: &str) -> String {
    let without_accent = |c| match c {
        'à'..='å' | 'ă' | 'ạ'..='ặ' => Some('a'),
        'è'..='ë' | 'ẹ'..='ệ' => Some('e'),
        'ì'..='ï' | 'ĩ' | 'ỉ'..='ị' => Some('i'),
        'ò'..='ö' | 'ơ' | 'ọ'..='ợ' => Some('o'),
        'ù'..='ü' | 'ũ' | 'ư' | 'ụ'..='ự' => Some('u'),
        'ý' | 'ỳ'..='ỹ' => Some('y'),
        'đ' => Some('d'),
        // Accents that are letters of their own, as in file names from a Mac.
        '\u{300}'..='\u{36f}' => None,
        c => Some(c),
    };
    text.to_lowercase()
        .chars()
        .filter_map(without_accent)
        .collect()
}

/// Names in their order as text. A number counts as a whole, so 2 comes before 10.
pub fn name_key(name: &str) -> (String, String) {
    let plain = plain(name.trim());
    let mut key = String::with_capacity(plain.len() + 8);
    let mut rest = plain.as_str();
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        key.push_str(&rest[..start]);
        let number = &rest[start..];
        let end = number.find(|c: char| !c.is_ascii_digit());
        let (number, after) = number.split_at(end.unwrap_or(number.len()));
        let digits = number.trim_start_matches('0');
        key.push_str(&format!("{:03}{digits}", digits.len()));
        rest = after;
    }
    key.push_str(rest);
    // The accents decide between names that are the same without them.
    (key, name.to_lowercase())
}

impl FreeInkApp {
    /// The places in `notes`, in this order. Notes that are equal in it go by their names.
    pub fn sorted(&self, sorting: Sorting) -> Vec<usize> {
        let mut all: Vec<_> = (0..self.notes.len()).collect();
        let pinned = |idx: &usize| self.is_pinned(&self.notes[*idx]);
        if sorting.by == Order::Own {
            all.sort_by_key(|idx| !pinned(idx));
            return all;
        }
        let key = |idx: &usize| {
            let note = &self.notes[*idx];
            let first = match sorting.by {
                Order::Own | Order::Name => 0,
                Order::Modified => note.modified,
                Order::Created => note.created,
                Order::Opened => self.opened_at(note.id.as_ref()),
                Order::Pages => note.summary().0 as i64,
            };
            (Reverse(first), name_key(&note.title))
        };
        all.sort_by_cached_key(key);
        if sorting.reversed {
            all.reverse();
        }
        all.sort_by_key(|idx| !pinned(idx));
        all
    }

    pub fn is_pinned(&self, note: &Note) -> bool {
        note.id.as_ref().is_some_and(|id| self.pinned.contains(id))
    }

    /// Notes that are pinned come first, above the folders.
    pub fn pin_notes(&mut self, notes: &[String], pin: bool) {
        for id in notes {
            match pin {
                true => self.pinned.insert(id.clone()),
                false => self.pinned.remove(id),
            };
        }
        self.marked.clear();
    }

    /// When a note was last opened on this computer, or 0.
    pub fn opened_at(&self, note: Option<&String>) -> i64 {
        note.and_then(|id| self.opened.get(id))
            .copied()
            .unwrap_or(0)
    }

    pub(super) fn load_opened(&mut self) {
        let saved = self.store.as_ref().ok();
        let saved = saved.and_then(|st| st.get_meta(META).ok()?);
        self.opened = saved
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        let notes: std::collections::HashSet<_> =
            self.notes.iter().filter_map(|n| n.id.as_ref()).collect();
        self.opened.retain(|id, _| notes.contains(id));
    }

    pub(super) fn note_opened(&mut self, id: String) {
        self.opened.insert(id, now_ms());
        if let (Ok(st), Ok(json)) = (&self.store, serde_json::to_string(&self.opened)) {
            let _ = st.remember(META, &json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freeink_core::{Note, Page, PageTemplate};

    #[test]
    fn notes_are_sorted_by_name_time_and_size_and_the_own_order_stays() {
        let mut app = crate::state::tests::app();
        app.notes.clear();
        // Title, created, modified and pages.
        let notes = [
            ("Bài 10", 1, 30, 1),
            ("bài 2", 2, 10, 3),
            ("Ánh sáng", 3, 20, 1),
            ("Zoo", 4, 20, 2),
        ];
        for (title, created, modified, pages) in notes {
            let mut note = Note::new(title.into(), title, PageTemplate::Blank, created);
            note.modified = modified;
            note.pages = vec![Page::new(PageTemplate::Blank); pages];
            app.notes.push(note);
        }
        app.opened = [("Zoo".into(), 9), ("Bài 10".into(), 8)].into();
        let sorted = |app: &FreeInkApp, by| app.sorted(Sorting::by(by));
        assert_eq!(sorted(&app, Order::Own), [0, 1, 2, 3]);
        assert_eq!(sorted(&app, Order::Name), [2, 1, 0, 3]);
        assert_eq!(sorted(&app, Order::Modified), [0, 2, 3, 1]);
        assert_eq!(sorted(&app, Order::Created), [3, 2, 1, 0]);
        assert_eq!(sorted(&app, Order::Opened), [3, 0, 2, 1]);
        assert_eq!(sorted(&app, Order::Pages), [1, 3, 2, 0]);
        let reversed = Sorting {
            by: Order::Name,
            reversed: true,
        };
        assert_eq!(app.sorted(reversed), [3, 0, 1, 2]);
        // One that is pinned comes first in every order.
        let pinned = app.notes[1].id.clone().unwrap();
        app.pin_notes(std::slice::from_ref(&pinned), true);
        assert_eq!(app.sorted(reversed), [1, 3, 0, 2]);
        assert_eq!(app.sorted(Sorting::by(Order::Own)), [1, 0, 2, 3]);
        app.pin_notes(&[pinned], false);
        assert_eq!(app.sorted(reversed), [3, 0, 1, 2]);

        // It is known when a note was opened after the next start, but not of deleted ones.
        app.note_opened("Ánh sáng".into());
        app.notes.remove(0);
        app.load_opened();
        assert_eq!(sorted(&app, Order::Opened), [1, 2, 0]);
        assert_eq!(app.opened.len(), 2);
    }

    #[test]
    fn a_search_needs_no_accents() {
        let vowels = [
            ("a", "áàảãạăắằẳẵặâấầẩẫậ"),
            ("e", "éèẻẽẹêếềểễệ"),
            ("i", "íìỉĩị"),
            ("o", "óòỏõọôốồổỗộơớờởỡợ"),
            ("u", "úùủũụưứừửữự"),
            ("y", "ýỳỷỹỵ"),
            ("d", "đ"),
        ];
        for (letter, accented) in vowels {
            let expected = letter.repeat(accented.chars().count());
            assert_eq!(plain(accented), expected);
            assert_eq!(plain(&accented.to_uppercase()), expected);
        }
        assert_eq!(plain("Ba\u{300}i gia\u{309}ng 1"), "bai giang 1");
        assert_eq!(plain("Größe 数学 ×÷"), "große 数学 ×÷");
    }
}
