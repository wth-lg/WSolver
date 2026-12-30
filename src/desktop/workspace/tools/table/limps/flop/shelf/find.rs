use super::{super::SHORT, Book, Entry, FULL, name};
use crate::desktop::paint::*;
use chop_solver::cards::card_name;
use eframe::egui::*;
use wsolver::table::sampled::six::flop::{DrillSpot, Exercise};

pub(super) struct Collection {
    pub book: Book,
    pub rows: Vec<Row>,
}

impl Collection {
    pub fn load() -> Result<Self, String> {
        let book = Book::load()?;
        let rows = book
            .entries()
            .iter()
            .map(Row::new)
            .collect::<Result<_, _>>()?;
        Ok(Self { book, rows })
    }
}

#[derive(Clone)]
pub(super) struct Row {
    pub spot: DrillSpot,
    pub answered: usize,
    pub street: &'static str,
    words: String,
}

impl Row {
    fn new(e: &Entry) -> Result<Self, String> {
        let spot = e.exercise.preview()?;
        let board = e.exercise.bookmark.board();
        let street = match board.len() {
            3 => "Flop",
            4 => "Turn",
            _ => "River",
        };
        let answered = e
            .exercise
            .questions
            .iter()
            .filter(|q| q.choice.is_some())
            .count();
        let cards = board.iter().copied().map(card_name).collect::<Vec<_>>();
        let words = format!(
            "{} {street} {} {} {} {} {} {}",
            e.name,
            FULL[spot.actor],
            SHORT[spot.actor],
            name(spot.rule),
            cards.join(" "),
            cards.concat(),
            card_names(board)
        )
        .to_lowercase();
        Ok(Self {
            spot,
            answered,
            street,
            words,
        })
    }
    pub fn matches(&self, query: &str, filter: Filter) -> bool {
        let pass = match filter {
            Filter::All => true,
            Filter::Incomplete => self.answered < Exercise::SIZE,
            Filter::Done => self.answered == Exercise::SIZE,
            Filter::Check => self.spot.cost == 0,
            Filter::Facing => self.spot.cost > 0,
        };
        pass && query
            .split_whitespace()
            .all(|token| self.words.contains(token))
    }
}

#[derive(Copy, Clone, Default, PartialEq, Eq)]
pub(super) enum Filter {
    #[default]
    All,
    Incomplete,
    Done,
    Check,
    Facing,
}

impl Filter {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let old = *self;
        let mut x = r.left();
        let scale = (r.width() - 24.) / 400.;
        for (mode, label, w) in [
            (Self::All, "All", 48.),
            (Self::Incomplete, "To finish", 87.),
            (Self::Done, "Done", 64.),
            (Self::Check, "Can check", 100.),
            (Self::Facing, "Facing bet", 101.),
        ] {
            let area = rect(x, r.top(), w * scale, r.height());
            let selected = mode == *self;
            let b = button_response(ui, area, label, selected.then_some(MINT));
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), selected, label));
            if b.clicked() {
                *self = mode;
            }
            x += area.width() + 6.;
        }
        old != *self
    }
}
