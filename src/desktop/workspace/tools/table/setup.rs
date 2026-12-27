use super::{
    play::Study,
    prizes::{Payouts, Settings},
};
use crate::desktop::{fields, paint::*};
use eframe::egui::*;
use std::sync::atomic::AtomicBool;
use wsolver::table::{Game, MAX_SEATS, Menu, Tree, deals, train};

#[derive(Clone)]
struct Player {
    stack: String,
    range: String,
}

#[derive(Clone)]
pub(super) struct Draft {
    pub preset: Option<usize>,
    seats: Vec<Player>,
    button: String,
    small: String,
    big: String,
    ante: String,
    limps: bool,
    raises: String,
    rounds: String,
    target: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self::preset(0)
    }
}

fn number(value: &str, name: &str) -> Result<u32, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("Use whole chips for {name}."))
}

fn menu(level: &str) -> Result<Menu, String> {
    let mut m = Menu::default();
    for token in level.split(',').map(str::trim) {
        if token.eq_ignore_ascii_case("all") && !m.all_in {
            m.all_in = true;
        } else {
            m.to.push(
                token
                    .parse()
                    .map_err(|_| "Use raise totals or all, with / between raises.")?,
            );
        }
    }
    Ok(m)
}

impl Draft {
    pub fn preset(i: usize) -> Self {
        let three = i == 1;
        let mut seats = vec![
            Player {
                stack: if three { "5" } else { "10" }.into(),
                range: "AcAh,7c2d".into(),
            },
            Player {
                stack: "10".into(),
                range: if three { "KcKs,8h3h:0.5" } else { "KcKs" }.into(),
            },
        ];
        if three {
            seats.push(Player {
                stack: "15".into(),
                range: "QdQs,7s4s".into(),
            });
        }
        if i == 2 {
            seats = ["6h6c", "7c2d", "AsKd"]
                .map(|hand| Player {
                    stack: "10".into(),
                    range: hand.into(),
                })
                .into();
        }
        Self {
            preset: Some(i),
            seats,
            button: "1".into(),
            small: "1".into(),
            big: "2".into(),
            ante: "0".into(),
            limps: three,
            raises: if three { "all / all" } else { "all" }.into(),
            rounds: if i == 0 { "20000" } else { "2000" }.into(),
            target: if i == 2 { "0.000000001" } else { "0.001" }.into(),
        }
    }

    pub fn too_long(&self) -> bool {
        self.seats
            .iter()
            .any(|p| p.range.len() > 16 * 1024 || p.stack.len() > 512)
            || [
                &self.button,
                &self.small,
                &self.big,
                &self.ante,
                &self.raises,
                &self.rounds,
                &self.target,
            ]
            .iter()
            .any(|x| x.len() > 512)
    }

    pub fn solve(self, payouts: Option<&str>, cancel: &AtomicBool) -> Result<Study, String> {
        let game = Game {
            stacks: self
                .seats
                .iter()
                .map(|p| number(&p.stack, "each stack"))
                .collect::<Result<_, _>>()?,
            button: self
                .button
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|v| v.checked_sub(1))
                .ok_or("Choose a button seat from 1 to the seat count.")?,
            small_blind: number(&self.small, "the small blind")?,
            big_blind: number(&self.big, "the big blind")?,
            ante: number(&self.ante, "the ante")?,
            allow_limps: self.limps,
            raises: if self.raises.trim().is_empty() {
                vec![]
            } else {
                self.raises.split('/').map(menu).collect::<Result<_, _>>()?
            },
        };
        let rounds = self
            .rounds
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=100_000).contains(n))
            .ok_or("Use 1 to 100000 rounds.")?;
        let target = self
            .target
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.)
            .ok_or("Enter a finite, nonnegative mean gain target.")?;
        let settings = Settings {
            rounds,
            target,
            payouts: payouts
                .map(|p| Payouts::parse(p, self.seats.len()))
                .transpose()?,
        };
        let tree = Tree::new(&game, 32_768)?;
        // Even one live deal requires a forward pass and three hand scans per seat.
        if tree.node_count() > 1
            && 4 * tree.node_count() as u64 * self.seats.len() as u64 * u64::from(rounds)
                > 500_000_000
        {
            return Err("Too much work even for one deal. Reduce rounds or raises.".into());
        }
        let ranges: Vec<_> = self.seats.iter().map(|p| p.range.as_str()).collect();
        let table = deals::exact(&ranges, train::Options::default().threads, cancel)
            .map_err(|e| e.to_string())?
            .ok_or("Stopped")?;
        let (report, baseline) = settings.solve(&tree, &table, cancel)?;
        Study::new(game, tree, report, &ranges, &table, settings, baseline)
    }

    pub fn edit(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        error: Option<&str>,
        payouts: &mut Payouts,
    ) -> (bool, bool) {
        let left = body.with_max_x(body.center().x - gap / 2.);
        let right_panel = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_panel);
        let a = left.shrink(16.);
        let b = right_panel.shrink(16.);
        let x = a.left();
        let top = a.top();
        let mut changed = false;
        heading(
            ui,
            pos2(x, top + 16.),
            format_args!("{} seats", self.seats.len()),
            19.,
            TEXT,
        );
        for (add, name, offset) in [(false, "Remove seat", 212.), (true, "Add seat", 100.)] {
            if (if add {
                self.seats.len() < MAX_SEATS
            } else {
                self.seats.len() > 2
            }) && button(ui, rect(a.right() - offset, top, 100., 31.), name, None)
            {
                if add {
                    let hand = ["QdQs", "JcJh", "TdTh", "9s9d", "8d8s", "6d6s", "5c5d"]
                        [self.seats.len() - 2];
                    self.seats.push(Player {
                        stack: "10".into(),
                        range: hand.into(),
                    });
                } else {
                    self.seats.pop();
                }
                changed = true;
            }
        }
        for (off, name) in [
            (0., "Seat"),
            (50., "Stack (chips)"),
            (148., "Hands before the deal"),
        ] {
            label(ui, pos2(x + off, top + 53.), name, 14., MUTED);
        }
        let footer = if payouts.enabled { 116. } else { 56. };
        let step = ((a.height() - 68. - footer) / 9.).min(46.);
        for (i, player) in self.seats.iter_mut().enumerate() {
            let y = top + 68. + i as f32 * step;
            heading(ui, pos2(x + 8., y + 15.), i + 1, 15., TEXT);
            let ui = &mut ui.new_child(UiBuilder::new().id_salt(("table seat", i)).max_rect(rect(
                x,
                y,
                a.width(),
                30.,
            )));
            changed |= fields::input(
                ui,
                rect(x + 50., y, 88., 30.),
                "Stack",
                &mut player.stack,
                false,
            );
            changed |= fields::input(
                ui,
                rect(x + 148., y, a.width() - 148., 30.),
                "Range",
                &mut player.range,
                false,
            );
        }
        if payouts.enabled {
            let y = a.bottom() - footer;
            label(
                ui,
                pos2(x, y + 13.),
                "Prizes by place   ·   Highest first, unpaid places default to 0",
                14.,
                MUTED,
            );
            changed |= fields::input(
                ui,
                rect(x, y + 26., a.width(), 31.),
                "Prizes",
                &mut payouts.text,
                false,
            );
            paragraph(
                ui,
                a.with_min_y(y + 66.),
                "ICM assumes equal skill. Chip share is the chance of first place. Players out together rank by starting stack. Tied stacks share prizes.",
                MUTED,
            );
        } else {
            paragraph(
                ui,
                a.with_min_y(a.bottom() - 47.),
                "Stacks include blinds and ante. Start with one distinct hand per seat, like AcAh against KcKs. Add weights with AcAh,7c2d:0.5.",
                MUTED,
            );
        }

        let x = b.left();
        heading(ui, pos2(x, top + 15.), "Blinds & betting", 19., TEXT);
        let w = (b.width() - 24.) / 4.;
        let mut field = |dx: f32, dy: f32, width: f32, name: &str, value: &mut String| {
            label(ui, pos2(x + dx, top + dy - 13.), name, 14., MUTED);
            changed |= fields::input(ui, rect(x + dx, top + dy, width, 31.), name, value, false);
        };
        for (i, (name, value)) in [
            ("Button seat", &mut self.button),
            ("Small blind", &mut self.small),
            ("Big blind", &mut self.big),
            ("Ante each", &mut self.ante),
        ]
        .into_iter()
        .enumerate()
        {
            field((w + 8.) * i as f32, 61., w, name, value);
        }
        field(
            0.,
            127.,
            b.width(),
            "Raise to  ·  total chips excluding ante",
            &mut self.raises,
        );
        field(0., 258., 2. * w + 8., "Max rounds", &mut self.rounds);
        field(
            2. * w + 16.,
            258.,
            2. * w + 8.,
            if payouts.enabled {
                "Mean gain target (prizes)"
            } else {
                "Mean gain target (chips)"
            },
            &mut self.target,
        );
        if button(
            ui,
            rect(b.right() - 113., top + 97., 113., 26.),
            if self.limps { "Limps on" } else { "Limps off" },
            self.limps.then_some(BLUE),
        ) {
            self.limps = !self.limps;
            changed = true;
        }
        paragraph(
            ui,
            b.with_min_y(top + 167.),
            "Try 4,6 / all to open to 4 or 6, then allow a shove. Use up to 4 sizes plus all per raise, up to 8 raises. Leave blank for no raises. Illegal sizes drop out. Calls remain at the cap.",
            MUTED,
        );
        paragraph(
            ui,
            b.with_min_y(top + 303.),
            "Up to 32,768 nodes, 65,536 heads-up pairs or 20M boards for 3–9 seats. Training limits · 4 workers, 128 MiB, 500M work units. To fit, reduce hands, raises or rounds.",
            MUTED,
        );
        if let Some(message) = error {
            paragraph(
                ui,
                rect(x, b.bottom() - 104., b.width(), 56.),
                message,
                CORAL,
            );
        }
        (
            changed,
            button(ui, b.with_min_y(b.bottom() - 39.), "Run study", Some(MINT)),
        )
    }
}
