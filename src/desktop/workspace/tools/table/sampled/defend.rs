//! A dedicated chart with its own frozen profile. No edits to a learner's
//! current Wide ranges game, even while preparing this example.
use super::{super::late, *};
mod check;

#[derive(Default)]
pub struct Defense {
    separate: bool,
    lessons: [Lesson; 2],
}
impl Defense {
    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        self.lessons[usize::from(self.separate)].show(ui, body, gap, &mut self.separate);
    }
}

#[derive(Default)]
struct Lesson {
    screen: Screen<Profile>,
    chart: Option<chart::Panel>,
    open: bool,
    ask: bool,
    check: check::Check,
}

impl Drop for Lesson {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

pub(super) fn method(shared: bool) -> &'static str {
    if shared {
        "Shared suits"
    } else {
        "Separate suits"
    }
}

fn prepare(shared: bool) -> Screen<Profile> {
    Screen::launch(move |stop| {
        let game = Draft::six().game()?;
        let tree = Tree::new(&game, 4096)?;
        let line = vec![
            (0, Action::Fold),
            (1, Action::Fold),
            (2, Action::Fold),
            (3, Action::RaiseTo(5)),
            (4, Action::Fold),
        ];
        let node = tree.replay(&line)?;
        if node.actor() != Some(5)
            || node.bets() != [0, 0, 0, 5, 1, 2]
            || !node
                .choices()
                .map(|(a, _)| a)
                .eq([Action::Fold, Action::Call])
            || game.big_blind != 2
            || game.ante != 0
            || game.stacks != [200; 6]
        {
            return Err("This preset no longer offers the expected big blind call.".into());
        }
        let budget = Options {
            batches: 15,
            batch_size: 32_768,
            ..Options::default()
        };
        let solve = if shared {
            sampled::solve_symmetric
        } else {
            sampled::solve_uniform
        };
        let report = solve(&tree, budget, stop)?.ok_or("Stopped")?;
        Ok(Profile::new(game, tree, report, line, Example::BigBlind))
    })
}

impl Lesson {
    fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, separate: &mut bool) {
        let ui = &mut ui.new_child(
            UiBuilder::new()
                .id_salt(("defend big blind", *separate))
                .max_rect(body),
        );
        let row = body.with_max_y(body.top() + 34.);
        let area = body.with_min_y(row.bottom() + gap);
        if self.screen.running(
            ui,
            row,
            area,
            "Training six seats…",
            "Drawing all twelve hole cards and a common board for each deal",
        ) {
            return;
        }
        if let Screen::Ready(profile) = &self.screen
            && self.check.show(ui, profile, row, area, gap)
        {
            return;
        }
        if self.open
            && let Screen::Ready(profile) = &self.screen
        {
            let chart = self.chart.get_or_insert_with(|| {
                let node = profile
                    .tree
                    .replay(&profile.line)
                    .expect("verified blind decision");
                chart::Panel::new(profile, node.index())
            });
            if std::mem::take(&mut self.ask) {
                chart.ask = true;
            }
            if chart.show(ui, profile, row, area, gap) {
                self.open = false;
                ui.ctx().request_discard("Return to blind lesson");
            }
            return;
        }
        let (left, right) = columns(body, gap);
        situation(ui, left);
        panel(ui, right);
        let pane = right.shrink(28.);
        let h = pane.height().min(472.);
        let r = Rect::from_center_size(pane.center(), vec2(pane.width().min(500.), h));
        let at = |dy| r.min + vec2(0., dy);
        let blurb = "Three players fold. The button raises to 2.5 big blinds. The small blind folds. You've posted 1 bb. Do you call 1.5 more?";
        heading(ui, at(11.), "YOUR DECISION", 13., MINT);
        heading(ui, at(47.), "Defend the big blind", 27., TEXT);
        paragraph(
            ui,
            r.with_min_y(at(76.).y).with_max_y(at(140.).y),
            blurb,
            TEXT,
        );
        let fee = r.with_min_y(at(149.).y).with_max_y(at(218.).y);
        ui.painter().rect_filled(fee, 9, WELL);
        for (i, (name, value)) in [
            ("Call", "1.5 bb"),
            ("Final pot", "5.5 bb"),
            ("Share needed", "27.3%"),
        ]
        .into_iter()
        .enumerate()
        {
            let p = fee.min + vec2(14. + i as f32 * fee.width() / 3., 0.);
            label(ui, p + vec2(0., 19.), name, 14., MUTED);
            heading(
                ui,
                p + vec2(0., 44.),
                value,
                19.,
                if i == 2 { GOLD } else { TEXT },
            );
        }
        let rule = "Your blind is already in the pot. To break even against folding, you need to win back the extra 1.5 bb from the 5.5 bb pot on average.";
        paragraph(
            ui,
            r.with_min_y(at(228.).y).with_max_y(at(290.).y),
            rule,
            MUTED,
        );
        readout(ui, r.with_max_y(at(290.).y), "explain the call", || {
            format!("Defend the big blind. {blurb} {rule} Required pot share 27.3 percent.")
        });
        let tabs = rect(r.left(), at(294.).y, r.width(), 40.);
        ui.painter().rect_filled(tabs, 9, WELL);
        for split in [false, true] {
            let tile = if split {
                tabs.with_min_x(tabs.center().x + 2.)
            } else {
                tabs.with_max_x(tabs.center().x - 2.)
            };
            let name = method(!split);
            let tab = hit(ui, tile, name);
            let color = nav_tab(ui, &tab, name, *separate == split);
            ui.painter().text(
                tile.center() - vec2(0., 1.),
                Align2::CENTER_CENTER,
                name,
                bold(15.),
                color,
            );
            if tab.clicked() && *separate != split {
                *separate = split;
                ui.ctx().request_discard("Switch the blind lesson");
                return;
            }
        }
        let ready = matches!(self.screen, Screen::Ready(_));
        let eligible = !ready || self.chart.as_ref().is_some_and(chart::Panel::can_ask);
        let (message, tint) = match &self.screen {
            Screen::Error(e) => (e.as_str(), GOLD),
            Screen::Ready(_) if !eligible => (
                "Return to the chart and measure more fresh deals to make practice hands available.",
                GOLD,
            ),
            _ if *separate => (
                "Train each pair of cards separately. Similar hands get fewer examples each, so the mix can vary by suit.",
                if ready { MINT } else { MUTED },
            ),
            _ => (
                "Learn one strategy for each of 169 starting hands. All four suited versions of ace-king learn together.",
                if ready { MINT } else { MUTED },
            ),
        };
        let action = r.with_min_y(r.bottom() - 49.);
        let note = r.with_min_y(at(349.).y).with_max_y(action.top() - 6.);
        paragraph(ui, note, message, tint);
        readout(ui, note, "lesson status", || message.into());
        let title = if ready {
            "Return to chart"
        } else {
            "Measure hands"
        };
        let count = 1 + usize::from(ready) + usize::from(eligible);
        let slot = |i: usize| {
            let w = (action.width() + 8.) / count as f32;
            rect(
                action.left() + i as f32 * w,
                action.top(),
                w - 8.,
                action.height(),
            )
        };
        let view = button(ui, slot(0), title, (!eligible).then_some(MINT));
        if ready && button(ui, slot(1), "Check strategy", None) {
            self.check.open();
            ui.ctx().request_discard("Show strategy check");
        }
        let practice = eligible && button(ui, slot(count - 1), "Try a hand", Some(MINT));
        if practice || view {
            self.ask = practice;
            if !ready {
                self.screen = prepare(!*separate);
            }
            self.open = true;
            ui.ctx().request_discard("Open the big blind chart");
        }
    }
}

fn columns(body: Rect, gap: f32) -> (Rect, Rect) {
    let left = body.with_max_x(body.center().x - gap * 0.5);
    (left, body.with_min_x(left.right() + gap))
}

fn situation(ui: &Ui, left: Rect) {
    panel(ui, left);
    let r = left.shrink(25.);
    heading(ui, r.min + vec2(0., 12.), "Six-handed cash", 21., TEXT);
    right(ui, r.right_top() + vec2(0., 12.), "100 bb each", 15., MINT);
    let size = vec2(r.width().min(565.), (r.height() - 158.).min(355.));
    let scene = Rect::from_center_size(r.center() - vec2(0., 33.), size);
    late::big_blind(ui, scene);
    let line = "One raise size   ·   No re-raises   ·   No rake";
    let rule = "All six seats train from a full deck. If you call, the board runs out with no more betting. Each big blind is 2 chips.";
    heading(ui, r.left_bottom() - vec2(0., 89.), line, 15., GOLD);
    paragraph(ui, r.with_min_y(r.bottom() - 65.), rule, MUTED);
    readout(ui, r, "blind table", || {
        format!("Six-handed cash. 100 big blinds each. 4 big blinds in the pot. {line}. {rule}")
    });
}
