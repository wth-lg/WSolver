//! The record stays in cash. Only an explicit request opens the no-rake model.
use super::*;
use history::{Kind, review::preflop::Model};
use wsolver::table::Action;

fn cash(cents: i64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

fn recorded(a: &history::Action) -> String {
    match a.kind {
        Kind::SmallBlind => "Small blind".into(),
        Kind::BigBlind => "Big blind".into(),
        Kind::Bet => "Bet".into(),
        Kind::Raise { to } => format!("Raise to {}", cash(to)),
        Kind::Call => "Call".into(),
        Kind::Check => "Check".into(),
        Kind::Fold => "Fold".into(),
        Kind::Return => "Uncalled return".into(),
    }
}

pub(super) fn receipt(
    ui: &mut Ui,
    r: Rect,
    hand: &Hand,
    index: usize,
    duplicate: bool,
    busy: bool,
) -> Option<Panel> {
    let actions = &hand.streets[0].actions;
    let a = &actions[index];
    let ui = &mut ui.new_child(
        UiBuilder::new()
            .id_salt("preflop receipt")
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    ui.shrink_clip_rect(r);
    let mut open = None;
    ScrollArea::vertical().show(ui, |ui| {
        ui.label(RichText::new("Preflop receipt").font(bold(18.)));
        ui.colored_label(
            MUTED,
            format!(
                "Blinds {} / {}   ·   No ante   ·   Button {}",
                cash(hand.small_blind),
                cash(hand.big_blind),
                hand.button
            ),
        );
        ui.add_space(14.);
        ui.strong("Before this action");
        let mut behind = 0;
        for p in &hand.players {
            let paid: i64 = actions[..index]
                .iter()
                .filter(|b| b.seat == p.seat)
                .map(|b| b.amount)
                .sum();
            if p.seat == a.seat {
                behind = p.stack - paid;
            }
            let mine = Some(p.seat) == hand.hero;
            let name = if mine { "You" } else { &p.name };
            let post = actions[..index.min(2)].iter().find(|b| b.seat == p.seat);
            let blind = post.map_or(String::new(), |b| {
                format!("  ·  {} {}", recorded(b), cash(b.amount))
            });
            ui.add_space(8.);
            ui.add(
                Label::new(
                    RichText::new(format!("Seat {}{blind}  ·  {name}", p.seat)).color(if mine {
                        MINT
                    } else {
                        TEXT
                    }),
                )
                .truncate(),
            );
            ui.colored_label(
                MUTED,
                format!(
                    "Paid {}    ·    {} behind",
                    cash(paid),
                    cash(p.stack - paid)
                ),
            );
        }
        ui.add_space(10.);
        ui.separator();
        ui.add_space(8.);
        let who = if hand.hero == Some(a.seat) {
            "You".into()
        } else {
            format!("Seat {}", a.seat)
        };
        let all_in = if a.all_in { "  ·  All-in" } else { "" };
        ui.label(
            RichText::new(format!("{who}    ·    {}{all_in}", recorded(a)))
                .font(bold(17.))
                .color(MINT),
        );
        ui.add_space(6.);
        Grid::new("cash record").spacing([42., 10.]).show(ui, |ui| {
            let mut row = |what, value| {
                ui.colored_label(MUTED, what);
                ui.label(cash(value));
                ui.end_row();
            };
            row("Pot before", a.pot_before);
            if let Some(price) = a.to_call {
                row("To call", price);
            }
            row(
                if a.amount < 0 { "Returned" } else { "Paid now" },
                a.amount.abs(),
            );
            row("Pot after", a.pot_after);
            row("Left behind", behind - a.amount);
        });
        ui.add_space(15.);
        let help = if duplicate {
            "This hand ID appears more than once. Import a single copy to model it."
        } else if hand.players.len() != 2 {
            "This hand started multiway. The preflop model needs exactly two seats."
        } else if hand.hero.is_none() {
            "No hole cards dealt to you in this record."
        } else if hand.hero != Some(a.seat) || a.to_call.is_none() {
            "Use Step forward to find your action. Next skips to a postflop decision if available."
        } else if busy {
            "Wait for Review to finish."
        } else {
            let (_, b) = ui.allocate_space(vec2(ui.available_width(), 38.));
            if button(ui, b, "Preflop model", Some(MINT))
                && !repeating(ui)
                && ui.input(|i| i.raw.dropped_files.is_empty())
                && let Some(cards) = hero_cards(hand)
            {
                open = Some(Panel::new(hand, index, cards));
                ui.ctx().request_discard("Inspect preflop assumptions");
            }
            "Inspect the choices and ranges before sampling. No grade or change to Study."
        };
        ui.add_space(5.);
        ui.colored_label(MUTED, help);
    });
    open
}

pub(super) struct Panel {
    model: Result<Arc<Model>, &'static str>,
    cards: [u8; 2],
    seats: [u8; 2],
    line: String,
}

impl Panel {
    fn new(hand: &Hand, index: usize, cards: [u8; 2]) -> Self {
        let line = hand.streets[0].actions[2..index]
            .iter()
            .map(|a| format!("Seat {} {}", a.seat, recorded(a)))
            .collect::<Vec<_>>()
            .join("   /   ");
        Self {
            model: Model::new(hand, index).map(Arc::new),
            cards,
            seats: [hand.players[0].seat, hand.players[1].seat],
            line,
        }
    }

    pub fn close_requested(&mut self, ctx: &Context) -> bool {
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        let modal = Modal::new(Id::unique("review preflop model"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx,|ui| {
                ui.set_width(810.);
                ui.spacing_mut().item_spacing.y=7.;
                let back = ui.horizontal(|ui| {
                    ui.heading("Preflop model");
                    ui.colored_label(MINT,format!("You hold {}",card_names(&self.cards)));
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui| {
                        let (_, b) = ui.allocate_space(vec2(150.,34.));
                        button(ui,b,"Back to Review",None) && !repeating(ui)
                    }).inner
                }).inner;
                match &self.model {
                    Err(reason) => { ui.colored_label(GOLD,*reason); }
                    Ok(model) => {
                        let current = model.tree.node(model.node).unwrap();
                        let actor = current.actor().unwrap();
                        let g = &model.game;
                        ui.label(format!("Blinds {} / {}   ·   No ante   ·   {}",
                            cash(g.small_blind.into()), cash(g.big_blind.into()),
                            if self.line.is_empty() {"First to act"} else {&self.line}));
                        let targets = g.raises.iter().map(|m|m.to.first().map_or("shove only".into(),|&to|cash(to.into()))).collect::<Vec<_>>().join("   /   ");
                        ui.colored_label(MUTED,format!("Limps allowed. Up to three raises to {targets}. All-ins included where legal."));
                        ui.label("After preflop both sides check to showdown. No rake. Only the recorded sizes through your action enter the menu. Unspecified sizes use 3× the last price for the first two raises.");
                        for (i,&seat) in self.seats.iter().enumerate() {
                            let role = if i==g.button {"Button / SB"} else {"BB"};
                            ui.label(format!("Seat {seat}   ·   {role}   ·   Start {}   ·   Paid {}   ·   {}", cash(g.stacks[i].into()),cash(current.bets()[i].into()), if i==actor {"You"} else {"Opponent"}));
                        }
                        ui.separator();
                        ui.strong("Choices in this model");
                        for (action,child) in current.choices() {
                            let pay = child.bets()[actor]-current.bets()[actor];
                            let played = if action==model.recorded {"   ·   Recorded"} else {""};
                            ui.label(format!("{}   ·   Pay {}{played}",name(action),cash(pay.into())));
                            if action == model.recorded && child.live_mask().count_ones()==1 && let Ok(end)=child.settle(&[0;2]) {
                                let returned = end.uncalled.map_or(0,|(_,v)|i64::from(v));
                                let pot = child.bets().iter().copied().map(i64::from).sum::<i64>()-returned;
                                ui.colored_label(MUTED,format!("Fold ends play. {} returned. Pot {}. Your net −{}.",cash(returned), cash(pot),cash(-end.net[actor])));
                            }
                        }
                    }
                }
                back
            });
        modal.inner || modal.should_close()
    }
}

fn name(action: Action) -> String {
    match action {
        Action::RaiseTo(to) => format!("Raise to {}", cash(to.into())),
        Action::Call => "Call".into(),
        Action::Fold => "Fold".into(),
        Action::Check => "Check".into(),
    }
}
