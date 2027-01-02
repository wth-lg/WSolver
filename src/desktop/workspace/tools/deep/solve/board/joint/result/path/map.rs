use super::*;
use std::sync::atomic::AtomicBool;
use wsolver::table::turn::{Breakdown, RiverReport};

pub(super) struct Map {
    job: Job<RiverReport>,
    result: Option<Result<RiverReport, String>>,
    stop: Arc<AtomicBool>,
    own: bool,
    metric: usize,
}

impl Drop for Map {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn bet(v: &Breakdown) -> f64 {
    v.mix.iter().skip(1).sum::<f64>().clamp(0., 1.)
}

impl Map {
    pub(super) fn new(ctx: &Context, a: &Answer, node: usize) -> Self {
        let pool = a.walk.pool.clone();
        let solution = a.solution.clone();
        let [c, d] = a.info.hand;
        let example = combo_index(c, d) as u16;
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let job = Job::start(ctx, move || {
            let p = solution.plan();
            let side = p.tree().node(node).unwrap().actor().unwrap();
            let has = p.runouts().chance().hands()[side]
                .iter()
                .any(|h| h.combo == example);
            Ok(solution
                .river_report(node, has.then_some(example), &pool, &quit)?
                .ok_or("Stopped.")?)
        });
        Self {
            job,
            stop,
            result: None,
            own: false,
            metric: 0,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, field: Rect, info: &Info) -> Option<Card> {
        if self.result.is_none() {
            self.result = self.job.poll(ui.ctx());
        }
        let r = match &self.result {
            Some(Ok(r)) => r,
            wait => {
                let msg = match wait {
                    None => "Comparing rivers…",
                    Some(Err(s)) => s.as_str(),
                    _ => unreachable!(),
                };
                paragraph(ui, field.shrink(18.), msg, TEXT);
                readout(ui, field, "river status", || msg.into());
                return None;
            }
        };
        let x = field.left();
        let y = field.top();
        for (i, s) in ["Bet rate", "Net bb", "Card chance"].iter().enumerate() {
            if button(
                ui,
                rect(x + 137. * i as f32, y, 130., 38.),
                s,
                (self.metric == i).then_some(MINT),
            ) {
                self.metric = i;
            }
        }
        if r.hand.is_some() {
            for (i, s) in ["Full range", "Example hand"].iter().enumerate() {
                if button(
                    ui,
                    rect(field.right() - 303. + 155. * i as f32, y, 148., 38.),
                    s,
                    (self.own == (i == 1)).then_some(MINT),
                ) {
                    self.own = i == 1;
                }
            }
        }
        let all = if self.own { r.hand.as_ref()? } else { &r.range };
        let pick = |c| {
            r.cards.iter().find(|row| row.card == c).and_then(|row| {
                if self.own {
                    row.hand.as_ref()
                } else {
                    row.range.as_ref()
                }
            })
        };
        let count = (0..52).filter(|&c| pick(c).is_some()).count();
        let name = info.seats[0];
        let title = format!(
            "{name}   ·   {count} rivers   ·   Bet {}   ·   Net {:+.3} bb",
            rate(bet(all)),
            all.net_bb
        );
        heading(ui, pos2(x, y + 69.), &title, 18., TEXT);
        for (i, c) in info.board.iter().enumerate() {
            card_badge(
                ui,
                rect(field.right() - 293. + 49. * i as f32, y + 56., 44., 25.),
                *c,
            );
        }
        combo(ui, rect(field.right() - 88., y + 47., 88., 43.), info.hand);
        readout(
            ui,
            field.with_min_y(y + 45.).with_max_y(y + 92.),
            "river overview",
            || {
                format!(
                    "{title}. Board {}. Example {}.",
                    card_names(&info.board),
                    card_names(&info.hand)
                )
            },
        );
        let mut hint=if r.hand.is_none(){"No weight for this example. Showing the full range."}else if self.metric==1{"Net includes every payment since preflop. Green cards pay more than the weighted average."}else if self.metric==2{"Cards are weighted by the hands that reached this line, including card removal by earlier folds."}else if self.own{
        "Bet rate includes all bet sizes. Pick a card to inspect its prices."
    }else{"The range includes the two example cards. Choose any other available card to play."}.to_string();
        let mut next = None;
        let grid = field.with_min_y(y + 99.).with_max_y(field.bottom() - 46.);
        let dx = (grid.width() + 6.) / 13.;
        let dy = (grid.height() + 7.) / 4.;
        for i in 0..52u8 {
            let c = (12 - i % 13) * 4 + 3 - i / 13;
            let cell = rect(
                x + dx * f32::from(i % 13),
                grid.top() + dy * f32::from(i / 13),
                dx - 6.,
                dy - 7.,
            );
            let Some(v) = pick(c) else {
                ui.painter().rect_filled(cell, 7, WELL);
                let s = if info.board.contains(&c) {
                    "Board"
                } else if info.hand.contains(&c) {
                    "Hand"
                } else {
                    "—"
                };
                ui.painter()
                    .text(cell.center(), Align2::CENTER_CENTER, s, bold(12.), MUTED);
                continue;
            };
            let chance = v.reach / all.reach;
            let (value, fraction) = match self.metric {
                0 => (rate(bet(v)), bet(v)),
                1 => (
                    format!("{:+.2}", v.net_bb),
                    if v.net_bb > all.net_bb { 1. } else { 0. },
                ),
                _ => (rate(chance), (chance * count as f64 * 0.5).min(1.)),
            };
            let blocked = info.hand.contains(&c);
            let bg = if blocked {
                rgb(49, 47, 49)
            } else {
                rgb(19, 33 + (fraction * 51.) as u8, 47 + (fraction * 33.) as u8)
            };
            ui.painter().rect_filled(cell, 7, bg);
            let cx = cell.center().x;
            let mid = cell.center().y;
            card_badge(ui, rect(cx - 21., mid - 22., 42., 22.), c);
            ui.painter().text(
                pos2(cx, mid + 14.),
                Align2::CENTER_CENTER,
                &value,
                bold(14.),
                if blocked { GOLD } else { TEXT },
            );
            let card = card_names(&[c]);
            let detail = format!(
                "{card}   ·   Bet {}   ·   Net {:+.4} bb   ·   Chance {}",
                rate(bet(v)),
                v.net_bb,
                rate(chance)
            );
            if blocked {
                readout(ui, cell, ("in example", c), || {
                    format!("{detail}. In example hand.")
                });
                if ui.rect_contains_pointer(cell) {
                    hint = format!("{detail}   ·   In example hand");
                }
            } else {
                let item = hit(ui, cell, ("river study", c));
                item.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("Study {detail}"))
                });
                if item.has_focus() || item.hovered() {
                    outline(ui, cell, 7, MINT);
                    hint = detail;
                }
                if item.clicked() {
                    next = Some(c);
                }
            }
        }
        label(ui, pos2(x, field.bottom() - 18.), &hint, 15., TEXT);
        readout(
            ui,
            field.with_min_y(field.bottom() - 40.),
            "river detail",
            || hint.clone(),
        );
        next
    }
}
