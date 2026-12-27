//! Prepare a Study setup on the grading worker. The offer lives only as long as its grade.
use super::*;
use crate::desktop::model::{
    Limits,
    menus::{Menus, Sizes},
};
use history::{
    analysis::{ActionValue, Analysis, Grade},
    review::Position,
};
use wsolver::{Spot, navigation::Tree};

pub(super) struct Offer {
    transfer: Result<(Setup, Focus), String>,
    confirm: bool,
}

impl Offer {
    pub fn new(analysis: &Analysis) -> Option<Self> {
        let Grade::Graded { actions, .. } = &analysis.grade else {
            return None;
        };
        Some(Self {
            transfer: translate(analysis, actions),
            confirm: false,
        })
    }

    pub fn show(&mut self, ui: &Ui, area: Rect, busy: bool) -> Option<(Setup, Focus)> {
        let link = rect(area.right() - 122., area.top() - 1., 122., 32.);
        if busy {
            right(ui, link.right_center(), "Study busy", 14., GOLD);
            return None;
        }
        let title = if self.transfer.is_ok() {
            "Open in Study"
        } else {
            "Study unavailable"
        };
        self.confirm |= button(ui, link, title, None);
        if !self.confirm {
            return None;
        }
        let modal = Modal::new(Id::unique("review in study"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ui.ctx(), |ui| self.prompt(ui));
        self.confirm = !modal.should_close() && modal.inner.is_none();
        modal.inner
    }

    fn prompt(&self, ui: &mut Ui) -> Option<(Setup, Focus)> {
        let (_, r) = ui.allocate_space(vec2(452., 232.));
        let title = r.min + vec2(0., 13.);
        let y = r.bottom() - 38.;
        let (setup, focus) = match &self.transfer {
            Err(reason) => {
                heading(ui, title, "Study unavailable", 22., GOLD);
                paragraph(
                    ui,
                    r.with_min_y(r.top() + 48.).with_max_y(y - 12.),
                    reason,
                    TEXT,
                );
                if button(ui, rect(r.right() - 112., y, 112., 38.), "Close", None) {
                    ui.close();
                }
                return None;
            }
            Ok(transfer) => transfer,
        };
        heading(ui, title, "Replace the current Study?", 22., TEXT);
        let summary = format!(
            "{}   ·   {} bb starting pot   ·   {} bb behind",
            setup.board, setup.pot, setup.stack
        );
        fit(
            ui,
            rect(r.left(), r.top() + 38., r.width(), 24.),
            &summary,
            14.,
            MINT,
        );
        paragraph(
            ui,
            r.with_min_y(r.top() + 76.),
            "Run a fresh local solve with both starting ranges and no rake. Study opens just before your move with your exact cards selected.\n\nUnsaved Study edits will be lost. Use Save spot in Study to keep the new setup or solution.",
            MUTED,
        );
        if button(ui, rect(r.right() - 266., y, 106., 38.), "Cancel", None) {
            ui.close();
        }
        button(
            ui,
            rect(r.right() - 148., y, 148., 38.),
            "Replace Study",
            Some(MINT),
        )
        .then(|| (setup.clone(), *focus))
    }
}

const UNSUPPORTED: &str = "Study can’t reproduce this decision with the same prices and settings.";

fn translate(analysis: &Analysis, actions: &[ActionValue]) -> Result<(Setup, Focus), String> {
    let d = &analysis.decision;
    let spot: Spot = serde_json::from_value(analysis.spot.clone()).map_err(|_| UNSUPPORTED)?;
    let lines = d.study_lines().ok_or(UNSUPPORTED)?;
    if !(3..=5).contains(&d.board.len())
        || spot.pot != d.pot_start_bb as f32
        || spot.stack != d.stack_start_bb as f32
        || spot.lines != lines
        || spot.board != d.board.join(" ")
        || spot.allin_threshold != 1.
        || spot.flop_ip.is_some()
        || spot.turn_ip.is_some()
        || spot.river_ip.is_some()
        || !spot.locks.is_empty()
        || spot.root_values
        || analysis.rake_bb != 0.
        || spot.storage != chop_solver::cells::Storage::F32
    {
        return Err(UNSUPPORTED.into());
    }
    let source = Tree::new(spot)?;
    let s = source.spot();
    let seconds = s.max_seconds.ok_or(UNSUPPORTED)?;
    if seconds.fract() != 0. {
        return Err(UNSUPPORTED.into());
    }
    let first = d.board.len() - 3;
    let setup = Setup {
        board: s.board.clone(),
        pot: chips(s.pot),
        stack: chips(s.stack),
        oop: s.oop_range.clone(),
        ip: s.ip_range.clone(),
        bets: "50".into(),
        menus: Some(Box::new(menus(&source, first)?)),
        line: lines.last().ok_or(UNSUPPORTED)?.clone(),
        threads: s.threads.to_string(),
        target: s.target_exploitability.to_string(),
        limits: Limits {
            max_iterations: s.max_iterations,
            max_seconds: seconds as u32,
            max_memory_mb: s.max_memory_mb.try_into().map_err(|_| UNSUPPORTED)?,
            isomorphism: s.isomorphism,
            ..Default::default()
        },
    };
    let study = setup.tree()?;
    if source.decisions().len() != study.decisions().len()
        || !source
            .decisions()
            .iter()
            .zip(study.decisions())
            .all(|(a, b)| {
                a.player == b.player
                    && a.line == b.line
                    && a.choices.len() == b.choices.len()
                    && a.choices
                        .iter()
                        .zip(&b.choices)
                        .all(|(x, y)| x.key == y.key && x.action == y.action && x.next == y.next)
            })
    {
        return Err(UNSUPPORTED.into());
    }
    let node = study.decision(&setup.line)?;
    if node.player != usize::from(analysis.decision.hero == Position::Ip)
        || !node
            .choices
            .iter()
            .map(|c| (c.action.kind, c.action.amount))
            .eq(actions.iter().map(|a| (a.kind, a.to_bb)))
    {
        return Err("The acting seat or action prices differ from the grade.".into());
    }
    let [a, b] = &d.hero_cards;
    let focus = Focus::Review {
        player: node.player,
        cards: [parse_card(a)?, parse_card(b)?],
    };
    Ok((setup, focus))
}

fn menus(source: &Tree, first: usize) -> Result<Menus, String> {
    let s = source.spot();
    let mut menus = Menus::new(first, "50");
    menus.threshold = 100;
    menus.cap = s.raise_cap;
    for (i, menu) in [s.flop.as_ref(), s.turn.as_ref(), Some(&s.river)]
        .into_iter()
        .enumerate()
        .skip(first)
    {
        let menu = menu.ok_or(UNSUPPORTED)?;
        if menu.bet != [50.]
            || menu.bet_geometric
            || menu.donk.is_some()
            || !menu.raise_x.is_empty()
        {
            return Err(UNSUPPORTED.into());
        }
        if i > first {
            if menu.allin
                || !menu.raise.is_empty()
                || !menu.bet_chips.is_empty()
                || !menu.raise_chips.is_empty()
            {
                return Err(UNSUPPORTED.into());
            }
            continue;
        }
        if menu.raise != [50.] || menu.bet_chips.len() > 1 {
            return Err(UNSUPPORTED.into());
        }
        let mut sizes = Sizes {
            bets: "50".into(),
            raises: "50%".into(),
            allin: menu.allin,
        };
        // A recorded half-pot bet already has a column. Omit that copy
        // only if the native tree below still agrees on every branch.
        if let [bet] = menu.bet_chips.as_slice()
            && source.decisions()[0].choices.len() > 2 + usize::from(menu.allin)
        {
            sizes.bets.push_str(&format!(", {bet}bb"));
        }
        for raise in &menu.raise_chips {
            sizes.raises.push_str(&format!(", {raise}bb"));
        }
        menus.streets[i] = Some([sizes.clone(), sizes]);
    }
    Ok(menus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_before_the_fold_with_one_half_pot_bet() {
        let records = history::replay(EXAMPLES);
        let mut analysis = example().analyze(&records).unwrap();
        let (setup, _) = Offer::new(&analysis).unwrap().transfer.unwrap();
        assert_eq!(setup.line, ["check", "bet:9"]);
        let tree = setup.tree().unwrap();
        assert_eq!(tree.decision(&["check"]).unwrap().choices.len(), 2);
        let node = tree.decision(&setup.line).unwrap();
        assert_eq!(node.player, 0);
        assert!(node.choice("raise:27").is_ok());

        // This extra raise changes the graded action columns.
        analysis.spot["river"]["raise_chips"] = serde_json::json!([22]);
        assert!(Offer::new(&analysis).unwrap().transfer.is_err());
    }
}
