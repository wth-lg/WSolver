//! A frozen alternative per seat. Separate intervals for training, fitting,
//! scoring and the chart mean that no estimate is used to choose its own plan.
mod hands;
use super::*;
use wsolver::table::sampled::evaluate::{Evaluation, Options, Seat};

const NAMES: [(&str, &str); 6] = [
    ("UTG", "Under the gun"),
    ("HJ", "Hijack"),
    ("CO", "Cutoff"),
    ("BTN", "Button"),
    ("SB", "Small blind"),
    ("BB", "Big blind"),
];

#[derive(Default)]
pub(super) struct Check {
    screen: Screen<Evaluation>,
    open: bool,
    selected: Option<usize>,
    focus: bool,
    hands: Option<hands::Hands>,
}

impl Drop for Check {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Check {
    pub(super) fn open(&mut self) {
        self.open = true;
        self.focus = true;
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        profile: &Profile,
        row: Rect,
        area: Rect,
        gap: f32,
    ) -> bool {
        if !self.open {
            return false;
        }
        if let Some(hands) = &mut self.hands
            && let Screen::Ready(test) = &self.screen
        {
            if hands.show(ui, row, area, gap, profile, test) {
                self.hands = None;
                self.focus = true;
                ui.ctx().request_discard("Close hand comparison");
            }
            return true;
        }
        let title = format!(
            "Defend BB   /   Check strategy    ·    {}",
            method(profile.report.shares_suits())
        );
        if matches!(self.screen, Screen::First) {
            let report = profile.report.clone();
            let tree = profile.tree.clone();
            self.screen = Screen::launch(move |stop| {
                let options = Options {
                    fit: 131_072,
                    test: 262_144,
                    ..Default::default()
                };
                let test = report
                    .evaluate_by_class(&tree, options, stop)?
                    .ok_or("Stopped")?;
                if !test.seats.as_ref().is_some_and(|s| {
                    s.len() == NAMES.len() && s.iter().all(|s| s.change.standard_error.is_some())
                }) {
                    return Err("Too few deals to compare the two strategies.".into());
                }
                Ok(test)
            });
        }
        let back = chart::key(ui, Key::Escape);
        if self.screen.running(
            ui,
            row,
            area,
            &title,
            "Trying a different strategy for one player at a time",
        ) {
            if back {
                self.screen.stop();
            }
            return true;
        }
        heading(ui, row.left_center(), title, 17., TEXT);
        if button(
            ui,
            row.with_min_x(row.right() - 158.),
            "Back to lesson",
            None,
        ) || back
        {
            self.open = false;
            ui.ctx().request_discard("Return to lesson");
            return true;
        }
        match &self.screen {
            Screen::Error(error) => {
                panel(ui, area);
                label(ui, area.min + vec2(22., 35.), error, 15., GOLD);
                if button(
                    ui,
                    rect(area.left() + 22., area.top() + 62., 160., 40.),
                    "Try again",
                    Some(MINT),
                ) {
                    self.screen = Screen::First;
                    ui.ctx().request_discard("Retry check");
                }
            }
            Screen::Ready(test) => {
                let seats = test.seats.as_ref().unwrap();
                let list = area.with_max_x(area.left() + (area.width() - gap) * 0.57);
                let detail = area.with_min_x(list.right() + gap);
                let selected = self.selected.get_or_insert(5);
                let focus = std::mem::take(&mut self.focus);
                table(ui, list, seats, selected, focus);
                let inspect = rect(row.right() - 327., row.top(), 158., row.height());
                if button(ui, inspect, "Compare hands", Some(MINT)) {
                    self.hands = Some(hands::Hands::new(profile, test, *selected));
                    ui.ctx().request_discard("Inspect decisions");
                }
                explain(
                    ui,
                    detail,
                    *selected,
                    &seats[*selected],
                    [
                        profile.report.accepted,
                        test.fit.accepted,
                        test.test.accepted,
                    ],
                );
            }
            _ => {}
        }
        true
    }
}

fn tone(s: &Seat) -> (&'static str, Color32) {
    let noise = 2. * s.change.standard_error.unwrap();
    if s.change.ticks > noise {
        ("New plan earned more", MINT)
    } else if s.change.ticks < -noise {
        ("Trained plan earned more", GOLD)
    } else {
        ("Too close to tell", TEXT)
    }
}

fn table(ui: &mut Ui, r: Rect, seats: &[Seat], selected: &mut usize, focus: bool) {
    panel(ui, r);
    let r = r.shrink(20.);
    heading(
        ui,
        r.min + vec2(0., 12.),
        "Can a player do better?",
        21.,
        TEXT,
    );
    let intro = "Net big blinds per deal, including the blinds. Only the player in that row changes strategy. Everyone else keeps playing as trained.";
    paragraph(
        ui,
        rect(r.left(), r.top() + 36., r.width(), 62.),
        intro,
        MUTED,
    );
    readout(ui, r.with_max_y(r.top() + 89.), "strategy check", || {
        format!("Can a player do better? {intro}")
    });
    let at = |i: usize, y: f32| pos2(r.left() + [0.02, 0.33, 0.55, 0.77, 0.975][i] * r.width(), y);
    let y = r.top() + 108.;
    label(ui, at(0, y), "Seat", 14., MUTED);
    for (i, name) in ["Trained", "New plan", "Change", "Paired SE"]
        .into_iter()
        .enumerate()
    {
        right(ui, at(i + 1, y), name, 14., MUTED);
    }
    let old = *selected;
    if chart::key(ui, Key::ArrowDown) {
        *selected = (old + 1) % seats.len();
    }
    if chart::key(ui, Key::ArrowUp) {
        *selected = (old + seats.len() - 1) % seats.len();
    }
    let step = ((r.height() - 172.) / seats.len() as f32).min(76.);
    for (i, s) in seats.iter().enumerate() {
        let tile = rect(r.left(), y + 19. + i as f32 * step, r.width(), step - 5.);
        let res = hit(ui, tile, ("challenge seat", i));
        if res.clicked() {
            *selected = i;
            res.request_focus();
            ui.ctx().request_discard("Selected seat");
        }
        let current = i == *selected;
        if current && (focus || old != *selected) && res.enabled() {
            res.request_focus();
        }
        if res.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    res.id,
                    EventFilter {
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
        }
        let fill = if current {
            rgb(29, 68, 72)
        } else if res.hovered() {
            rgb(43, 56, 76)
        } else {
            WELL
        };
        ui.painter().rect_filled(tile, 7, fill);
        if current || res.has_focus() {
            outline(ui, tile, 7, if res.has_focus() { TEXT } else { MINT });
        }
        let y = tile.center().y;
        let (short, long) = NAMES[i];
        heading(ui, at(0, y), short, 15., if current { MINT } else { TEXT });
        let values = [
            format!("{:+.4}", s.baseline.ticks / 2.),
            format!("{:+.4}", s.deviation.ticks / 2.),
            format!("{:+.4}", s.change.ticks / 2.),
            format!("{:.4}", s.change.standard_error.unwrap() / 2.),
        ];
        for (j, value) in values.iter().enumerate() {
            right(
                ui,
                at(1 + j, y),
                value,
                16.,
                [TEXT, TEXT, tone(s).1, MUTED][j],
            );
        }
        let [base, new, change, error] = values;
        let spoken = format!(
            "{short} {long}. Trained {base}, new plan {new}, change {change} bb, paired standard error {error} bb."
        );
        res.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, res.enabled(), current, spoken.clone())
        });
    }
    label(
        ui,
        pos2(r.left(), y + 19. + step * 6. + 17.),
        "Select a seat with the mouse or the Up and Down keys.",
        14.,
        MUTED,
    );
}

fn explain(ui: &mut Ui, r: Rect, i: usize, s: &Seat, counts: [u32; 3]) {
    panel(ui, r);
    let r = r.shrink(22.);
    let p = |y| r.min + vec2(0., y);
    let (short, name) = NAMES[i];
    let (answer, tint) = tone(s);
    heading(ui, p(10.), format!("{short}   /   {name}"), 16., TEXT);
    let value = format!("{:+.4} bb", s.change.ticks / 2.);
    heading(ui, p(57.), &value, 33., tint);
    heading(ui, p(96.), answer, 19., TEXT);
    let why = "This change covers all deals at this seat, including folds. It does not tell you how to play one hand or prove the strategy is optimal.";
    let [train, fit, test] = counts.map(|n| format!("{},{:03}", n / 1000, n % 1000));
    let how = format!(
        "The original strategy trained on {train} deals. The new plan chose one move per starting hand at each decision using {fit} more. Both played the same {test} test deals."
    );
    let se = "Paired SE is the standard error of the change. Within two errors we call it close. This covers test luck only. New training or a different plan can change the result.";
    let section =
        |y, h, text, color| paragraph(ui, rect(r.left(), p(y).y, r.width(), h), text, color);
    section(121., 81., why, MUTED);
    ui.painter()
        .hline(r.x_range(), p(206.).y, Stroke::new(1., LINE));
    heading(ui, p(233.), "How the check works", 16., MINT);
    section(255., 93., &how, TEXT);
    section(350., 96., se, MUTED);
    readout(ui, r, "read comparison", || {
        format!("{name}. {value}. {answer}. {why} {how} {se}")
    });
}
