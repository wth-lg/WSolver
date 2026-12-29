//! Change the evidence displayed after a decision without drawing new cards.
use super::*;

pub(super) struct View {
    shared: bool,
    exact: bool,
}

impl View {
    pub(super) fn new(shared: bool) -> Self {
        Self {
            shared,
            exact: !shared,
        }
    }

    fn select(&mut self, ui: &Ui, r: Rect, n: usize) {
        let tabs = rect(r.right() - 226., r.top() - 7., 226., 35.);
        ui.painter().rect_filled(tabs, 8, WELL);
        for (i, (name, keycode)) in [
            (format!("All {n}   G"), Key::G),
            ("My cards   E".into(), Key::E),
        ]
        .into_iter()
        .enumerate()
        {
            let t = rect(
                tabs.left() + i as f32 * 106.,
                tabs.top(),
                if i == 0 { 104. } else { 120. },
                tabs.height(),
            );
            let tab=hit(ui,t,("price basis",i)).on_hover_text(if i==0{
                "Use all equivalent combinations. Each deal contributes once, weighted by how often the line occurs."
            }else{
                "Use just the deals with your cards. Fewer observations can change the estimated lead."
            });
            let color = nav_tab(ui, &tab, &name, self.exact == (i == 1));
            ui.painter().text(
                t.center() - vec2(0., 1.),
                Align2::CENTER_CENTER,
                name,
                bold(14.),
                color,
            );
            if (tab.clicked() || key(ui, keycode)) && self.exact != (i == 1) {
                self.exact = i == 1;
                ui.ctx().request_discard("Change the price basis");
            }
        }
    }
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        chart: &Chart,
        h: &Combo,
        choice: usize,
        unit: f64,
    ) {
        let exact = h.row.supported_price().expect("hand drawn from calls");
        let group = self.shared.then(|| chart.class_call(h.class)).flatten();
        let (q, scope) = if let Some(all) = group {
            let n = chart.classes[h.class].combos;
            self.select(ui, r, n);
            if self.exact {
                (exact, "Your exact cards".to_owned())
            } else {
                (
                    all,
                    format!("All {n} {} combinations", model::class(h.class)),
                )
            }
        } else {
            (exact, "Your exact cards".to_owned())
        };
        let delta = q.difference(1, 0).expect("both actions measured");
        let d = delta.ticks / unit;
        let se = delta.standard_error.expect("supported sample") / unit;
        let close = d.abs() <= 2. * se;
        let reversed = self.exact
            && !close
            && group.and_then(|v| v.difference(1, 0)).is_some_and(|g| {
                d * g.ticks < 0. && g.ticks.abs() > 2. * g.standard_error.unwrap()
            });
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
        heading(
            ui,
            at(51.),
            title,
            24.,
            if close || reversed { GOLD } else { MINT },
        );
        label(ui, at(91.), "Action", 14., MUTED);
        let x = r.right() - 122.;
        right(ui, pos2(x, at(91.).y), "Trained mix", 14., MUTED);
        right(ui, r.right_top() + vec2(-10., 91.), "Net bb", 14., MUTED);
        let mut speech = format!("{pick}. {scope}. {title}.");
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
        let reason = if reversed {
            "The smaller sample gives the opposite lead. Press G for the estimate across all equivalent cards."
        } else if close {
            "The gap is within two standard errors. This sample gives no clear preference."
        } else {
            "The gap exceeds two standard errors in this sample. It can change with further training."
        };
        paragraph(
            ui,
            r.with_min_y(at(256.).y).with_max_y(at(309.).y),
            reason,
            if close || reversed { GOLD } else { TEXT },
        );
        let why = format!(
            "{scope}   ·   {:.1} effective deals. Net includes your blind. SE covers sampling error with a fixed strategy.",
            q.effective_samples
        );
        paragraph(
            ui,
            r.with_min_y(at(313.).y).with_max_y(r.bottom() - 62.),
            &why,
            MUTED,
        );
        readout(ui, r.with_max_y(r.bottom() - 60.), "answer", || {
            format!("{speech} {line}. {error}. {reason} {why}")
        });
    }
}
