use super::*;
use chop_solver::cards::{card_name, rank};
use std::cmp::Reverse;

const BATCH: usize = 12;

fn texture_key(f: &Flop) -> [usize; 4] {
    [
        f.pairing as usize,
        f.suits as usize,
        f.connected as usize,
        f.high_rank as usize,
    ]
}

// Score only on request. The catalog ID breaks ties independently of the pinned example order.
fn choose(data: &Data, selected: &[usize]) -> Vec<usize> {
    let boards = &data.catalog.boards;
    let mut picks = selected.to_vec();
    for _ in 0..BATCH.min(MAX_BOARDS - selected.len()) {
        let mut counts = [[0u8; 13]; 4];
        let mut cards = [0u8; 52];
        let mut ranks = Vec::new();
        let mut patterns = Vec::new();
        for &id in &picks {
            let f = &boards[id];
            ranks.push(f.cards.map(rank));
            let key = texture_key(f);
            patterns.push([key[0], key[1], key[2]]);
            for (i, v) in key.into_iter().enumerate() {
                counts[i][v] += 1;
            }
            for c in f.cards {
                cards[c as usize] += 1;
            }
        }
        let candidates = data
            .hits
            .ids
            .iter()
            .copied()
            .filter(|&id| boards[id].probability > 0. && !picks.contains(&id));
        let score = |id: usize| {
            let f = &boards[id];
            let key = texture_key(f);
            let seen = std::array::from_fn::<_, 4, _>(|i| counts[i][key[i]]);
            let variety = (
                !ranks.contains(&f.cards.map(rank)),
                seen.iter().filter(|&&n| n == 0).count(),
                !patterns.contains(&[key[0], key[1], key[2]]),
                Reverse(seen.iter().sum::<u8>()),
            );
            let reuse = f.cards.map(|c| cards[c as usize]).iter().sum::<u8>();
            (variety, f.probability, Reverse(reuse), Reverse(id))
        };
        let Some((_, id)) = candidates
            .map(|id| (score(id), id))
            .max_by(|a, b| a.0.partial_cmp(&b.0).expect("positive chance"))
        else {
            break;
        };
        picks.push(id);
    }
    picks.split_off(selected.len())
}

fn shortcut(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
}

impl List {
    pub(super) fn suggest(&mut self, ui: &Ui, area: Rect, data: &Data, mass: f64) {
        if (button(ui, area, "Suggest boards", None) || shortcut(ui, Key::S))
            && self.preview.is_none()
        {
            self.preview = Some(choose(data, &self.selected));
            ui.ctx().request_repaint();
            return;
        }
        let Some(ids) = &self.preview else { return };
        let modal = Modal::new(Id::unique("suggest flops"))
            .frame(Frame::new().inner_margin(22).corner_radius(16).fill(PANEL))
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ui.ctx(), |ui| {
                preview(ui, data, ids, self.selected.len(), mass)
            });
        if modal.should_close() || modal.inner == Some(false) {
            self.preview = None;
        } else if modal.inner == Some(true) {
            self.undo.push(self.selected.len());
            self.selected.extend_from_slice(ids);
            self.preview = None;
            self.review = true;
            self.reset_scroll = true;
        } else {
            return;
        }
        ui.ctx().request_discard("Close suggested boards");
    }

    pub(super) fn footer(&mut self, ui: &Ui, inner: Rect) {
        let at = inner.right_bottom() - vec2(0., 6.);
        if let Some(&count) = self.undo.last() {
            right(ui, at - vec2(122., 0.), "U", 13., MUTED);
            if button(
                ui,
                rect(at.x - 113., at.y - 13., 113., 26.),
                "Undo picks",
                None,
            ) || shortcut(ui, Key::U)
            {
                self.undo.pop();
                self.selected.truncate(count);
                self.review = count > 0;
                self.reset_scroll = true;
                ui.ctx().request_discard("Undo suggested flops");
            }
        } else {
            right(ui, at, "S   Suggest boards", 13., MINT);
        }
    }
}

fn preview(ui: &mut Ui, data: &Data, ids: &[usize], count: usize, mass: f64) -> Option<bool> {
    let n = ids.len();
    if n == 0 {
        let (_, r) = ui.allocate_space(vec2(465., 145.));
        heading(ui, r.min + vec2(0., 15.), "No new boards", 22., TEXT);
        let hits = &data.hits;
        let message = if count == MAX_BOARDS {
            "Your list is full. Remove a board or clear the list to make room."
        } else if let Some(error) = &hits.error {
            error
        } else if hits.ids.is_empty() {
            "No flops match. Change the cards or reset the filters."
        } else if hits.blocked == hits.ids.len() {
            "These flops block every possible deal. Try other cards or reset the filters."
        } else {
            "You already picked every playable match. Try another filter."
        };
        paragraph(ui, r.with_min_y(r.top() + 47.), message, MUTED);
        let close = rect(r.right() - 116., r.bottom() - 36., 116., 36.);
        return (button(ui, close, "Close", None) || shortcut(ui, Key::Enter)).then_some(false);
    }

    let (_, r) = ui.allocate_space(vec2(816., 182. + n.div_ceil(2) as f32 * 64.));
    let p = r.min;
    let after = ids
        .iter()
        .fold(mass, |sum, &id| sum + data.catalog.boards[id].probability);
    let noun = if n == 1 { "board" } else { "boards" };
    heading(
        ui,
        p + vec2(0., 15.),
        format!("{n} suggested {noun}"),
        23.,
        TEXT,
    );
    right(
        ui,
        pos2(r.right(), p.y + 15.),
        format!(
            "After adding   {} / {MAX_BOARDS}   ·   {} of all deals",
            count + n,
            percent(after)
        ),
        16.,
        MINT,
    );
    label(
        ui,
        p + vec2(0., 52.),
        "These matches vary in pairing, suits, high card and straight potential when your filters allow.",
        15.,
        TEXT,
    );
    label(
        ui,
        p + vec2(0., 77.),
        "New rank combinations come first. We favor likelier boards within each pattern.",
        14.,
        MUTED,
    );

    for (i, &id) in ids.iter().enumerate() {
        let f = &data.catalog.boards[id];
        let tile = rect(
            p.x + 414. * (i % 2) as f32,
            p.y + 101. + 64. * (i / 2) as f32,
            402.,
            58.,
        );
        ui.painter().rect_filled(tile, 8, WELL);
        let at = tile.left_center();
        for (j, c) in f.cards.into_iter().enumerate() {
            card(
                ui,
                rect(at.x + 10. + 33. * j as f32, at.y - 21., 29., 40.),
                c,
            );
        }
        let names = f.cards.map(card_name).join(" ");
        let (pair, suits) = texture(f);
        let desc = format!("{pair} · {suits}");
        let chance = percent(f.probability);
        heading(ui, at + vec2(121., -10.), &names, 15., TEXT);
        label(ui, at + vec2(121., 11.), &desc, 13., MUTED);
        right(ui, tile.right_center() - vec2(12., 0.), &chance, 14., MINT);
        readout(ui, tile, ("suggestion", id), || {
            format!("{names}, {desc}, {chance}")
        });
    }

    let y = r.bottom() - 38.;
    label(
        ui,
        pos2(p.x, y - 22.),
        "Chance covers only the exact boards selected. This set is for practice and cannot represent all flops.",
        14.,
        MUTED,
    );
    label(
        ui,
        pos2(p.x, y + 19.),
        "Keep current picks   ·   Enter to add   ·   Esc to cancel",
        14.,
        MUTED,
    );
    if button(ui, rect(r.right() - 254., y, 108., 38.), "Cancel", None) {
        return Some(false);
    }
    (button(
        ui,
        rect(r.right() - 134., y, 134., 38.),
        "Add picks",
        Some(MINT),
    ) || shortcut(ui, Key::Enter))
    .then_some(true)
}
