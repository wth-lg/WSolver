//! An ungraded practice hand, borrowing prices from the active chart.
use super::{super::super::late, *};
use std::hash::{BuildHasher, RandomState};
use wsolver::table::sampled::chart::Combo;

pub(super) struct Question {
    hand: usize,
    pub lesson: bool,
    choice: Option<usize>,
    shared: bool,
    only: bool,
    coverage: String,
    suits: Option<compare::Suits>,
}

impl Question {
    pub fn draw(c: &Chart, lesson: bool, shared: bool) -> Option<Self> {
        let pool = c.calls()?;
        let unit = (RandomState::new().hash_one(()) >> 11) as f64 / (1_u64 << 53) as f64;
        let deal = pool.draw(unit)?;
        let hand = c.combos.iter().position(|h| h.combo == deal.combo)?;
        let coverage = if pool.count() == c.combos.len() {
            format!("All {} hands available", pool.count())
        } else {
            available(pool.count(), pool.share())
        };
        Some(Self {
            hand,
            lesson,
            choice: None,
            shared,
            suits: None,
            only: pool.count() == 1,
            coverage,
        })
    }

    pub fn show(&mut self, ui: &Ui, c: &Chart, unit: f64, row: Rect, area: Rect, gap: f32) -> bool {
        if let Some(suits) = &mut self.suits {
            if suits.show(ui, c, unit, row, area, gap) {
                self.suits = None;
            }
            return false;
        }
        let back = if self.lesson {
            "Back to lesson"
        } else {
            "Back to chart"
        };
        if button(ui, row.with_max_x(row.left() + 144.), back, None) || key(ui, Key::Escape) {
            ui.ctx().request_discard("Leave big blind practice");
            return true;
        }
        let cards = &c.combos[self.hand];
        heading(
            ui,
            row.left_center() + vec2(164., 0.),
            format!("Big blind   /   Practice   ·   {}", method(self.shared)),
            18.,
            TEXT,
        );
        right(ui, row.right_center(), &self.coverage, 14., MUTED);
        readout(
            ui,
            row.with_min_x(row.left() + 157.),
            "blind practice",
            || {
                format!(
                    "Big blind practice. {}. {}",
                    method(self.shared),
                    self.coverage
                )
            },
        );
        let left = area.with_max_x(area.center().x - gap * 0.5);
        let right = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        situation(ui, left.shrink(22.), cards);
        let body = right.shrink(24.);
        let r = Rect::from_center_size(body.center(), body.size().min(vec2(500., 438.)));
        let repeat = ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            })
        });
        if let Some(choice) = self.choice {
            reveal(ui, r, cards, choice, unit);
            let bar = r.with_min_y(r.bottom() - 48.);
            let compare = button(
                ui,
                if self.only {
                    bar
                } else {
                    bar.with_max_x(bar.center().x - 5.)
                },
                "Compare suits   S",
                None,
            ) || key(ui, Key::S);
            let next = !self.only
                && (button(
                    ui,
                    bar.with_min_x(bar.center().x + 5.),
                    "Next hand   N",
                    Some(MINT),
                ) || key(ui, Key::N));
            if compare && !repeat {
                self.suits = Some(compare::Suits::new(c, self.hand, self.shared));
                ui.ctx().request_discard("Compare suits after answering");
            } else if next && !repeat {
                *self = Self::draw(c, self.lesson, self.shared).expect("same supported chart");
                ui.ctx().request_discard("Draw another big blind hand");
            }
        } else if let Some(choice) = ask(ui, r, self.only)
            && !repeat
        {
            self.choice = Some(choice);
            ui.ctx().request_discard("Reveal the two prices");
        }
        false
    }
}

fn situation(ui: &Ui, r: Rect, h: &Combo) {
    let cards = combo_cards(h.combo as usize);
    for (i, &id) in cards.iter().enumerate() {
        card(ui, rect(r.left() + i as f32 * 65., r.top(), 58., 81.), id);
    }
    heading(
        ui,
        r.min + vec2(147., 23.),
        "You   ·   Big blind",
        21.,
        TEXT,
    );
    label(
        ui,
        r.min + vec2(147., 58.),
        "1 bb posted   ·   99 bb left",
        15.,
        MUTED,
    );
    let table = r.with_min_y(r.top() + 101.).with_max_y(r.bottom() - 74.);
    let scene = Rect::from_center_size(table.center(), table.size().min(vec2(555., 344.)));
    late::big_blind(ui, scene);
    let line = "Three folds   ·   Button raises to 2.5 bb   ·   SB folds";
    heading(ui, r.left_bottom() - vec2(0., 39.), line, 15., TEXT);
    let rule = "No re-raises or rake. A call goes to showdown.";
    label(ui, r.left_bottom() - vec2(0., 11.), rule, 14., MUTED);
    readout(ui, r, "blind situation", || {
        format!(
            "You hold {} in the big blind. One big blind posted, 99 left. Pot 4 big blinds. {line}. {rule}",
            card_names(&cards)
        )
    });
}

fn ask(ui: &Ui, r: Rect, only: bool) -> Option<usize> {
    let at = |dy| r.min + vec2(0., dy);
    heading(ui, at(20.), "What would you do?", 26., TEXT);
    let message =
        "You close the action. Call 1.5 bb for a final pot of 5.5 bb, or give up your blind.";
    paragraph(
        ui,
        r.with_min_y(at(58.).y).with_max_y(at(112.).y),
        message,
        TEXT,
    );
    let info = rect(r.left(), at(124.).y, r.width(), 76.);
    ui.painter().rect_filled(info, 8, WELL);
    for (i, (name, value)) in [
        ("In the pot", "4 bb"),
        ("To call", "1.5 bb"),
        ("Share needed", "27.3%"),
    ]
    .into_iter()
    .enumerate()
    {
        let p = info.min + vec2(14. + i as f32 * info.width() / 3., 0.);
        label(ui, p + vec2(0., 20.), name, 14., MUTED);
        heading(
            ui,
            p + vec2(0., 49.),
            value,
            21.,
            if i == 2 { GOLD } else { TEXT },
        );
    }
    let guide = if only {
        "Just one hand qualifies. For more hands, increase Fresh tries in the chart and measure again."
    } else {
        "Hands are drawn by how often they reach this decision. Try a move to see both estimates."
    };
    let actions = rect(r.left(), at(238.).y, r.width(), 68.);
    let note = r.with_min_y(at(343.).y);
    paragraph(ui, note, guide, MUTED);
    readout(ui, r.with_max_y(actions.top()), "choose action", || {
        format!("What would you do? {message} Required pot share 27.3 percent.")
    });
    readout(ui, note, "eligible draws", || guide.into());
    let mut picked = None;
    for (i, (name, k)) in [("1    Fold", Key::Num1), ("2    Call 1.5 bb", Key::Num2)]
        .into_iter()
        .enumerate()
    {
        let w = (actions.width() - 12.) / 2.;
        if button(
            ui,
            rect(
                actions.left() + i as f32 * (w + 12.),
                actions.top(),
                w,
                actions.height(),
            ),
            name,
            None,
        ) || key(ui, k)
        {
            picked = Some(i);
        }
    }
    picked
}

fn reveal(ui: &Ui, r: Rect, h: &Combo, choice: usize, unit: f64) {
    let q = h.row.supported_price().expect("hand drawn from calls");
    let delta = q.difference(1, 0).expect("both actions measured");
    let d = delta.ticks / unit;
    let se = delta.standard_error.expect("supported sample") / unit;
    let close = d.abs() <= 2. * se;
    let title = if close {
        "Too close to call"
    } else if d > 0. {
        "Call leads in this sample"
    } else {
        "Fold leads in this sample"
    };
    let names = ["Fold", "Call 1.5 bb"];
    let at = |dy| r.min + vec2(0., dy);
    let pick = format!("You chose {}", names[choice]);
    heading(ui, at(10.), &pick, 15., MUTED);
    heading(ui, at(48.), title, 24., if close { GOLD } else { MINT });
    label(ui, at(91.), "Action", 14., MUTED);
    let x = r.right() - 122.;
    right(ui, pos2(x, at(91.).y), "Trained mix", 14., MUTED);
    right(ui, r.right_top() + vec2(-10., 91.), "Net bb", 14., MUTED);
    let mut speech = format!("{pick}. {title}.");
    for (i, name) in names.iter().enumerate() {
        let tile = rect(r.left(), at(110. + 48. * i as f32).y, r.width(), 43.);
        ui.painter().rect_filled(tile, 7, WELL);
        if i == choice {
            outline(ui, tile, 7, BLUE);
        }
        let y = tile.center().y;
        let amount = format!("{:+.3}", q.values[i].ticks / unit);
        let frequency = play::percent(q.mix.as_ref().unwrap()[i], false);
        heading(ui, pos2(r.left() + 11., y), name, 16., TEXT);
        right(ui, pos2(x, y), &frequency, 16., TEXT);
        right(ui, pos2(r.right() - 11., y), &amount, 16., TEXT);
        speech.push_str(&format!(
            " {name}. Trained mix {frequency}. Net {amount} big blinds."
        ));
    }
    let line = format!("Call minus fold   {d:+.3} bb");
    let error = format!("Paired SE   {se:.3} bb");
    heading(ui, at(232.), &line, 16., TEXT);
    right(ui, r.right_top() + vec2(0., 232.), &error, 15., TEXT);
    let reason = if close {
        "The gap is within two standard errors. This sample gives no clear preference."
    } else {
        "The gap exceeds two standard errors in this sample. It can change with further training."
    };
    paragraph(
        ui,
        r.with_min_y(at(256.).y).with_max_y(at(309.).y),
        reason,
        if close { GOLD } else { TEXT },
    );
    let why = "Net includes your posted blind. SE measures sampling error in the difference, with the strategy held fixed.";
    paragraph(
        ui,
        r.with_min_y(at(313.).y).with_max_y(r.bottom() - 62.),
        why,
        MUTED,
    );
    readout(ui, r.with_max_y(r.bottom() - 60.), "answer", || {
        format!("{speech} {line}. {error}. {reason} {why}")
    });
}
