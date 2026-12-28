//! Follow compiled branches. Only exact actions survive a return to the size fields.
use super::super::model::Storage;
use super::*;
use wsolver::postflop::{Action, Layout, NodeKind};

const SEATS: [&str; 2] = ["OOP", "IP"];

#[derive(Default)]
pub(super) struct Preview {
    path: Vec<Action>,
    layout: Option<Result<Box<Layout>, String>>,
    focus: bool,
}

impl Preview {
    pub(super) fn is_open(&self) -> bool {
        self.layout.is_some()
    }

    pub(super) fn close(&mut self) {
        self.layout = None;
        self.focus = true;
    }

    pub(super) fn entry(&mut self, ui: &mut Ui, r: Rect, draft: &Setup) {
        if self.link(ui, r, "Preview line") {
            self.layout = Some(if draft.limits.storage == Storage::I16 {
                Err("Line preview needs Standard · f32 in Solve settings. With Reduced · i16, use the opening amounts in Bet sizes.".into())
            } else {
                draft
                    .study_tree()
                    .and_then(|t| Layout::new(t.spot().clone()))
                    .map(Box::new)
            });
            self.focus = true;
        }
    }

    fn link(&mut self, ui: &mut Ui, r: Rect, name: &str) -> bool {
        if std::mem::take(&mut self.focus) {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(name)));
        }
        button(ui, r, name, None)
            && !ui.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            key: Key::Enter | Key::Space,
                            repeat: true,
                            pressed: true,
                            ..
                        }
                    )
                })
            })
    }

    pub(super) fn draw(&mut self, ui: &mut Ui, r: Rect, draft: &Setup) -> bool {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 16.), "Betting line", 23., TEXT);
        label(
            ui,
            pos2(x + 160., y + 16.),
            "No estimate of how often hands reach this line.",
            14.,
            MUTED,
        );
        if self.link(ui, rect(r.right() - 144., y, 144., 32.), "Back to sizes") {
            return true;
        }
        match self.layout.as_ref().unwrap() {
            Err(error) => {
                let area = r.with_min_y(y + 60.);
                paragraph(ui, area, error, CORAL);
                readout(ui, area, "preview error", || error.clone());
            }
            Ok(layout) => {
                let menus = draft.menus.as_ref().unwrap();
                walk(ui, r, layout, menus, &mut self.path);
            }
        }
        false
    }
}

fn name(a: Action) -> String {
    let verb = match a.kind {
        Kind::Check => return "Check".into(),
        Kind::Fold => return "Fold".into(),
        Kind::Raise => "Raise",
        Kind::Call => "Call",
        Kind::Bet => "Bet",
        Kind::AllIn => "All-in",
    };
    format!("{verb} to {}", display_chips(a.amount))
}

#[derive(Default)]
struct Position {
    index: usize,
    street: usize,
    step: usize,
    paid: [f32; 2],
    committed: [f32; 2],
    history: [String; 3],
}

impl Position {
    // A compiled amount replaces the seat's street total. Only the difference
    // goes into the pot. Chance resets those totals but keeps all payments.
    fn follow(layout: &Layout, path: &[Action]) -> Self {
        let mut pos = Self {
            street: layout.board().len() - 3,
            ..Self::default()
        };
        loop {
            match &layout.nodes()[pos.index].kind {
                NodeKind::Chance { child, .. } => {
                    pos.street += 1;
                    pos.committed = [0.; 2];
                    pos.index = *child;
                }
                NodeKind::Decision {
                    player, actions, ..
                } => {
                    let Some(branch) = actions
                        .iter()
                        .find(|b| Some(&b.action) == path.get(pos.step))
                    else {
                        break;
                    };
                    let a = branch.action;
                    let p = *player;
                    pos.paid[p] += a.amount - pos.committed[p];
                    pos.committed[p] = a.amount;
                    let line = &mut pos.history[pos.street];
                    if !line.is_empty() {
                        line.push_str(" · ");
                    }
                    let text = if a.kind == Kind::Call {
                        "Call".into()
                    } else {
                        study_action(&a, 0).0
                    };
                    line.push_str(&format!("{} {text}", SEATS[p]));
                    pos.step += 1;
                    pos.index = branch.child;
                }
                NodeKind::Fold { total, .. } | NodeKind::Showdown { total } => {
                    pos.paid = *total;
                    break;
                }
            }
        }
        pos
    }
}

fn walk(ui: &mut Ui, r: Rect, layout: &Layout, menus: &Menus, path: &mut Vec<Action>) {
    let x = r.left();
    let y = r.top();
    let spot = layout.tree().spot();
    let pot = |paid: [f32; 2]| display_chips(spot.pot + paid[0] + paid[1]);
    let left = |paid: f32| display_chips((spot.stack - paid).max(0.));
    let first = layout.board().len() - 3;
    let Position {
        index,
        street,
        step,
        paid,
        committed,
        history,
    } = Position::follow(layout, path);
    let node = &layout.nodes()[index].kind;
    let line = |dy: f32, text: &str, color| {
        label(ui, pos2(x, y + dy), text, 14., color);
        readout(
            ui,
            rect(x, y + dy - 10., r.width(), 20.),
            ("line", dy as i32),
            || text.to_owned(),
        );
    };
    let start = format!(
        "Start    {} bb in the pot   ·   {} bb per player   ·   All amounts in big blinds (bb)",
        display_chips(spot.pot),
        display_chips(spot.stack)
    );
    line(52., &start, MUTED);
    for i in first..=street {
        if !history[i].is_empty() {
            line(
                74. + (i - first) as f32 * 21.,
                &format!("{}    {}", STREETS[i], history[i]),
                TEXT,
            );
        }
    }
    ui.painter()
        .hline(r.x_range(), y + 132., Stroke::new(1., LINE));
    let amounts = format!(
        "Pot {}   ·   OOP left {}   ·   IP left {}",
        pot(paid),
        left(paid[0]),
        left(paid[1])
    );
    right(ui, pos2(r.right(), y + 160.), &amounts, 15., TEXT);
    let title = match node {
        NodeKind::Decision { player, .. } => {
            format!("{}   ·   {} to act", STREETS[street], SEATS[*player])
        }
        NodeKind::Fold { folder, .. } => format!("{} folds   ·   Hand over", SEATS[*folder]),
        NodeKind::Showdown { .. } if path[..step].iter().any(|a| a.kind == Kind::AllIn) => {
            if history[street].is_empty() {
                "All-in   ·   Deal to showdown"
            } else {
                "All-in   ·   Showdown"
            }
            .into()
        }
        NodeKind::Showdown { .. } => "Showdown".into(),
        NodeKind::Chance { .. } => unreachable!(),
    };
    heading(ui, pos2(x, y + 160.), &title, 20., MINT);
    readout(ui, rect(x, y + 142., r.width(), 34.), "position", || {
        format!("{title}. {amounts} in big blinds. Amounts only, no strategy or range reach.")
    });
    if let Some(missing) = path.get(step) {
        line(
            449.,
            &format!(
                "{} is no longer available. Showing the last matching step.",
                name(*missing)
            ),
            GOLD,
        );
    } else if matches!(node, NodeKind::Decision { .. }) {
        line(
            449.,
            "“To” is your total on this street. “Add now” is the extra amount you pay.",
            MUTED,
        );
    }
    if let NodeKind::Decision {
        player, actions, ..
    } = node
    {
        let p = *player;
        let sizes = &menus.streets[street].as_ref().unwrap()[p];
        let (kind, list, passive) = if actions[0].action.kind == Kind::Check {
            ("Bets", &sizes.bets, 1)
        } else {
            ("Raises", &sizes.raises, 2)
        };
        let requested = list.trim().split_terminator(',').count() + usize::from(sizes.allin);
        let offered = actions.len() - passive;
        let shove = if sizes.allin { "on" } else { "off" };
        line(
            193.,
            &format!(
                "{kind} requested {requested}   ·   Available {offered}      Add shove {shove}   ·   Sizes convert at {}% of chips left",
                menus.threshold
            ),
            if offered < requested { GOLD } else { MUTED },
        );
        for (offset, title) in [
            (0., "Choose an action"),
            (256., "Add now"),
            (414., "Pot after"),
            (572., if p == 0 { "OOP left" } else { "IP left" }),
        ] {
            heading(ui, pos2(x + offset, y + 226.), title, 14., MUTED);
        }
        for (i, branch) in actions.iter().enumerate() {
            let a = branch.action;
            let add = a.amount - committed[p];
            let mut after = paid;
            after[p] += add;
            let values = [display_chips(add), pot(after), left(after[p])];
            let row = rect(x, y + 243. + i as f32 * 38., 208., 32.);
            let title = name(a);
            let response = keyed_button(
                ui,
                row,
                &title,
                None,
                ("choice", index, i, a.amount.to_bits()),
            );
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!(
                        "{} {title}, add now {}, pot after {}, left {} bb",
                        SEATS[p], values[0], values[1], values[2]
                    ),
                )
            });
            for (j, value) in values.iter().enumerate() {
                heading(
                    ui,
                    pos2(x + 256. + 158. * j as f32, row.center().y),
                    value,
                    16.,
                    TEXT,
                );
            }
            if response.clicked() {
                path.truncate(step);
                path.push(a);
            }
        }
    } else {
        line(
            203.,
            &format!(
                "Paid since the start   ·   OOP {} bb   ·   IP {} bb",
                display_chips(paid[0]),
                display_chips(paid[1])
            ),
            TEXT,
        );
        line(
            449.,
            if matches!(node, NodeKind::Fold { .. }) {
                "Pot includes the uncalled amount before payout."
            } else {
                "No more betting. Step back to try another action or return to the sizes to edit them."
            },
            MUTED,
        );
    }
    if step > 0 && button(ui, rect(x, y + 474., 128., 32.), "Step back", None) {
        path.truncate(step - 1);
    }
    if !path.is_empty() && button(ui, rect(x + 142., y + 474., 128., 32.), "Start over", None) {
        path.clear();
    }
}
