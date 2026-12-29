mod equities;

use super::*;
use icm::sheet::List;

pub(super) struct Review {
    sheet: Sheet,
    edits: Vec<String>,
    preview: Result<Preview, String>,
    fresh: bool,
}

struct Preview {
    next: Exact,
    summary: String,
    impact: String,
}

fn grouped(mut text: String) -> String {
    let end = text.find('.').unwrap_or(text.len());
    for i in (1..end).rev().skip(2).step_by(3) {
        text.insert(i, ',');
    }
    text
}

fn prize(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    if value < 0.01 {
        return "<0.01".into();
    }
    // A manually entered prize can exceed the image and paste limits.
    if value >= 1e9 {
        return number(value, 2);
    }
    grouped(
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string(),
    )
}

fn preview(exact: &Exact, list: List) -> Result<Preview, String> {
    let mut seats = exact.seats;
    let value = grouped(list.kind.format(list.total));
    let (stacks, prizes) = match list.kind {
        Kind::Prizes => (exact.stacks.clone(), list.text),
        Kind::Stacks => (list.text, exact.prizes.clone()),
    };
    let count = stacks.split(',').count();
    let n = prizes.split(',').count();
    if n > count {
        return Err(match list.kind {
            Kind::Prizes => {
                format!("{n} places for {count} seats. Shorten the list or update stacks first.")
            }
            Kind::Stacks => {
                format!("{count} seats for {n} prize entries. Shorten Prizes in ICM first.")
            }
        });
    }
    let table = calculate(&stacks, &prizes, &mut seats)
        .map_err(|e| format!("Check both lists in ICM. {e}."))?;
    let summary = match list.kind {
        Kind::Prizes => format!("{n} listed · USD {value} total · Stacks unchanged"),
        Kind::Stacks => format!("{count} seats · {value} chips · Prizes unchanged"),
    };
    let paid = table.prizes.iter().filter(|&&p| p > 0.).count();
    let impact = if seats != exact.seats {
        format!("{paid} of {count} paid · Comparing seats 1 and 2")
    } else {
        let value = table.field.players()[seats[0]].expected_prize;
        format!(
            "{paid} of {count} paid · Seat {} expects {}",
            seats[0] + 1,
            prize(value)
        )
    };
    Ok(Preview {
        next: Exact {
            stacks,
            prizes,
            seats,
            table: Ok(table),
        },
        summary,
        impact,
    })
}

fn index(row: &icm::sheet::Row) -> String {
    if row.first == row.last {
        row.first.to_string()
    } else {
        format!("{}–{}", row.first, row.last)
    }
}

fn key(kind: Kind) -> &'static str {
    match kind {
        Kind::Prizes => "Place",
        Kind::Stacks => "Seat",
    }
}

pub(super) fn amount_label(kind: Kind, row: &icm::sheet::Row) -> String {
    format!("{} {}", key(kind), index(row))
}

impl Review {
    pub(super) fn new(sheet: Sheet, exact: &Exact) -> Self {
        let edits = sheet
            .rows()
            .iter()
            .map(|r| r.original.clone())
            .collect::<Vec<_>>();
        let preview = sheet.check(&edits).and_then(|list| preview(exact, list));
        Self {
            sheet,
            edits,
            preview,
            fresh: true,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, r: Rect, exact: &mut Exact) -> bool {
        let prizes = self.sheet.kind() == Kind::Prizes;
        let key = key(self.sheet.kind());
        let (name, apply) = if prizes {
            ("Check prizes", "Use prizes")
        } else {
            ("Check stacks", "Use stacks")
        };
        heading(ui, r.left_top() + vec2(0., 12.), name, 20., TEXT);
        right(
            ui,
            r.right_top() + vec2(0., 12.),
            if prizes {
                "USD per place"
            } else {
                "Whole chips"
            },
            14.,
            MUTED,
        );
        let x = r.left();
        let raw = x + r.width() * 0.18;
        let edit = x + r.width() * 0.55;
        let y = r.top() + 48.;
        for (at, text) in [(x, key), (raw, "Original"), (edit, "Use this amount")] {
            label(ui, pos2(at, y), text, 14., MUTED);
        }
        let pitch = ((r.height() - 154.) / 10.).min(40.);
        let mut changed = false;
        for (i, (row, value)) in self.sheet.rows().iter().zip(&mut self.edits).enumerate() {
            let y = y + 14. + pitch * i as f32;
            let mid = y + (pitch - 4.) / 2.;
            heading(ui, pos2(x, mid), index(row), 15., TEXT);
            let name = amount_label(self.sheet.kind(), row);
            let original = rect(raw, y, edit - raw - 8., pitch - 4.);
            ui.painter().with_clip_rect(original).text(
                pos2(raw, mid),
                Align2::LEFT_CENTER,
                &row.original,
                FontId::monospace(14.),
                if value != &row.original { GOLD } else { TEXT },
            );
            ui.interact(
                original,
                ui.make_persistent_id(("import amount", i)),
                Sense::hover(),
            )
            .on_hover_text(&row.original);
            readout(ui, original, ("source", i), || {
                format!("{name} read as {}", row.original)
            });
            let cell = rect(edit, y, r.right() - edit, pitch - 4.);
            changed |= field(ui, cell, &name, value, self.fresh) != Ok(false);
            if self.sheet.kind().amount(value).is_err() {
                outline(ui, cell, 7, CORAL);
            }
        }
        self.fresh = false;
        if changed {
            self.preview = self
                .sheet
                .check(&self.edits)
                .and_then(|list| preview(exact, list));
        }
        let status = r.with_min_y(r.bottom() - 78.);
        let p = match &mut self.preview {
            Ok(p) => p,
            Err(e) => {
                paragraph(ui, status, &*e, CORAL);
                readout(ui, status, "list error", || e.clone());
                return false;
            }
        };
        let top = y + 22. + pitch * self.edits.len() as f32;
        let space = r.with_min_y(top).with_max_y(status.top() - 6.);
        equities::show(ui, space, exact, &p.next);
        let action = rect(r.right() - 116., r.bottom() - 38., 116., 38.);
        label(ui, status.left_top() + vec2(0., 13.), &p.summary, 15., MINT);
        label(ui, pos2(x, action.center().y), &p.impact, 14., TEXT);
        readout(
            ui,
            status.with_max_x(action.left() - 4.),
            "list check",
            || format!("{}. {}", p.summary, p.impact),
        );
        if button(ui, action, apply, Some(MINT))
            && call::fresh(ui)
            && !changed
            && !ui.ctx().will_discard()
        {
            std::mem::swap(exact, &mut p.next);
            return true;
        }
        false
    }
}
