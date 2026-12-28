//! Validate the old view in isolation. Only strict records can enter the open list.
use super::{data::INVALID, *};

enum View {
    Saved,
    BookmarkRejected,
    FilterChanged,
}

pub(super) struct Recovery {
    records: Vec<Record>,
    filter: filter::Filter,
    selected: Option<filter::Hit>,
    view: View,
    rejected: Vec<(usize, Option<annotations::Mark>)>,
    page: usize,
}

impl Recovery {
    pub fn prepare(copy: &Snapshot, records: Vec<Record>) -> Result<Box<Self>, &'static str> {
        if records.iter().all(|r| r.review.is_some()) {
            return Err(INVALID);
        }
        let (mut filter, selected, changed) = history::validate_saved_view(&copy.source, |old| {
            let (filter, selected) = copy.validate(old)?;
            let changed = old
                .iter()
                .zip(&records)
                .enumerate()
                .filter_map(|(i, (then, now))| {
                    (then.review.is_some() && now.review.is_none()).then_some(i)
                })
                .collect::<Vec<_>>();
            Ok::<_, &'static str>((filter, selected, changed))
        })?;
        if changed.is_empty() {
            return Err(INVALID);
        }

        // Keep stranded marks readable here. A new copy includes only usable annotations.
        let book = &mut filter.marks;
        let rejected = changed
            .into_iter()
            .map(|i| (i, book.rows.remove(&i)))
            .collect();
        book.tags
            .retain(|tag| book.rows.values().any(|mark| mark.tags.contains(tag)));
        let hits = std::mem::take(&mut filter.hits);
        filter.reindex(&records);
        let lost_step = selected.is_some_and(|hit| {
            records[hit.index].review.is_none() && hit.cursor != Cursor::default()
        });
        let view = if lost_step {
            View::BookmarkRejected
        } else if filter
            .hits
            .iter()
            .map(|h| h.index)
            .eq(hits.iter().map(|h| h.index))
        {
            View::Saved
        } else {
            View::FilterChanged
        };
        if !matches!(view, View::Saved) {
            filter.clear(&records);
        }
        Ok(Box::new(Self {
            records,
            filter,
            selected: selected.filter(|_| !lost_step),
            view,
            rejected,
            page: 0,
        }))
    }

    pub fn install(self, table: &mut Table, copy: Snapshot) {
        table.install(Source::Imported, copy.source, self.records, self.filter);
        if let Some(hit) = self.selected {
            table.select(hit);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) -> bool {
        ui.set_width(540.);
        ui.style_mut()
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        ui.heading("Recover this saved copy?");
        ui.add_space(6.);
        ui.label("A payout conflicts with the cards shown. Rejected hands stay out of results and grades.");
        let action = match self.view {
            View::Saved => "Open saved view",
            View::BookmarkRejected => {
                ui.label(
                    "Your replay step is in a rejected hand. Open the full list from the start.",
                );
                "Open all hands"
            }
            View::FilterChanged => {
                ui.label("The filter now matches different hands. Open the full list without it.");
                "Open all hands"
            }
        };
        ui.add_space(12.);
        let (index, mark) = &self.rejected[self.page];
        let record = &self.records[*index];
        ui.horizontal(|ui| {
            ui.strong(format!(
                "{}   ·   Starts at line {}",
                hand_id(record),
                record.line
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(format!(
                    "Rejected {} of {}",
                    self.page + 1,
                    self.rejected.len()
                ));
            });
        });
        let Outcome::Error { message, .. } = record.outcome else {
            unreachable!()
        };
        ui.colored_label(GOLD, format!("Rejected because {message}."));
        Frame::new()
            .fill(WELL)
            .inner_margin(12)
            .corner_radius(8)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt(("rejected note", *index))
                    .max_height(118.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(mark) = mark {
                            ui.horizontal_wrapped(|ui| {
                                for tag in &mark.tags {
                                    ui.colored_label(tag.color, &tag.name);
                                }
                            });
                            ui.add(Label::new(&mark.note).wrap().selectable(true));
                        } else {
                            ui.weak("No notes or tags on this hand.");
                        }
                    });
            });
        if self.rejected.len() > 1 {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.page > 0, Button::new("Previous"))
                    .clicked()
                {
                    self.page -= 1;
                }
                if ui
                    .add_enabled(self.page + 1 < self.rejected.len(), Button::new("Next"))
                    .clicked()
                {
                    self.page += 1;
                }
            });
        }
        ui.add_space(8.);
        ui.label("Opening replaces your list. Notes and tags on playable hands carry over. You can read the rest here each time you open the original copy.");
        ui.add_space(12.);
        let (_, r) = ui.allocate_space(vec2(ui.available_width(), 38.));
        if button(ui, r.with_max_x(r.left() + 100.), "Cancel", None) {
            ui.close();
        }
        button(ui, r.with_min_x(r.right() - 158.), action, Some(MINT))
    }
}
