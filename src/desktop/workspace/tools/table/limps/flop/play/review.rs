//! Price the decisions the learner actually faced, holding the public line
//! and their hand fixed. Never use the simulated opponents or final board.
use super::super::super::methods::name;
use super::super::solve::ResultView;
use super::{Arc, Practice, Screen, Study, bb, key, verb};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use wsolver::table::sampled::six::flop::{Assessment, Grade, PriceSource};

pub(super) struct Report {
    analysis: Screen<ResultView>,
    from_drill: bool,
    selected: usize,
    hand: [u8; 2],
    streets: Vec<Round>,
}
struct Round {
    study: Arc<Study>,
    board: Vec<u8>,
    moves: Vec<Assessment>,
}
pub(super) fn open(h: &Practice, flop: [u8; 3], from_drill: bool) -> Screen<Report> {
    let hero = h.hero();
    let entered_after = h.entered_after();
    let [a, b] = h.cards(hero).unwrap();
    let id = combo_index(a, b) as u16;
    let records = h
        .review()
        .map(|(study, line)| (Arc::clone(study), line.to_vec()))
        .collect::<Vec<_>>();
    Screen::launch(move |stop| {
        let mut streets = vec![];
        let source = if from_drill {
            PriceSource::Line
        } else {
            PriceSource::Street
        };
        for (street, (study, line)) in records.into_iter().enumerate() {
            let mut moves = vec![];
            let board = [&flop[..], &study.plan().start().community()[3..]].concat();
            let mut n = study.plan().tree().root();
            for (i, (actor, chosen)) in line.into_iter().enumerate() {
                if actor == hero && (street > 0 || i >= entered_after) {
                    moves.push(
                        study
                            .assess(n.index(), id, chosen, source, stop)?
                            .ok_or("Review stopped.")?,
                    );
                }
                n = n.play(actor, chosen)?;
            }
            if !moves.is_empty() {
                streets.push(Round {
                    board,
                    moves,
                    study,
                });
            }
        }
        if streets.is_empty() {
            return Err("Complete the deal before reviewing your moves.".into());
        }
        Ok(Report {
            from_drill,
            analysis: Screen::First,
            selected: 0,
            hand: [a, b],
            streets,
        })
    })
}

pub(super) fn verdict(grade: Grade) -> (&'static str, Color32, &'static str) {
    let weak = |msg| ("No grade", GOLD, msg);
    match grade {
        Grade::SparseTraining => {
            weak("Too little training. We need at least 100 supporting deals for this decision.")
        }
        Grade::MissingPrice => {
            weak("This hand rarely reaches this decision. A sample has no estimate.")
        }
        Grade::Fallback => weak("Some actions used equal chances because training missed them."),
        Grade::SparseSample => {
            weak("Each set needs at least 200 effective deals and an error estimate.")
        }
        Grade::Ahead => (
            "Your move ahead",
            MINT,
            "Both sets favored your move by more than two standard errors each.",
        ),
        Grade::Behind => (
            "Other move ahead",
            GOLD,
            "Both sets favored the alternative by more than two standard errors each.",
        ),
        Grade::Close => (
            "Too close to grade",
            TEXT,
            "The sets need to agree by more than two standard errors each.",
        ),
    }
}

pub(super) fn show_move(m: &Assessment, ui: &Ui, r: Rect, i: usize, method: &str) {
    panel(ui, r);
    let b = r.shrink(21.);
    let pt = |x: f32, y| b.min + vec2(b.width() * x, y);
    let mine = verb(m.chosen);
    let other = verb(m.other);
    let title = format!("{}.  {mine}  vs  {other}", i + 1);
    let (verdict, ink, reason) = verdict(m.grade());
    heading(ui, pt(0., 14.), &title, 18., TEXT);
    let ask = if m.cost == 0 {
        "Free to check".to_owned()
    } else {
        format!("{} bb to call", bb(m.cost))
    };
    let price = format!("Pot {} bb   ·   {ask}", bb(m.pot));
    label(ui, pt(0., 41.), &price, 15., MUTED);
    heading(ui, pt(0., 78.), verdict, 23., ink);
    let mut words = format!("Decision {title}. {price}. {verdict}.");
    let cols = [0.32, 0.54, 0.79, 1.];
    label(ui, pt(0., 119.), "Net bb", 14., MUTED);
    for (name, x) in ["Yours", "Other", "Gap", "± SE"].into_iter().zip(cols) {
        right(ui, pt(x, 119.), name, 14., MUTED);
    }
    for (j, set) in m.sets.iter().enumerate() {
        let y = 152. + j as f32 * 60.;
        let label_set = format!("Set {}", j + 1);
        heading(ui, pt(0., y), &label_set, 15., TEXT);
        let Some(s) = set else {
            label(ui, pt(0.23, y), "No estimate", 15., GOLD);
            words.push_str(&format!(" {label_set}. No estimate."));
            continue;
        };
        let values = [
            format!("{:+.3}", s.chosen / 2.),
            format!("{:+.3}", s.other / 2.),
            format!("{:+.3}", s.gap / 2.),
            s.standard_error
                .map_or_else(|| "—".into(), |se| format!("{:.3}", se / 2.)),
        ];
        for (t, x) in values.iter().zip(cols) {
            right(ui, pt(x, y), t, 15., TEXT);
        }
        let support = format!(
            "{:.0} effective deals{}",
            s.effective,
            if s.fallback {
                "   ·   Used fallback"
            } else {
                ""
            }
        );
        label(ui, pt(0., y + 23.), &support, 14., MUTED);
        words.push_str(&format!(
            " {label_set}. {mine} {}, {other} {}, gap {}, standard error {}. {support}.",
            values[0], values[1], values[2], values[3]
        ));
    }
    let trained = format!(
        "{} training deals for this choice   ·   {method}",
        m.training
    );
    label(ui, pt(0., 267.), &trained, 14., MUTED);
    paragraph(ui, b.with_min_y(pt(0., 302.).y), reason, ink);
    let note = "Gap is yours minus the other move. SE estimates sampling noise. Prices assume everyone checks on later streets.";
    paragraph(ui, b.with_min_y(b.bottom() - 65.), note, MUTED);
    readout(ui, b, ("move review", i), || {
        format!("{words} {trained}. {reason} {note}")
    });
}

impl Report {
    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, left: Rect, right: Rect) -> bool {
        if self.analysis.running(
            ui,
            row,
            left.union(right),
            "Opening street…",
            "Pricing the opening move on the same two samples",
        ) {
            return false;
        }
        match &mut self.analysis {
            Screen::Ready(view) => {
                let flop = self.streets[0].board[..3].try_into().unwrap();
                if view.show(ui, row, left, right, flop) {
                    self.analysis = Screen::First;
                    ui.ctx().request_discard("Resume the original review");
                }
                return false;
            }
            Screen::Error(message) => {
                let area = left.union(right);
                panel(ui, area);
                paragraph(ui, area.shrink(24.), message.as_str(), CORAL);
                readout(ui, area, "street failed", || message.clone());
                if button(
                    ui,
                    row.with_min_x(row.right() - 144.),
                    "Back to review",
                    None,
                ) || key(ui, Key::Escape)
                {
                    self.analysis = Screen::First;
                    ui.ctx().request_discard("Keep the deal");
                }
                return false;
            }
            _ => {}
        }
        let before = self.selected;
        if key(ui, Key::ArrowLeft) {
            self.selected = self.selected.saturating_sub(1);
        }
        if key(ui, Key::ArrowRight) {
            self.selected = (self.selected + 1).min(self.streets.len() - 1);
        }
        heading(ui, row.left_center(), "Your decisions", 18., TEXT);
        let mut x = row.left() + 156.;
        for (i, r) in self.streets.iter().enumerate() {
            let title = ["Flop", "Turn", "River"][r.board.len() - 3];
            if button(
                ui,
                rect(x, row.top(), 83., row.height()),
                title,
                (self.selected == i).then_some(MINT),
            ) {
                self.selected = i;
            }
            x += 89.;
        }
        if self.selected != before {
            ui.ctx().request_discard("Show decisions with this board");
        }
        let r = &self.streets[self.selected];
        let cards = rect(x + 14., row.top(), 227., row.height());
        for (i, &v) in self.hand.iter().chain(&r.board).enumerate() {
            let offset = i as f32 * 30. + if i < 2 { 0. } else { 14. };
            card(
                ui,
                rect(cards.left() + offset, cards.center().y - 18., 26., 36.),
                v,
            );
        }
        let method = name(r.study.rule());
        if !self.from_drill
            && button(
                ui,
                rect(row.right() - 297., row.top(), 149., row.height()),
                ["Study flop", "Study turn", "Study river"][r.board.len() - 3],
                Some(BLUE),
            )
        {
            let study = Arc::clone(&r.study);
            let pair = self.hand;
            self.analysis = Screen::launch(move |stop| ResultView::opening(study, pair, stop));
            ui.ctx().request_discard("Open street analysis");
            return false;
        }
        readout(ui, cards, "decision cards", || {
            format!(
                "Your cards {}. Board {}. {}. Each street uses its own strategy. Do not add the gaps.",
                card_names(&self.hand),
                card_names(&r.board),
                method
            )
        });
        show_move(&r.moves[0], ui, left, 0, method);
        if let Some(second) = r.moves.get(1) {
            show_move(second, ui, right, 1, method);
        } else {
            panel(ui, right);
            let b = right.shrink(23.);
            let title = if r.board.len() == 5 {
                "One board, many hands"
            } else {
                "One choice, many runouts"
            };
            heading(ui, b.min + vec2(0., 17.), title, 22., TEXT);
            let note = "Imagine trying both options on thousands of deals with your two cards and only the board shown here. Each opponent plays their own hand.\n\nNet includes the chips you already paid. A positive gap means your move earned more on average. You can still lose this particular hand.\n\nThe two samples share a strategy. More training can change it. Compare each street separately. Never add the gaps.";
            paragraph(ui, b.with_min_y(b.top() + 60.), note, TEXT);
            readout(ui, b, "how to read a review", || format!("{title}. {note}"));
        }
        button(ui, row.with_min_x(row.right() - 140.), "Back to deal", None) || key(ui, Key::Escape)
    }
}
