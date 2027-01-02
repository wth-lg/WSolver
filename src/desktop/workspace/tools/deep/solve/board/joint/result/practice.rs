use super::*;
use chop_solver::equity::combo_cards;

pub(super) struct Drill {
    info: Info,
    group: Option<drill::Group>,
    ids: Vec<u16>,
    picks: Vec<usize>,
    index: usize,
    set: u32,
}

impl Drill {
    pub(super) fn new(
        info: &Info,
        r: &Reading,
        set: u32,
        group: Option<drill::Group>,
    ) -> Option<Self> {
        Some(Self {
            info: info.clone(),
            ids: r
                .decision()
                .practice_matching(set, |id| group.as_ref().is_none_or(|g| g.includes(id)))
                .ok()?,
            group,
            picks: Vec::new(),
            index: 0,
            set,
        })
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        r: &Reading,
        s: &Solution,
    ) -> bool {
        let n = self.ids.len();
        let total = self.index == n;
        let title = if total {
            "Practice results".into()
        } else {
            format!("Hand {} of {n}", self.index + 1)
        };
        heading(ui, head.left_center(), &title, 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 160.),
            "Back to prices",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let node = s.plan().tree().node(r.decision().node).unwrap();
        let actor = self.info.seats[node.actor().unwrap()];
        let quality = 100. * s.evaluation().gap() / f64::from(self.info.chips.pot);
        let group = self
            .group
            .as_ref()
            .map(|g| format!("{}   ·   ", g.name()))
            .unwrap_or_default();
        let state = format!("{group}{actor}   ·   Local gap {quality:.4}%");
        right(ui, head.right_center() - vec2(180., 0.), &state, 15., MUTED);
        readout(ui, head, "practice actor", || format!("{title}. {state}."));
        if total {
            panel(ui, area);
            let b = area.shrink(24.);
            let mut loss = 0.;
            let mut note = String::new();
            heading(ui, b.left_top() + vec2(0., 11.), "Your moves", 19., TEXT);
            right(ui, b.right_top() + vec2(0., 11.), "Loss in bb", 15., MUTED);
            for (i, (&h, &a)) in self.ids.iter().zip(&self.picks).enumerate() {
                let q = r.hand(h).unwrap()[a];
                let y = b.top() + 60. + 46. * i as f32;
                let cards = combo_cards(h as usize);
                combo(ui, rect(b.left(), y - 17., 79., 34.), cards);
                let action = move_name(node, &q);
                let price = format!("{:.4}", q.loss);
                label(ui, pos2(b.left() + 112., y), &action, 16., TEXT);
                right(
                    ui,
                    pos2(b.right(), y),
                    &price,
                    17.,
                    if q.loss < 1e-8 { MINT } else { TEXT },
                );
                note += &format!("{}. {action}. Loss {price} bb. ", card_names(&cards));
                loss += q.loss;
            }
            let mean = format!(
                "Mean loss on these {n} hands    ·    {:.4} bb per decision",
                loss / n as f64
            );
            heading(ui, b.left_bottom() - vec2(0., 86.), &mean, 17., TEXT);
            readout(ui, b, "practice scores", || format!("{note}{mean}"));
            let y = b.bottom() - 46.;
            if button(ui, rect(b.left(), y, 164., 43.), "Try again", None) || key(ui, Key::R) {
                self.picks.clear();
                self.index = 0;
                ui.ctx().request_discard("Try the same hands again");
            } else if button(
                ui,
                rect(b.left() + 175., y, 183., 43.),
                "New set",
                Some(MINT),
            ) || key(ui, Key::N)
            {
                if let Some(d) =
                    Self::new(&self.info, r, self.set.wrapping_add(1), self.group.clone())
                {
                    *self = d;
                }
                ui.ctx().request_discard("Choose the next hands");
            }
            return false;
        }
        let id = self.ids[self.index];
        self.info.hand = combo_cards(id as usize);
        let top = area.with_max_y(area.top() + (area.height() * 0.32).clamp(142., 192.));
        self.info.top(ui, top, Some(r));
        let field = area.with_min_y(top.bottom() + 14.);
        panel(ui, field);
        let b = field.shrink(20.);
        let options = r.hand(id).unwrap();
        let mut message = String::new();
        let chosen = self.picks.get(self.index).copied();
        let h = ((b.height() - 93.) / options.len() as f32).min(64.);
        for (i, m) in options.iter().enumerate() {
            let y = b.top() + 54. + h * i as f32;
            let slot = rect(b.left(), y, b.width(), h - 4.);
            let name = move_name(node, m);
            if chosen.is_none() {
                if button(ui, slot, &format!("{}   {name}", i + 1), None)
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
                    self.picks.push(i);
                    ui.ctx().request_discard("Reveal the move prices");
                    return false;
                }
            } else {
                let selected = chosen == Some(i);
                let row = if selected {
                    format!("Your move    ·    {name}")
                } else {
                    name
                };
                let line = format!(
                    "{}    ·    From here {:+.4} bb    ·    Loss {:.4} bb",
                    rate(m.frequency),
                    m.from_here,
                    m.loss
                );
                ui.painter()
                    .rect_filled(slot, 8, if selected { rgb(17, 55, 56) } else { WELL });
                heading(
                    ui,
                    slot.left_center() + vec2(13., 0.),
                    &row,
                    15.,
                    if selected { MINT } else { TEXT },
                );
                right(ui, slot.right_center() - vec2(13., 0.), &line, 15., TEXT);
                message += &format!("{row}. {line}. ");
            }
        }
        let prompt = if let Some(i) = chosen {
            let next = if self.index + 1 == n {
                "See results"
            } else {
                "Next hand"
            };
            if button(
                ui,
                rect(b.right() - 160., b.top() - 4., 160., 38.),
                next,
                Some(MINT),
            ) || key(ui, Key::N)
            {
                self.index += 1;
                ui.ctx().request_discard("Continue practice");
            }
            let m = options[i];
            if m.loss < 1e-8 {
                "Highest value with this strategy".into()
            } else {
                format!("Another move gains {:.4} bb here", m.loss)
            }
        } else {
            format!("{actor} to act")
        };
        heading(ui, b.left_top() + vec2(0., 14.), &prompt, 18., TEXT);
        let help = if self.picks.len() > self.index {
            "The percentage is how often the strategy plays that move. Loss assumes the same later play."
        } else {
            "Choose a move or press its number. You’ll see frequencies and values after you answer."
        };
        label(ui, b.left_bottom() - vec2(0., 13.), help, 14., MUTED);
        readout(ui, field, "practice item", || {
            format!("{prompt}. {message}{help}")
        });
        false
    }
}
