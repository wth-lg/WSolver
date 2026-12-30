use super::*;
use wsolver::three::physical::Game;

#[derive(Default)]
pub(super) struct History {
    page: usize,
}
impl History {
    pub fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        g: &Game<Adaptive>,
        history: &[Step],
        data: &RunoutReport,
        filter: Option<&filter::Selection>,
    ) -> bool {
        let l = r.with_max_x(r.left() + r.width() * 0.55);
        let info = r.with_min_x(l.right() + 14.);
        panel(ui, l);
        panel(ui, info);
        let l = l.shrink(21.);
        let x = l.left();
        let y = l.top();
        heading(ui, pos2(x, y + 18.), "How we got here", 24., TEXT);
        let base = g.tree().starting_pot();
        let pot = format!("Starting pot   {} bb", bb(base));
        right(ui, pos2(l.right(), y + 18.), &pot, 15., MUTED);
        let [a, b, c] = std::array::from_fn(|i| bb(g.stacks()[i]));
        let stacks = format!("Stacks   ·   Seat 1   {a}     Seat 2   {b}     Seat 3   {c} bb");
        label(ui, pos2(x, y + 56.), &stacks, 15., MUTED);
        readout(ui, l.with_max_y(y + 74.), "line intro", || {
            format!("How we got here. {pot}. {stacks}")
        });
        let actions = &history[1..];
        let per = ((l.height() - 153.) / 49.).max(1.) as usize;
        let pages = actions.len().div_ceil(per).max(1);
        self.page = self.page.min(pages - 1);
        for (j, step) in actions.iter().skip(per * self.page).take(per).enumerate() {
            let index = per * self.page + j;
            let row = rect(x, y + 86. + 49. * j as f32, l.width(), 43.);
            let mid = row.center().y;
            ui.painter().rect_filled(row, 8, WELL);
            label(ui, pos2(x + 13., mid), index + 1, 14., MUTED);
            if step.board.len() != history[index].board.len() {
                let c = *step.board.last().unwrap();
                let name = if step.board.len() == 4 {
                    "Turn"
                } else {
                    "River"
                };
                card_badge(ui, rect(x + 49., mid - 12., 40., 24.), c);
                heading(ui, pos2(x + 101., mid), name, 16., TEXT);
                readout(ui, row, ("public card", index), || {
                    format!("{name}. {}", card_names(&[c]))
                });
            } else {
                let total = u64::from(base)
                    + g.tree()
                        .node(step.id)
                        .unwrap()
                        .committed()
                        .iter()
                        .map(|&c| u64::from(c))
                        .sum::<u64>();
                let total = format!("{} bb in", total as f64 / 100.);
                heading(ui, pos2(x + 49., mid), &step.label, 16., TEXT);
                right(ui, pos2(row.right() - 13., mid), &total, 14., MUTED);
                readout(ui, row, ("bet", index), || {
                    format!("{}. {}. {total}", index + 1, step.label)
                });
            }
        }
        let bottom = l.bottom() - 40.;
        if pages > 1 {
            let position = format!("Page {} of {pages}", self.page + 1);
            label(ui, pos2(x, bottom + 19.), &position, 14., MUTED);
            readout(
                ui,
                rect(x, bottom, l.width() - 238., 40.),
                "bet page",
                || position.clone(),
            );
            if self.page > 0
                && button(
                    ui,
                    rect(l.right() - 225., bottom, 112., 39.),
                    "Previous",
                    None,
                )
            {
                self.page -= 1;
            }
            if self.page + 1 < pages
                && button(ui, rect(l.right() - 103., bottom, 103., 39.), "Next", None)
            {
                self.page += 1;
            }
        } else {
            label(
                ui,
                pos2(x, bottom + 19.),
                "Amounts include the starting pot before returns.",
                14.,
                MUTED,
            );
        }
        let b = info.shrink(22.);
        let x = b.left();
        let y = b.top();
        heading(ui, pos2(x, y + 18.), "At the last action", 21., TEXT);
        let last = history.last().expect("betting history");
        let pots = g
            .tree()
            .node(last.id)
            .and_then(Node::pots)
            .expect("completed hand");
        let amount = format!("{} bb in pots", pots.total() as f64 / 100.);
        right(ui, pos2(b.right(), y + 18.), &amount, 15., MUTED);
        let cards = data.visible.cards();
        for (i, &v) in cards.iter().enumerate() {
            card(ui, rect(x + i as f32 * 50., y + 41., 43., 60.), v);
        }
        let chance = data.reach.map_or_else(|| "—".into(), frequency);
        let who = filter.map_or_else(|| "All hands".to_string(), |f| f.label());
        heading(ui, pos2(x, y + 124.), &who, 16., GOLD);
        heading(
            ui,
            pos2(x, y + 163.),
            format!("{chance} reach this line"),
            21.,
            MINT,
        );
        let note = match data.reach {
            Some(p) if (0.00001..=0.1).contains(&p) => format!(
                "About 1 in {} deals on this board include these actions. A hand filter limits which deals count.",
                (1. / p).round() as u64
            ),
            _ => "The rate uses deals on this board that match the selected hands.".into(),
        };
        let extra = "Choosing a hand or a later card keeps every player’s strategy fixed.";
        paragraph(ui, rect(x, y + 187., b.width(), 76.), &note, MUTED);
        table::pot_rows(ui, b.with_min_y(y + 270.), &pots);
        paragraph(ui, rect(x, y + 401., b.width(), 57.), extra, TEXT);
        readout(ui, b.with_max_y(y + 259.), "report history", || {
            format!(
                "At the last action. Board {}. {who}. {chance} reach this line. {note} {amount}. {extra}",
                card_names(cards)
            )
        });
        button(
            ui,
            rect(b.right() - 162., b.bottom() - 42., 162., 42.),
            "Back to cards",
            Some(MINT),
        )
    }
}
