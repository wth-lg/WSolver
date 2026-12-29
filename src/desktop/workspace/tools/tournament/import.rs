//! A draft belongs to this view. Commit only the exact preview the player saw.
#[cfg(target_os = "macos")]
mod mac;
mod review;

use super::*;
use icm::sheet::{Kind, MAX_BYTES, MAX_CELL, Sheet};

pub(super) const INPUT: &str = "Tournament table";
const PRIZES: &str = "Place     Payout\n1st       $65.00\n2nd       $35.00";
const STACKS: &str = "Seat      Chips\n1         10,000\n2         6,000\n3         4,000";

#[derive(Default)]
pub(super) struct Panel {
    #[cfg(target_os = "macos")]
    source: mac::Source,
    text: String,
    seen: bool,
    review: Option<review::Review>,
    error: Option<String>,
}

impl Panel {
    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, exact: &mut Exact) -> bool {
        let left = body.with_max_x(body.left() + body.width() * 0.44);
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let r = left.shrink(18.);
        let other = right.shrink(18.);
        let cancel = rect(r.right() - 84., r.top(), 84., 30.);
        if (button(ui, cancel, "Cancel", None) || holdem::key(ui, Key::Escape)) && call::fresh(ui) {
            call::go(ui, "Import list");
            return false;
        }
        heading(ui, r.min + vec2(0., 14.), "Import a list", 21., TEXT);
        #[cfg(target_os = "macos")]
        let in_image = self.image(ui, r, exact);
        #[cfg(target_os = "macos")]
        if self.source.picker.is_some() {
            return true;
        }
        #[cfg(not(target_os = "macos"))]
        let in_image = false;
        if !in_image {
            self.paste(ui, r, exact);
        }
        if let Some(review) = &mut self.review {
            if review.show(ui, other, exact) {
                call::go(ui, "Import list");
                return false;
            }
        } else {
            instructions(ui, other, self.error.as_deref());
        }
        true
    }

    fn paste(&mut self, ui: &mut Ui, r: Rect, exact: &Exact) {
        #[cfg(target_os = "macos")]
        let hint = "Paste two labelled columns or drop a PNG or JPEG here. Include the headings and start at 1.";
        #[cfg(not(target_os = "macos"))]
        let hint =
            "Paste two columns with a header. Start at 1 and include each place or seat in order.";
        let area = r.with_min_y(r.top() + 44.).with_max_y(r.top() + 92.);
        paragraph(ui, area, hint, MUTED);
        readout(ui, area, "paste help", || hint.into());
        let input = r.with_min_y(r.top() + 96.).with_max_y(r.bottom() - 102.);
        let update = field(ui, input, INPUT, &mut self.text, !self.seen);
        self.seen = true;
        if update != Ok(false) {
            self.review = None;
            self.error = update
                .err()
                .map(|_| "Paste a table of up to 4 KiB. The entire edit was cleared.".into());
        }
        if self.text.is_empty() && update == Ok(false) {
            paragraph(
                ui,
                input.shrink(14.),
                "Place    Payout    or    Seat    Chips",
                MUTED,
            );
        }
        let y = r.bottom() - 84.;
        if button(ui, rect(r.right() - 72., y, 72., 30.), "Clear", None) && call::fresh(ui) {
            *self = Self::default();
            call::go(ui, INPUT);
        }
        let mut example = false;
        for (i, (name, sample)) in [("Prize example", PRIZES), ("Stack example", STACKS)]
            .into_iter()
            .enumerate()
        {
            if button(
                ui,
                rect(r.left() + i as f32 * 124., y, 116., 30.),
                name,
                None,
            ) && call::fresh(ui)
            {
                self.text = sample.into();
                self.seen = false;
                example = true;
            }
        }
        let check = rect(r.left(), r.bottom() - 38., r.width(), 38.);
        if button(ui, check, "Review list", Some(MINT)) && call::fresh(ui) || example {
            match Sheet::parse(&self.text) {
                Ok(sheet) => {
                    self.review = Some(review::Review::new(sheet, exact));
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(e);
                    call::go(ui, INPUT);
                    self.review = None;
                }
            }
            ui.ctx().request_discard("Update tournament review");
        }
    }
}

fn instructions(ui: &Ui, r: Rect, error: Option<&str>) {
    let y = r.top();
    let x = r.left();
    heading(
        ui,
        pos2(x, y + 14.),
        if error.is_some() {
            "Check the table"
        } else {
            "Before you apply"
        },
        20.,
        TEXT,
    );
    let note = error.unwrap_or(
        "Review every amount here. You can edit the numbers before you replace the current list.",
    );
    let area = r.with_min_y(y + 44.).with_max_y(y + 106.);
    paragraph(ui, area, note, if error.is_some() { CORAL } else { MUTED });
    readout(ui, area, "list instructions", || note.into());
    for (i,(title,hint,sample)) in [
        ("Prizes","Use US dollars. Unlisted places pay zero. A range like 2–3 pays the amount to each player.",PRIZES),
        ("Stacks","Use whole chips for all 2–10 seats. Keep each seat in the same order as the calculator.",STACKS)
    ].into_iter().enumerate(){
        let top=y+110.+i as f32*155.;
        let card=rect(x,top,r.width(),144.);
        ui.painter().rect_filled(card,9,WELL);
        let w=card.shrink(14.);
        let split=w.right()-159.;
        heading(ui,w.min+vec2(0.,12.),title,17.,MINT);
        paragraph(ui,w.with_min_y(top+50.).with_max_x(split-8.),hint,TEXT);
        ui.painter().text(pos2(split,card.center().y),Align2::LEFT_CENTER,sample,FontId::monospace(14.),MUTED);
        readout(ui,card,("sample",i),||format!("{title}. {hint} {sample}"));
    }
}

// Reject the entire edit. Truncating even a single digit changes the tournament.
fn field(ui: &mut Ui, r: Rect, name: &str, text: &mut String, fresh: bool) -> Result<bool, ()> {
    let id = ui.make_persistent_id(name);
    if fresh {
        TextEdit::store_state(ui.ctx(), id, Default::default());
    }
    let multi = name == INPUT;
    let limit = if multi { MAX_BYTES } else { MAX_CELL };
    let rejected = ui.memory(|m| m.has_focus(id))
        && ui.input_mut(|i| {
            let n = i.events.len();
            i.events.retain(|e| match e {
                Event::Paste(v) | Event::Text(v) => {
                    v.len() <= limit && (multi || !v.chars().any(char::is_control))
                }
                _ => true,
            });
            n != i.events.len()
        });
    ui.painter().rect_filled(r, 7, WELL);
    let area = r.shrink2(vec2(8., if multi { 8. } else { 1. }));
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(area));
    child.shrink_clip_rect(area);
    let edit = if multi {
        TextEdit::multiline(text).desired_rows(1)
    } else {
        TextEdit::singleline(text).align(Align2::LEFT_CENTER)
    };
    let edit = edit
        .id(id)
        .frame(Frame::NONE)
        .margin(0)
        .font(FontId::monospace(15.))
        .min_size(area.size())
        .desired_width(area.width());
    let response = if multi {
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if fresh {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(&mut child, |ui| ui.add(edit)).inner
    } else {
        child.add(edit)
    };
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_label(name));
    if response.gained_focus() && !multi {
        ui.ctx().request_repaint();
    }
    outline(ui, r, 7, if response.has_focus() { MINT } else { LINE });
    if rejected || text.len() > limit {
        text.clear();
        TextEdit::store_state(ui.ctx(), id, Default::default());
        ui.ctx().request_discard("Reject partial table");
        return Err(());
    }
    Ok(response.changed())
}
