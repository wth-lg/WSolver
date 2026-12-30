//! Keep only short summaries while browsing. Selecting a row reviews the
//! current file again under its own lock before any destructive action.
use super::*;
use chop_solver::cards::Card;

const COUNT: usize = 8;

#[derive(Default, Clone, Copy)]
pub(super) struct Slot(usize);

impl Slot {
    pub fn directory(self) -> Result<PathBuf, String> {
        Ok(store::directory()?
            .join("Live Studies")
            .join((self.0 + 1).to_string()))
    }

    pub fn number(self) -> usize {
        self.0 + 1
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

    fn summary(self) -> Result<Option<Summary>, String> {
        let Some(entry) = local::preview_study(&self.directory()?)? else {
            return Ok(None);
        };
        let info = entry.info()?;
        let (name, recipe) = record::decode(&info.recipe)?;
        let setup: Setup = serde_json::from_slice(recipe).map_err(|e| e.to_string())?;
        let remaining = f64::from(setup.limits.max_seconds) - info.active_seconds;
        let time = if remaining < 0.1 {
            "Under 0.1 s left".into()
        } else {
            format!("{remaining:.1} s left")
        };
        Ok(Some(Summary {
            name,
            cards: setup.cards()?,
            method: saved_method(&setup, info)?,
            round: info.round,
            time,
        }))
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

pub(super) struct Shelf([Result<Option<Summary>, String>; COUNT]);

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
            "Save a separate study or review one below before replacing it."
        };
        format!("{used} of {COUNT} used   ·   {hint}")
    }

    pub fn size(&self) -> Vec2 {
        let rows = self.occupied().count().max(1).div_ceil(2);
        vec2(
            if self.occupied().count() == 1 {
                608.
            } else {
                750.
            },
            194. + 101. * rows as f32,
        )
    }

    pub fn draw(&self, ui: &Ui, r: Rect, saving: bool) -> Option<Choice> {
        let free = self.0.iter().position(|row| matches!(row, Ok(None)));
        if saving && let Some(i) = free {
            let action = rect(r.right() - 176., r.bottom() - 40., 176., 40.);
            if button(ui, action, "Save as new", Some(MINT)) {
                return Some(Choice::Pick(Slot(i)));
            }
        }
        let w = if self.occupied().count() == 1 {
            r.width()
        } else {
            (r.width() - 12.) / 2.
        };
        for (next, Slot(i)) in self.occupied().enumerate() {
            let tile = rect(
                r.left() + (next % 2) as f32 * (w + 12.),
                r.top() + 76. + (next / 2) as f32 * 101.,
                w,
                89.,
            );
            let saved = self.0[i].as_ref().ok().and_then(Option::as_ref);
            if tile_button(ui, tile, i + 1, saved) {
                return Some(Choice::Pick(Slot(i)));
            }
        }
        if self.occupied().next().is_none() {
            label(
                ui,
                r.center_top() + vec2(-120., 116.),
                "No live studies on this Mac yet.",
                15.,
                MUTED,
            );
        }
        None
    }
}

struct Summary {
    name: String,
    cards: Vec<Card>,
    method: &'static str,
    round: u32,
    time: String,
}

fn tile_button(ui: &Ui, tile: Rect, n: usize, saved: Option<&Summary>) -> bool {
    let b = hit(ui, tile, ("Live study", n));
    let warning = format!("Check study {n}");
    let title = saved.map_or(warning.as_str(), |s| s.name.as_str());
    b.widget_info(|| {
        let caption = match saved {
            Some(s) => format!(
                "Study {n}. {title}. {}. {}. Round {}. {}",
                s.method,
                card_names(&s.cards),
                s.round,
                s.time
            ),
            None => format!("{title}. Unavailable. See details."),
        };
        WidgetInfo::labeled(Role::Button, true, caption)
    });
    let hot = b.has_focus() || b.hovered();
    ui.painter()
        .rect_filled(tile, 10, if hot { rgb(34, 51, 67) } else { WELL });
    outline(ui, tile, 10, if hot { MINT } else { LINE });
    let left = tile.left() + 16.;
    let top = tile.top();
    let end = tile.right() - 16.;
    let tint = if saved.is_some() { TEXT } else { GOLD };
    let mut job = text::LayoutJob::simple_singleline(title.into(), bold(16.), tint);
    job.wrap = epaint::text::TextWrapping::truncate_at_width(tile.width() - 136.);
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(pos2(left, top + 11.), galley, tint);
    let badge = match saved {
        Some(s) => format!("{}  ·  #{n}", s.method),
        None => format!("#{n}"),
    };
    right(ui, pos2(end, top + 21.), badge, 13., MUTED);
    if let Some(s) = saved {
        for (i, &card_id) in s.cards.iter().enumerate() {
            card(
                ui,
                rect(left + 32. * i as f32, top + 38., 27., 36.),
                card_id,
            );
        }
        right(
            ui,
            pos2(end, top + 45.),
            format!("Round {}", s.round),
            15.,
            MINT,
        );
        right(ui, pos2(end, top + 68.), &s.time, 13., MUTED);
    } else {
        label(
            ui,
            pos2(left, top + 58.),
            "Unavailable   ·   See details",
            14.,
            MUTED,
        );
    }
    b.on_hover_text(title).clicked()
}
