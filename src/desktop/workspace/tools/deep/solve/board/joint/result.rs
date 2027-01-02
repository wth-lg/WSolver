mod compare;
mod gap;
mod history;
pub(super) use history::Trace;
mod path;
mod practice;
use super::*;
use chop_solver::equity::combo_index;
use path::Walk;
use wsolver::{
    postflop::update::METHODS,
    table::turn::{Options, Reading, Solution},
};

pub(super) struct Answer {
    source: Result<BoardStudy, String>,
    explaining: bool,
    comparison: Option<compare::Compare>,
    trace: history::Chart,
    tuning: Tuning,
    walk: Walk,
    drill: Option<practice::Drill>,
    chart: Option<hands::Chart>,
    info: Info,
    turn_sizes: sizes::Menu,
    solution: Arc<Solution>,
    reading: Reading,
}

fn move_name(node: wsolver::table::streets::Node<'_>, m: &wsolver::table::turn::Price) -> String {
    match m.action {
        Move::RaiseTo(t) if node.bets().iter().all(|&v| v == 0) => format!("Bet {} bb", amount(t)),
        _ => title(m.action, (m.add * 2.) as u32),
    }
}
fn rate(x: f64) -> String {
    if x > 0. && x < 0.00005 {
        "<0.01%".into()
    } else if x < 1. && x > 0.99995 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", x * 100.)
    }
}

impl Answer {
    pub(super) fn solve(
        game: Game,
        tuning: Tuning,
        progress: &Trace,
        stop: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let pool = ThreadPoolBuilder::new()
            .num_threads(tuning.workers)
            .build()
            .map_err(|e| e.to_string())?;
        let bytes = tuning
            .bytes()
            .checked_sub(game.reserved)
            .ok_or("Raise the memory limit to keep the previous result.")?;
        let p = Arc::new(
            game.prepared
                .build(bytes, &pool, &stop)?
                .ok_or("Stopped.")?,
        );
        let opts = Options {
            method: METHODS[tuning.index].0,
            rounds: tuning.rounds,
            check_every: if tuning.goal().is_some() { 8 } else { 0 },
            target: tuning.target(game.info.chips.pot),
            bytes,
        };
        let fit = p
            .train(opts, &pool, &stop, |s| {
                progress.record(s, game.info.chips.pot)
            })?
            .ok_or("Stopped.")?;
        let reading = fit.read(0, None, &pool, &stop)?.ok_or("Stopped.")?;
        Ok(Self {
            source: game.source,
            explaining: false,
            comparison: None,
            trace: progress.finish(),
            tuning,
            walk: Walk::new(stop, pool),
            drill: None,
            chart: None,
            info: game.info,
            turn_sizes: game.turn_sizes,
            solution: Arc::new(fit),
            reading,
        })
    }

    pub(super) fn edit(&self) -> Result<Game, String> {
        let menu = self.info.river;
        let turn_sizes = self.turn_sizes;
        let prepared = self.solution.plan().prepare_again(
            turn_sizes.levels(2),
            menu.levels(turn_sizes),
            menu == River::Cached,
        )?;
        let mut source = self.source.clone();
        if let Ok(s) = &mut source {
            s.example = self.info.hand;
        }
        Ok(Game {
            info: self.info.clone(),
            turn_sizes,
            source,
            prepared,
            reserved: self.solution.retained_bytes(),
            receipt: None,
            save: None,
            editor: None,
            turn_edit: None,
            turn_error: None,
        })
    }

    pub(super) fn rounds(&self) -> u32 {
        self.solution.rounds()
    }

    fn browse(&self) -> hands::Chart {
        let r = &self.reading;
        let d = r.decision();
        let node = self.solution.plan().tree().node(d.node).unwrap();
        let who = self.info.seats[node.actor().unwrap()];
        let mut cards = self.info.board.to_vec();
        cards.extend(d.card);
        let actions = node.choices().map(|(a, _)| a).collect();
        let names = r
            .range()
            .unwrap()
            .iter()
            .map(|m| move_name(node, m))
            .collect();
        let mut grid = hands::Range::new(cards, who, actions, names);
        for pair in d.hands.iter().filter(|h| h.reach > 0.) {
            let moves = r.hand(pair.combo).unwrap();
            grid.set(
                pair.combo as usize,
                pair.reach / d.reach,
                moves.iter().map(|m| [m.frequency, m.net]),
            );
        }
        hands::Chart::new(grid, self.info.hand)
    }

    pub(super) fn show(&mut self, ui: &Ui, area: Rect) {
        let top = area.with_max_y(area.top() + (area.height() * 0.32).clamp(142., 192.));
        self.info.top(ui, top, Some(&self.reading));
        let field = area.with_min_y(top.bottom() + 14.);
        panel(ui, field);
        let b = field.shrink(20.);
        let r = &self.reading;
        let [a, z] = self.info.hand;
        let id = combo_index(a, z) as u16;
        let hand = r.hand(id);
        let d = r.decision();
        let node = self.solution.plan().tree().node(d.node).unwrap();
        let hypothetical = d.hand(id).is_some_and(|h| h.reach == 0.);
        let range = r.range().unwrap_or_default();
        let prices = hand.as_deref().unwrap_or(&range);
        let actor = self.info.seats[node.actor().unwrap()];
        let title = format!("{actor} to act    ·    {} bb already paid", r.paid());
        let gap = 100. * self.solution.evaluation().gap() / f64::from(self.info.chips.pot);
        let quality = format!("Local gap {gap:.5}% of pot");
        if let (Some(goal), Some(limit)) =
            (self.tuning.goal(), self.tuning.target(self.info.chips.pot))
        {
            let reached = self.solution.evaluation().gap() <= limit;
            let status = if reached {
                format!("{goal} goal reached")
            } else {
                format!("{goal} goal missed")
            };
            right(
                ui,
                b.right_top() - vec2(268., -11.),
                &status,
                15.,
                if reached { MINT } else { GOLD },
            );
            readout(
                ui,
                rect(b.right() - 441., b.top() - 4., 175., 33.),
                "joint goal",
                || {
                    format!(
                        "{status} after {} of {} rounds.",
                        self.rounds(),
                        self.tuning.rounds
                    )
                },
            );
        }
        heading(ui, b.left_top() + vec2(0., 10.), &title, 18., TEXT);
        if button(
            ui,
            rect(b.right() - 249., b.top() - 5., 249., 35.),
            &quality,
            None,
        ) || key(ui, Key::I)
        {
            self.explaining = true;
            ui.ctx().request_discard("Read both best responses");
        }
        let kind = if hypothetical {
            "What if"
        } else if hand.is_some() {
            "Your hand"
        } else {
            "No hand"
        };
        let mut read = format!("{title}. {quality}. ");
        let x = |frac| b.left() + frac * b.width();
        let start = b.top() + 53.;
        heading(ui, pos2(x(0.014), start), "Play a move", 14., MUTED);
        for (frac, name) in [
            (0.32, kind),
            (0.47, "Range"),
            (0.65, "Net bb"),
            (0.82, "From here bb"),
            (0.985, "Loss bb"),
        ] {
            right(ui, pos2(x(frac), start), name, 14., MUTED);
        }
        let height = ((b.height() - 127.) / prices.len().max(1) as f32).min(65.);
        let mut play = None;
        if prices.is_empty() {
            label(
                ui,
                pos2(x(0.014), start + 50.),
                "No hands reach this choice. Undo a move to try another line.",
                16.,
                GOLD,
            );
        }
        for (i, m) in prices.iter().enumerate() {
            let slot = rect(
                b.left(),
                start + 21. + i as f32 * height,
                b.width(),
                height - 4.,
            );
            let y = slot.center().y;
            let best = m.loss < 1e-8;
            ui.painter().rect_filled(
                slot,
                8,
                if best {
                    rgb(17, 56, 54)
                } else {
                    rgb(15, 23, 34)
                },
            );
            let move_name = move_name(node, m);
            let response = hit(ui, slot, ("play joint", d.node, i));
            response.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Play {move_name}"))
            });
            if response.hovered() || response.has_focus() {
                outline(ui, slot, 8, MINT);
            }
            if response.clicked()
                || key(
                    ui,
                    [
                        Key::Num1,
                        Key::Num2,
                        Key::Num3,
                        Key::Num4,
                        Key::Num5,
                        Key::Num6,
                        Key::Num7,
                    ][i],
                )
            {
                play = Some(node.choices().nth(i).unwrap().1.index());
            }
            let exact = if hand.is_some() {
                rate(m.frequency)
            } else {
                "—".into()
            };
            let overall = range
                .get(i)
                .map_or_else(|| "—".into(), |v| rate(v.frequency));
            heading(
                ui,
                pos2(x(0.014), y),
                format!("{}   {move_name}", i + 1),
                if height < 31. { 14. } else { 16. },
                if best { MINT } else { TEXT },
            );
            let net = format!("{:+.4}", m.net);
            let now = format!("{:+.4}", m.from_here);
            let loss = format!("{:.4}", m.loss);
            for (frac, value) in [
                (0.32, &exact),
                (0.47, &overall),
                (0.65, &net),
                (0.82, &now),
                (0.985, &loss),
            ] {
                right(
                    ui,
                    pos2(x(frac), y),
                    value,
                    if height < 31. { 14. } else { 16. },
                    TEXT,
                );
            }
            read += &format!(
                "{move_name}. {kind} {exact}. Range {overall}. Net {net} bb. From here {now} bb. Loss {loss} bb. "
            );
        }
        let note = if prices.is_empty() {
            ""
        } else if hypothetical {
            "The player never takes this line with these cards. These are hypothetical prices."
        } else if d.node != 0 && hand.is_some() {
            "The example hand belongs to the player to act here. Pick a move or use the number keys to continue."
        } else if hand.is_some() {
            "Net includes earlier payments. From here counts only future chips. Loss compares moves with the same later strategy."
        } else {
            "This hand has no matching opponents. Prices apply to the reached range."
        };
        paragraph(ui, b.with_min_y(b.bottom() - 42.), note, MUTED);
        readout(ui, field, "joint answer", || format!("{read}{note}"));
        if let Some(i) = play {
            self.advance(ui.ctx(), i, d.card);
        }
    }
}
