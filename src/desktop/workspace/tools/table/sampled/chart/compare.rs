//! Suit-by-suit variation under a fixed learned profile.
use super::*;
use wsolver::table::sampled::chart::Combo;

pub(super) struct Suits {
    ids: Vec<usize>,
    dealt: usize,
    current: usize,
    focus: bool,
    shared: bool,
}
impl Suits {
    pub(super) fn new(c: &Chart, hand: usize, shared: bool) -> Self {
        let class = c.combos[hand].class;
        let ids: Vec<_> = c
            .combos
            .iter()
            .enumerate()
            .filter_map(|(i, h)| (h.class == class).then_some(i))
            .collect();
        let dealt = ids.iter().position(|&i| i == hand).unwrap();
        Self {
            ids,
            dealt,
            current: dealt,
            focus: true,
            shared,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        c: &Chart,
        unit: f64,
        row: Rect,
        area: Rect,
        gap: f32,
    ) -> bool {
        if button(
            ui,
            row.with_max_x(row.left() + 156.),
            "Back to answer",
            None,
        ) || key(ui, Key::Escape)
        {
            ui.ctx().request_discard("Resume answer");
            return true;
        }
        let class = model::class(c.combos[self.ids[self.dealt]].class);
        let n = self.ids.len();
        let title = format!(
            "{class}   /   {n} ways to hold this hand   ·   {}",
            method(self.shared)
        );
        heading(ui, row.left_center() + vec2(174., 0.), &title, 18., TEXT);
        right(
            ui,
            row.right_center(),
            "Select a row   ·   Up and down to browse",
            14.,
            MUTED,
        );
        readout(ui, row.with_min_x(row.left() + 170.), "suit list", || {
            title.clone()
        });
        let left = area.with_max_x(area.center().x - gap * 0.5);
        let detail = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, detail);
        let list = left.shrink(17.);
        let stride = ((list.height() - 38.) / n as f32).min(64.);
        let y = list.top() + 38.;
        let cols = [
            list.left() + 12.,
            list.right() - 219.,
            list.right() - 92.,
            list.right() - 12.,
        ];
        label(ui, pos2(cols[0], list.top() + 12.), "Cards", 14., MUTED);
        for (x, name) in cols[1..]
            .iter()
            .zip(["Call mix", "Call − fold (bb)", "SE (bb)"])
        {
            right(ui, pos2(*x, list.top() + 12.), name, 14., MUTED);
        }
        let old = self.current;
        if key(ui, Key::ArrowDown) {
            self.current = (self.current + 1) % n
        }
        if key(ui, Key::ArrowUp) {
            self.current = (self.current + n - 1) % n
        }
        let focus = std::mem::take(&mut self.focus) || self.current != old;
        for (j, &i) in self.ids.iter().enumerate() {
            let tile = rect(
                list.left(),
                y + stride * j as f32,
                list.width(),
                stride - 3.,
            );
            let response = hit(ui, tile, ("blind suits", i));
            if response.clicked() {
                response.request_focus();
                self.current = j;
                ui.ctx().request_discard("Select suit combination");
            }
            let active = j == self.current;
            if active && focus && response.enabled() {
                response.request_focus();
            }
            if response.has_focus() {
                ui.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        response.id,
                        EventFilter {
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    )
                });
            }
            let fill = if active {
                rgb(29, 68, 72)
            } else if response.hovered() {
                rgb(43, 56, 76)
            } else {
                WELL
            };
            ui.painter().rect_filled(tile, 6, fill);
            if active || response.has_focus() {
                outline(ui, tile, 6, if response.has_focus() { TEXT } else { MINT });
            }
            let h = &c.combos[i];
            let speech = entry(ui, tile, cols, h, unit, j == self.dealt);
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    response.enabled(),
                    active,
                    speech.clone(),
                )
            });
        }
        details(
            ui,
            detail.shrink(22.),
            &c.combos[self.ids[self.current]],
            self.current == self.dealt,
            self.shared,
        );
        false
    }
}

fn entry(ui: &Ui, r: Rect, x: [f32; 4], h: &Combo, unit: f64, dealt: bool) -> String {
    let cards = combo_cards(h.combo as usize);
    let y = r.center().y;
    combo(ui, r.with_max_x(r.left() + 80.), cards);
    let mut speech = card_names(&cards);
    if dealt {
        heading(ui, pos2(r.left() + 81., y), "Dealt", 14., MINT);
        speech.push_str(". Dealt hand");
    }
    if let Some(v) = h.row.supported_price() {
        let mix = play::percent(v.mix.as_ref().unwrap()[1], false);
        let delta = v.difference(1, 0).unwrap();
        let d = format!("{:+.3}", delta.ticks / unit);
        let se = format!("{:.3}", delta.standard_error.unwrap() / unit);
        right(ui, pos2(x[1], y), &mix, 15., TEXT);
        right(ui, pos2(x[2], y), &d, 15., TEXT);
        right(ui, pos2(x[3], y), &se, 15., TEXT);
        speech.push_str(&format!(
            ". Call mix {mix}. Call minus fold {d} big blinds. Paired SE {se} big blinds."
        ));
    } else {
        right(ui, pos2(x[3], y), "Needs more samples", 14., GOLD);
        speech.push_str(". Needs more samples.");
    }
    speech
}

fn details(ui: &Ui, r: Rect, h: &Combo, dealt: bool, shared: bool) {
    let r = Rect::from_center_size(r.center(), r.size().min(vec2(508., 435.)));
    let cards = combo_cards(h.combo as usize);
    for (i, &c) in cards.iter().enumerate() {
        card(ui, rect(r.left() + i as f32 * 62., r.top(), 55., 77.), c);
    }
    let title = if dealt {
        "Your hand"
    } else {
        "Another way to hold it"
    };
    heading(ui, r.min + vec2(140., 21.), title, 21., TEXT);
    let row = &h.row;
    let kind = if row.supported_price().is_some() {
        "Available in practice"
    } else {
        "Needs more samples"
    };
    label(ui, r.min + vec2(140., 54.), kind, 15., MUTED);
    let mut speech = format!("{title}. {}. {kind}.", card_names(&cards));
    let metrics = [
        (
            "Training deals with opponent reach",
            row.training.counterfactual.to_string(),
        ),
        ("Fresh deals with line reach", row.reached.to_string()),
        (
            "Effective fresh deals",
            row.conditional
                .as_ref()
                .map_or_else(|| "0".into(), |v| format!("{:.1}", v.effective_samples)),
        ),
    ];
    for (i, (name, value)) in metrics.into_iter().enumerate() {
        let tile = rect(r.left(), r.top() + 103. + 39. * i as f32, r.width(), 35.);
        ui.painter().rect_filled(tile, 6, WELL);
        label(ui, tile.left_center() + vec2(12., 0.), name, 15., TEXT);
        right(ui, tile.right_center() - vec2(12., 0.), &value, 15., TEXT);
        speech.push_str(&format!(" {name} {value}."));
    }
    let why = if shared {
        "The model learned one mix for these hands. Each price uses only fresh deals with those exact cards, so the prices can vary by chance."
    } else {
        "All four suits play by the same rules. The model learned each combination from different deals. Its mix and the fresh estimates can vary just by chance."
    };
    let note = "SE measures noise in call minus fold for one hand. It leaves out training error. A higher estimate here is no reason to prefer one suit.";
    heading(
        ui,
        r.min + vec2(0., 254.),
        "Why do the suits differ?",
        20.,
        TEXT,
    );
    paragraph(
        ui,
        r.with_min_y(r.top() + 282.).with_max_y(r.top() + 353.),
        why,
        TEXT,
    );
    paragraph(ui, r.with_min_y(r.top() + 359.), note, MUTED);
    readout(ui, r, "suit detail", || {
        format!("{speech} Why do the suits differ? {why} {note}")
    });
}
