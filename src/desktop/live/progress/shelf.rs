//! Keep only short summaries while browsing. Selecting a row reviews the
//! current file again under its own lock before any destructive action.
use super::*;
use chop_solver::cards::card_name;

const COUNT: usize = 8;

#[derive(Default, Clone, Copy)]
pub(super) struct Slot(usize);

impl Slot {
    pub fn directory(self) -> Result<PathBuf, String> {
        Ok(store::directory()?
            .join("Live Studies")
            .join((self.0 + 1).to_string()))
    }

    fn review(self) -> Result<Page, String> {
        let review = local::preview_study(&self.directory()?)?.map(|entry| {
            Box::new(Review {
                original: original(&entry),
                entry,
            })
        });
        Ok(Page::Study(self, review))
    }

    fn summary(self) -> Result<Option<(String, String)>, String> {
        let Some(entry) = local::preview_study(&self.directory()?)? else {
            return Ok(None);
        };
        let info = entry.info()?;
        let (name, recipe) = record::decode(&info.recipe)?;
        let setup: Setup = serde_json::from_slice(recipe).map_err(|e| e.to_string())?;
        let board = setup
            .cards()?
            .into_iter()
            .map(card_name)
            .collect::<Vec<_>>()
            .join(" ");
        let detail = if name == board {
            format!(
                "Round {}   ·   Gap {}",
                info.round,
                view::percent(info.gap_pct)
            )
        } else {
            format!("{board}   ·   Round {}", info.round)
        };
        Ok(Some((name, detail)))
    }
}

pub(super) enum Page {
    Study(Slot, Option<Box<Review>>),
    List(Box<Shelf>),
}

pub(super) enum Request {
    Open,
    All,
    Select(Slot),
}

pub(super) fn check(request: Request, saving: bool) -> StateOfFile {
    let read = move || {
        if let Request::Select(slot) = request {
            return slot.review();
        }
        let rows = std::array::from_fn(|i| Slot(i).summary());
        let shelf = Shelf(rows);
        if matches!(request, Request::Open) {
            let mut occupied = shelf.occupied();
            match (occupied.next(), occupied.next()) {
                (None, _) => return Ok(Page::Study(Slot::default(), None)),
                (Some(slot), None) if !saving => return slot.review(),
                _ => {}
            }
        }
        Ok(Page::List(Box::new(shelf)))
    };
    match thread::Builder::new().spawn(read) {
        Ok(job) => Checking(job),
        Err(e) => Notice(Err(format!("Could not check saved studies. {e}"))),
    }
}

type Summary = Result<Option<(String, String)>, String>;
pub(super) struct Shelf([Summary; COUNT]);

impl Shelf {
    fn occupied(&self) -> impl Iterator<Item = Slot> {
        (0..COUNT)
            .filter(|&i| !matches!(self.0[i], Ok(None)))
            .map(Slot)
    }

    pub fn subtitle(&self, saving: bool) -> String {
        let used = self.occupied().count();
        let hint = if !saving {
            "Choose a study to review it before reopening."
        } else if used == COUNT {
            "All spaces are taken. Review a study before replacing it."
        } else {
            "Choose an empty space or review a saved study to replace it."
        };
        format!("{used} of {COUNT} used   ·   {hint}")
    }

    pub fn draw(&self, ui: &Ui, r: Rect, saving: bool) -> Option<Choice> {
        let w = (r.width() - 12.) / 2.;
        let mut next = 0;
        for (i, row) in self.0.iter().enumerate() {
            let n = i + 1;
            let (title, detail, tint) = match row {
                Ok(Some((name, detail))) => (name.clone(), detail.clone(), TEXT),
                Ok(None) if !saving => continue,
                Ok(None) => (format!("New study {n}"), "Save here".into(), MINT),
                Err(_) => (
                    format!("Check study {n}"),
                    "Unavailable   ·   See details".into(),
                    GOLD,
                ),
            };
            let tile = rect(
                r.left() + (next % 2) as f32 * (w + 12.),
                r.top() + (next / 2) as f32 * 74.,
                w,
                64.,
            );
            next += 1;
            let b = hit(ui, tile, ("Live study", n));
            b.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Study {n}. {title}. {detail}"))
            });
            let hot = b.has_focus() || b.hovered();
            ui.painter()
                .rect_filled(tile, 9, if hot { rgb(34, 51, 67) } else { WELL });
            outline(ui, tile, 9, if hot { MINT } else { LINE });
            let left = tile.left() + 15.;
            let mut job = text::LayoutJob::simple_singleline(title.clone(), bold(15.), tint);
            job.wrap = epaint::text::TextWrapping::truncate_at_width(w - 32.);
            let galley = ui.painter().layout_job(job);
            ui.painter()
                .galley(pos2(left, tile.top() + 11.), galley, tint);
            label(ui, pos2(left, tile.top() + 44.), detail, 13., MUTED);
            let choose = b.clicked();
            b.on_hover_text(title);
            if choose {
                return Some(Choice::Pick(Slot(i)));
            }
        }
        None
    }
}
