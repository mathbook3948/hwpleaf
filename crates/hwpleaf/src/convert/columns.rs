use crate::source::LineStart;

pub(super) struct Columns {
    count: u32,
    current: u32,
}

impl Default for Columns {
    fn default() -> Self {
        Self {
            count: 1,
            current: 1,
        }
    }
}

impl Columns {
    pub(super) fn area(&mut self, count: u32) {
        self.count = count.max(1);
        self.current = 1;
    }

    pub(super) fn single(&self) -> bool {
        self.count == 1
    }

    pub(super) fn page(&mut self) {
        self.current = 1;
    }

    pub(super) fn starts_page(&mut self, start: LineStart) -> bool {
        let page = match start {
            LineStart::Page => true,
            LineStart::Column => false,
            LineStart::Higher => self.current >= self.count,
        };
        if page {
            self.current = 1;
        } else {
            self.current = self.current.saturating_add(1);
        }
        page
    }
}
