use super::super::{combo_index, result::price};
use super::pending::Work;
use super::*;

// The first price block has at most 32,768 proposals.
// A second block uses at most another 32,768.
const FRESH: u64 = 65_536;

impl Study {
    pub(super) fn check_prices(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        hand: [Card; 2],
    ) -> bool {
        let pair = self.comparison.as_mut().unwrap();
        let p = &self.prices;
        if !pair.viewing {
            let label = if pair.fresh.is_some() {
                "Review check"
            } else {
                "Check on new deals"
            };
            if !button(
                ui,
                rect(head.right() - 358., head.top(), 201., head.height()),
                label,
                None,
            ) && !key(ui, Key::R)
            {
                return false;
            }
            let f = self.fit.clone();
            let index = p.index;
            let n = p.draws.max(8192);
            pair.fresh.get_or_insert_with(|| {
                Work::start(move |stop| {
                    f.analyze(index, FRESH, n, stop)?
                        .ok_or_else(|| "Pricing stopped.".into())
                })
            });
            pair.viewing = true;
            ui.ctx().request_discard("Compare prices on new deals");
            return true;
        }
        heading(
            ui,
            head.left_center(),
            "Same strategy, new deals",
            19.,
            TEXT,
        );
        let check = pair.fresh.as_mut().unwrap();
        if check.update(ui,head,area,"Checking the same moves on a separate set of deals. Your original prices stay in place.","Back to comparison"){
            if !matches!(check,Work::Done(_)){pair.fresh=None;}
            pair.viewing=false;
            ui.ctx().request_discard("Keep original prices");
            return true;
        }
        let Work::Done(extra) = check else {
            return true;
        };
        let id = combo_index(hand[0], hand[1]);
        let all = pair.range || p.hand(id).is_none();
        let Some(second) = (if all {
            Some(&extra.range)
        } else {
            extra.hand(id)
        }) else {
            let why = "The second set did not reach this exact pair. Try the range comparison.";
            paragraph(ui, area.shrink(22.), why, TEXT);
            readout(ui, area, "missing pair", || why.into());
            return true;
        };
        let first = if all { &p.range } else { p.hand(id).unwrap() };
        let board = self.fit.policy().board();
        let node = board.tree().node(p.index).unwrap();
        let a = pair.a;
        let b = pair.b;
        let one = prices::name(node, p.actions[a]);
        let two = prices::name(node, p.actions[b]);
        let subject = if all { "All hands" } else { "Example hand" };
        let who = seat(board.line().game().stacks.len(), p.seat);
        let title = format!("{one} vs {two}");
        panel(ui, area);
        let boxr = area.shrink(24.);
        let at = |y| boxr.min + vec2(0., y);
        heading(ui, at(16.), &title, 21., TEXT);
        for (i, &c) in board.cards().iter().enumerate() {
            card_badge(
                ui,
                rect(
                    boxr.right() - 244. + 50. * i as f32,
                    boxr.top() + 1.,
                    45.,
                    28.,
                ),
                c,
            );
        }
        let seat = format!("{who}    ·    {subject}");
        label(ui, at(54.), &seat, 15., MUTED);
        if !all {
            combo(
                ui,
                rect(boxr.left() + 268., boxr.top() + 42., 66., 24.),
                hand,
            );
        }
        let cards = if all {
            String::new()
        } else {
            format!("{}. ", card_names(&hand))
        };
        readout(
            ui,
            boxr.with_max_y(boxr.top() + 74.),
            "fresh subject",
            || {
                format!(
                    "{title}. {seat}. {cards}Board {}.",
                    card_names(board.cards())
                )
            },
        );
        let width = (boxr.width() - 14.) / 2.;
        let mut sure = true;
        let mut values = [0.; 2];
        for (j, (label_text, n, v)) in
            [("Original", p.draws, first), ("Fresh", extra.draws, second)]
                .into_iter()
                .enumerate()
        {
            let r = rect(
                boxr.left() + j as f32 * (width + 14.),
                boxr.top() + 86.,
                width,
                181.,
            );
            let row = |y| r.min + vec2(19., y);
            let title = format!("{label_text}    ·    {n} draws");
            let diff = v.difference(a, b).unwrap();
            let price_text = format!("{} bb", price(diff.ticks / 2.));
            values[j] = diff.ticks;
            sure &=
                v.effective() >= 32. && diff.error.is_some_and(|err| diff.ticks.abs() > 2. * err);
            let error = diff
                .error
                .map_or("Too few draws for an error estimate".to_string(), |e| {
                    format!("Paired standard error    {:.4} bb", e / 2.)
                });
            let count = format!("{:.1} effective draws", v.effective());
            ui.painter().rect_filled(r, 12, WELL);
            heading(ui, row(28.), &title, 16., TEXT);
            heading(
                ui,
                row(73.),
                &price_text,
                25.,
                if j == 0 { BLUE } else { MINT },
            );
            label(ui, row(118.), &error, 15., TEXT);
            label(ui, row(149.), &count, 14., MUTED);
            readout(ui, r, ("deal block", j), || {
                format!("{title}. {price_text}. {error}. {count}.")
            });
        }
        let summary = if !sure {
            "Too close to rely on the order".to_owned()
        } else if values[0] * values[1] < 0. {
            "The order changed on the new deals".to_owned()
        } else {
            format!(
                "Both sets favor {}",
                if values[0] > 0. { &one } else { &two }
            )
        };
        heading(ui, at(310.), &summary, 19., TEXT);
        let note = "A positive difference favors the first move. A set is close within two standard errors or below 32 effective draws. Both sets use the same training. More training can still change the result.";
        paragraph(ui, boxr.with_min_y(boxr.top() + 344.), note, MUTED);
        readout(
            ui,
            boxr.with_min_y(boxr.top() + 285.),
            "fresh result",
            || format!("{summary}. {note}"),
        );
        true
    }
}
