use super::*;

pub(super) fn put(ui: &Ui, r: Rect, t: &str, size: f32, c: Color32) {
    ui.painter().text(
        r.left_center(),
        Align2::LEFT_CENTER,
        t,
        fit(ui, t, size, r.width()),
        c,
    );
}

fn amount(v: f64) -> String {
    if v == 0. {
        "0.0000".into()
    } else if v.abs() < 0.00005 {
        "≈ 0".into()
    } else {
        format!("{v:+.4}")
    }
}

fn change_detail(ui: &Ui, r: Rect, id: impl AsIdSalt, v: f64, caption: impl Fn() -> String) {
    if v != 0. && v.abs() < 0.00005 {
        crate::desktop::study::frequencies::describe(
            ui,
            r,
            id,
            format!(
                "{} Less than 0.00005 bb per 100 from zero. Solver value {v:+.7e}.",
                caption()
            ),
        );
    } else {
        readout(ui, r, id, caption);
    }
}

fn rates(before: f64, after: f64, giving: bool) -> String {
    let start = percent(before);
    let end = percent(after);
    if start != end {
        return format!("{start} → {end}");
    }
    let (a, b) = (100. * before, 100. * after);
    for places in [4, 6] {
        let x = format!("{a:.places$}");
        let y = format!("{b:.places$}");
        if x != y {
            return format!("{x}% → {y}%");
        }
    }
    let dir = if giving { "lower" } else { "higher" };
    format!("{start}  ·  slightly {dir}")
}

fn offer(
    ui: &Ui,
    r: Rect,
    s: f32,
    names: &[String; 2],
    [hand, after]: [ExchangeHand; 2],
    giving: bool,
    delta: f64,
) {
    let x = r.left() + 18.;
    let y = r.top();
    let w = r.width() - 36.;
    let color = if giving { GOLD } else { MINT };
    let [m, a] = names;
    let play = if giving {
        format!("{m} → {a}")
    } else {
        format!("{a} → {m}")
    };
    let side = if giving { "Give up" } else { "Take on" };
    let title = format!("{side}   ·   {m}");
    let row = |top| rect(x, y + top, w, 26.);
    ui.painter().rect_filled(r, 14, WELL);
    for (i, c) in hand.cards.iter().enumerate() {
        card(ui, rect(x + 46. * i as f32, y + 16., 40., 57.), *c);
    }
    put(ui, row(17.).with_min_x(x + 105.), &title, 19. * s, color);
    let deals = format!("{} of all deals", percent(hand.share));
    put(ui, row(45.).with_min_x(x + 105.), &deals, 14. * s, MUTED);
    let rates = rates(hand.rates[0], after.rates[0], giving);
    put(ui, row(93.), &rates, 22. * s, TEXT);
    let line = rect(x, y + 133., w, 7.);
    let fill = |p: f64| line.with_max_x(x + w * p as f32);
    ui.painter().rect_filled(line, 3, LINE);
    ui.painter()
        .rect_filled(fill(hand.rates[0].max(after.rates[0])), 3, color);
    ui.painter().rect_filled(
        fill(hand.rates[0].min(after.rates[0])),
        3,
        rgb(96, 117, 144),
    );
    let [v, t] = hand.values.map(|a| if a.abs() < 0.00005 { 0. } else { a });
    let ev = format!("{m}  {v:.4} bb    ·    {a}  {t:.4} bb");
    put(ui, row(153.), &ev, 15. * s, MUTED);
    let change = format!("{} bb / 100 deals", amount(100. * delta));
    put(ui, row(191.), &change, 18. * s, TEXT);
    change_detail(ui, r, ("moving", hand.cards), 100. * delta, || {
        format!(
            "{}. {deals}. {title}. {play}. {rates}. {ev}. {change}.",
            name(hand.cards)
        )
    });
}

impl Pair {
    pub(super) fn show(&mut self, ui: &mut Ui, r: Rect, game: &Solved, s: f32) {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let Method::Compact(info) = game.method() else {
            return;
        };
        let Some(rule) = game.opening_rate() else {
            return;
        };
        let [m, a] = &self.labels;
        let title = format!("{m} stays at {} overall", percent(rule.achieved));
        let rate = format!("{m}  ·  {}", percent(rule.achieved));
        put(
            ui,
            rect(x + 170., y + 6., w - 766., 34.),
            &rate,
            17. * s,
            MINT,
        );
        let Ok(swap) = self.terms.transfer(self.from, self.to, self.amount()) else {
            return;
        };
        let n = swap.amount * 100.;
        let count = if n < 0.005 {
            "fewer than 1 in 10,000 deals".into()
        } else {
            format!("{n:.2} of every 100 deals")
        };
        let intro =
            format!("Trade {m} for {a} on {count}. The other hand makes the opposite trade.");
        let guide = rect(x, y + 63., w, 30.);
        put(ui, guide, &intro, 16. * s, TEXT);
        readout(ui, guide, "exchange", || format!("{title}. {intro}"));
        let hands = self.terms.hands();
        let width = (w - 18.) / 2.;
        for (i, k) in [self.from, self.to].into_iter().enumerate() {
            offer(
                ui,
                rect(x + i as f32 * (width + 18.), y + 109., width, 232.),
                s,
                &self.labels,
                [hands[k], swap.after[i]],
                i == 0,
                swap.changes[i],
            );
        }

        let reverse = hands[self.to].give().min(hands[self.from].take()) > 0.;
        let step = (w - 200.) / 3.;
        for (i, label) in ["Up to 1 in 100", "Half available", "Maximum"]
            .iter()
            .enumerate()
        {
            let b = rect(x + i as f32 * step, y + 360., step - 8., 42.);
            if control(ui, b, label, (self.size == i).then_some(MINT), s) && self.size != i {
                self.size = i;
                ui.ctx().request_discard("Size this exchange");
            }
        }
        let right = rect(r.right() - 188., y + 360., 188., 42.);
        if reverse {
            if control(ui, right, "Reverse trade", None, s) {
                std::mem::swap(&mut self.from, &mut self.to);
                ui.ctx().request_discard("Reverse the two holdings");
            }
        } else {
            put(ui, right, "One way only", 15. * s, MUTED);
        }

        let change = swap.changes.iter().sum::<f64>();
        let net = format!("{} bb / 100 deals", amount(100. * change));
        let gap = info.progress.gain.iter().sum::<f64>();
        let (flag, tint) = if game.solution().stopped != Stop::Target {
            ("Provisional", GOLD)
        } else if change.abs() <= gap {
            ("Within combined gains", GOLD)
        } else if change < 0. {
            ("Lower EV", CORAL)
        } else {
            ("Check precision", GOLD)
        };
        let strip = rect(x, y + 425., w, 78.);
        ui.painter().rect_filled(strip, 12, WELL);
        let total = format!("Net change    {net}");
        put(
            ui,
            strip.shrink(18.).with_max_x(x + w * 0.62),
            &total,
            20. * s,
            TEXT,
        );
        ui.painter().text(
            strip.right_center() - vec2(18., 0.),
            Align2::RIGHT_CENTER,
            flag,
            fit(ui, flag, 15. * s, w * 0.34),
            tint,
        );
        change_detail(ui, strip, "trade value", 100. * change, || {
            format!("{total}. {flag}.")
        });
        let lesson = if game.solution().stopped != Stop::Target {
            "Training stopped early. Treat the prices as estimates."
        } else if change.abs() <= gap {
            "Compare the net change with the gains still available."
        } else {
            "Look at how much each hand gains or gives up."
        };
        let help = format!(
            "{lesson} This trade keeps later play fixed. Best replies could gain {:.4} bb per 100 for the first player and {:.4} for the second. Your Study is unchanged.",
            100. * info.progress.gain[0],
            100. * info.progress.gain[1]
        );
        note(
            ui,
            rect(x + 5., y + 526., w - 10., r.height() - 526.),
            &help,
            16. * s,
            MUTED,
        );
    }
}
