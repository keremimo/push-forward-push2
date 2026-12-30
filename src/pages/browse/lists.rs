//! The folders of Live's browser beside each other: each list is what is in the picked line of the one before. Knows no
//! Live: it says what to ask for, and gets the answers.

use crate::model::{Folder, Line};
use std::collections::BTreeMap;
use std::time::Duration;

/// Live tells so many lines at once.
pub const PAGE: usize = 100;
/// So near to the end of a part, the next one is asked for.
const AHEAD: usize = 25;
/// Only a line that the hand stays on is opened.
const REST: Duration = Duration::from_millis(150);

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    /// Which list.
    pub column: usize,
    /// None: the roots.
    pub item: Option<u64>,
    pub page: usize,
}

#[derive(Default)]
pub struct List {
    item: Option<u64>,
    /// Live still knows the numbers in here. Else all is shown as before, until it was asked again.
    fresh: bool,
    pub name: String,
    pub total: usize,
    pages: BTreeMap<usize, Vec<Line>>,
    pub picked: usize,
}

impl List {
    /// None: there is none, or Live did not tell it yet.
    pub fn line(&self, n: usize) -> Option<&Line> {
        self.pages.get(&(n / PAGE))?.get(n % PAGE)
    }

    /// Live said that it is empty.
    pub fn empty(&self) -> bool {
        self.fresh && self.total == 0
    }

    fn missing(&self, ahead: bool) -> Option<usize> {
        let (page, at) = (self.picked / PAGE, self.picked % PAGE);
        let is_missing = |p: &usize| p * PAGE < self.total && !self.pages.contains_key(p);
        let next = (ahead && at + AHEAD >= PAGE).then_some(page + 1);
        let before = page.checked_sub(1).filter(|_| ahead && at < AHEAD);
        [Some(page), next, before].into_iter().flatten().find(is_missing)
    }

    /// All in it is new. The picked line is found by its name.
    fn renew(&mut self, page: usize, f: Folder) -> bool {
        let old = self.line(self.picked).map(|l| l.name.clone());
        self.pages = BTreeMap::from([(page, f.lines)]);
        (self.total, self.fresh) = (f.total, true);
        self.picked = self.picked.min(f.total.saturating_sub(1));
        let Some(old) = old else {
            return true;
        };
        let here = self.line(self.picked).is_some_and(|l| l.name == old);
        let other = self.pages[&page].iter().position(|l| l.name == old);
        if let (false, Some(n)) = (here, other) {
            self.picked = page * PAGE + n;
        }
        here || other.is_some()
    }
}

/// There is always one, the roots.
pub struct Lists {
    all: Vec<List>,
    /// The hand is on this one.
    at: usize,
    /// When it picked another line last.
    moved: Duration,
}

impl Lists {
    pub fn new() -> Self {
        Self { all: vec![List { name: "BROWSE".into(), ..List::default() }], at: 0, moved: Duration::ZERO }
    }

    pub fn all(&self) -> &[List] {
        &self.all
    }

    pub fn at(&self) -> usize {
        self.at
    }

    pub fn list(&self) -> &List {
        &self.all[self.at]
    }

    /// The picked one.
    pub fn line(&self) -> Option<&Line> {
        self.list().line(self.list().picked)
    }

    /// Its number counts.
    pub fn fresh(&self) -> bool {
        self.all[..=self.at].iter().all(|l| l.fresh)
    }

    /// The names from the first list down to this one, without the line in it.
    pub fn path(&self, column: usize) -> Vec<&str> {
        self.all[1..=column].iter().map(|l| l.name.as_str()).collect()
    }

    /// Which root this list is in, as [`Line::key`]. The first list: none.
    pub fn root(&self, column: usize) -> &str {
        let roots = &self.all[0];
        roots.line(roots.picked).filter(|_| column > 0).map_or("", |l| &l.key)
    }

    /// Goes through a list. True: another line is picked now.
    pub fn go(&mut self, column: usize, by: isize, now: Duration) -> bool {
        let Some(l) = self.all.get_mut(column) else {
            return false;
        };
        let to = l.picked.saturating_add_signed(by).min(l.total.saturating_sub(1));
        let (line, list) = (to != l.picked, column != self.at);
        l.picked = to;
        self.at = column;
        if line {
            self.all.truncate(column + 1);
        }
        if line || list {
            self.moved = now;
        }
        line || list
    }

    pub fn can_enter(&self) -> bool {
        self.line().is_some_and(|l| l.folder)
    }

    /// Makes the list of the picked line.
    pub fn unfold(&mut self) {
        let new = self.line().filter(|l| l.folder && self.all.len() == self.at + 1);
        if let Some(l) = new {
            let new = List { item: Some(l.item), name: l.name.clone(), ..List::default() };
            self.all.push(new);
        }
    }

    /// Live knows none of our numbers any more.
    pub fn forget(&mut self) {
        self.all.iter_mut().for_each(|l| l.fresh = false);
    }

    /// What to ask now. `open`: no answer yet for these lists.
    pub fn questions(&mut self, open: &[usize], now: Duration) -> Vec<Question> {
        if now >= self.moved + REST && self.fresh() {
            self.unfold();
        }
        let mut ask = vec![];
        for (column, l) in self.all.iter().enumerate() {
            let page = if l.fresh { l.missing(column == self.at) } else { Some(l.picked / PAGE) };
            ask.extend(page.map(|page| Question { column, item: l.item, page }));
            if !l.fresh {
                break; // those after it get their numbers from this one
            }
        }
        ask.retain(|q| !open.contains(&q.column));
        ask
    }

    fn asked(&mut self, q: &Question) -> Option<&mut List> {
        self.all.get_mut(q.column).filter(|l| l.item == q.item)
    }

    /// The answer. One that is not for a list that is there now: nothing. False: the picked line is not there any more.
    pub fn answer(&mut self, q: &Question, f: Folder) -> bool {
        let Some(l) = self.asked(q) else {
            return true;
        };
        if l.fresh {
            l.total = f.total;
            l.pages.insert(q.page, f.lines);
            l.picked = l.picked.min(f.total.saturating_sub(1));
            return true;
        }
        let same = l.renew(q.page, f);
        let item = l.line(l.picked).map(|l| l.item);
        if !same {
            self.all.truncate(q.column + 1);
            self.at = self.at.min(q.column);
        } else if let Some(next) = self.all.get_mut(q.column + 1) {
            (next.item, next.fresh) = (item, false);
        }
        same
    }

    /// Live cannot open it: as if it was empty.
    pub fn refused(&mut self, q: &Question) {
        if let Some(l) = self.asked(q) {
            *l = List { item: l.item, fresh: true, name: std::mem::take(&mut l.name), ..List::default() };
            self.all.truncate(q.column + 1);
            self.at = self.at.min(q.column);
        }
    }
}
