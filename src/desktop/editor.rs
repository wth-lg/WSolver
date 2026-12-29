use super::{fields::Weights, model::Setup, paint::*, range::RangeEditor};
use chop_solver::cards::{Card, card_name, parse_board};
use eframe::egui::*;
use std::hash::{BuildHasher, RandomState};

pub enum Editor {
    Board(Vec<Card>),
    Range(Box<RangeEditor>),
    Weights(Box<Weights>),
}

impl Editor {
    pub fn board(setup: &Setup) -> Self {
        Self::Board(
            parse_board(&setup.board)
                .ok()
                .filter(|cards| cards.len() <= 5)
                .unwrap_or_default(),
        )
    }

    pub fn show(&mut self, ctx: &Context, setup: &mut Setup) -> bool {
        let close = ctx.input(|i| i.key_pressed(Key::Escape));
        let frame = Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1., LINE))
            .corner_radius(18)
            .inner_margin(24);
        let modal = Modal::new(Id::unique("setup editor"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ctx, |ui| {
                let size = if matches!(self, Self::Weights(_)) {
                    (ctx.content_rect().size() - vec2(128., 120.)).min(vec2(1000., 670.))
                } else {
                    vec2(806., 588.)
                };
                let (_, r) = ui.allocate_space(size);
                let valid = match self {
                    Self::Board(cards) => board(ui, r, cards),
                    Self::Range(range) => range.show(ui, r),
                    Self::Weights(weights) => weights.show(ui, r),
                };
                let y = r.bottom() - 38.;
                ui.painter()
                    .hline(r.x_range(), y - 17., Stroke::new(1., LINE));
                let clear = || button(ui, rect(r.left(), y, 105., 38.), "Clear", None);
                match self {
                    Self::Board(cards) if clear() => cards.clear(),
                    Self::Range(range) if clear() => range.clear(),
                    _ => {}
                }
                if button(ui, rect(r.right() - 234., y, 104., 38.), "Cancel", None) {
                    return true;
                }
                let apply = rect(r.right() - 118., y, 118., 38.);
                if !valid {
                    ui.painter().text(
                        apply.center(),
                        Align2::CENTER_CENTER,
                        "Apply",
                        bold(14.),
                        MUTED,
                    );
                } else if button(ui, apply, "Apply", Some(MINT)) {
                    match self {
                        Self::Range(range) => range.apply(setup),
                        Self::Weights(weights) => weights.apply(setup),
                        Self::Board(cards) => {
                            if parse_board(&setup.board).as_ref() != Ok(cards) {
                                setup.board = cards
                                    .iter()
                                    .copied()
                                    .map(card_name)
                                    .collect::<Vec<_>>()
                                    .join(" ");
                            }
                        }
                    }
                    return true;
                }
                false
            });
        let closed = close || modal.inner || modal.should_close();
        if closed && let Self::Weights(weights) = self {
            weights.close(ctx);
        }
        closed
    }
}

pub(super) fn unused(cards: &[Card]) -> impl Iterator<Item = Card> + use<> {
    let key = RandomState::new();
    let mut available: Vec<_> = (0..52).filter(|c| !cards.contains(c)).collect();
    available.sort_by_cached_key(|c| key.hash_one(c));
    available.into_iter()
}

pub(super) fn deal(cards: &mut Vec<Card>) {
    let available = unused(cards);
    if cards.len() == 5 {
        cards.pop();
    }
    let count = 3_usize.saturating_sub(cards.len()).max(1);
    cards.extend(available.take(count));
}

fn board(ui: &Ui, r: Rect, cards: &mut Vec<Card>) -> bool {
    let x = r.left();
    let y = r.top();
    let p = ui.painter();
    heading(ui, pos2(x, y + 15.), "Choose board", 24., TEXT);
    label(
        ui,
        pos2(x, y + 45.),
        "Pick cards in deal order. Click a card on the board to remove it.",
        15.,
        MUTED,
    );
    right(
        ui,
        pos2(r.right(), y + 16.),
        format!("{} of 5 cards", cards.len()),
        15.,
        MINT,
    );

    let mut remove = None;
    for i in 0usize..5 {
        let offset = i as f32 * 67. + i.saturating_sub(2) as f32 * 22.;
        let slot = rect(x + offset, y + 74., 58., 79.);
        if let Some(&c) = cards.get(i) {
            let res = hit(ui, slot, ("board card", i));
            card(ui, slot, c);
            if res.hovered() {
                outline(ui, slot.expand(2.), 8, CORAL);
                res.clone()
                    .on_hover_text(format!("Remove {}", card_name(c)));
            }
            if res.clicked() {
                remove = Some(i);
            }
        } else {
            p.rect_filled(slot, 7, WELL);
            outline(ui, slot, 7, if i == cards.len() { MINT } else { LINE });
            p.text(
                slot.center(),
                Align2::CENTER_CENTER,
                i + 1,
                bold(20.),
                MUTED,
            );
        }
        if i >= 2 {
            let caption = match i {
                2 => "Flop",
                3 => "Turn",
                _ => "River",
            };
            let mid = if i == 2 { x + 96. } else { slot.center().x };
            p.text(
                pos2(mid, y + 173.),
                Align2::CENTER_CENTER,
                caption,
                bold(13.),
                MUTED,
            );
        }
    }
    if let Some(i) = remove {
        cards.remove(i);
    }
    let action = match cards.len() {
        0 => "Deal random flop",
        1 | 2 => "Complete flop",
        3 => "Deal random turn",
        4 => "Deal random river",
        _ => "Replace river",
    };
    if button(ui, rect(r.right() - 181., y + 79., 181., 38.), action, None) {
        deal(cards);
    }
    right(
        ui,
        pos2(r.right(), y + 141.),
        "Draw from the unused cards",
        14.,
        MUTED,
    );
    p.hline(r.x_range(), y + 199., Stroke::new(1., LINE));
    for row in 0..4 {
        for col in 0..13 {
            let c = (12 - col) * 4 + (3 - row);
            let tile = rect(x + col as f32 * 62.5, y + 219. + row as f32 * 76., 56., 67.);
            card(ui, tile, c);
            if let Some(index) = cards.iter().position(|&v| v == c) {
                p.rect_filled(tile, 7, Color32::from_black_alpha(150));
                outline(ui, tile, 7, MINT);
                let badge = tile.right_top() + vec2(-8., 8.);
                p.circle_filled(badge, 10., MINT);
                p.text(badge, Align2::CENTER_CENTER, index + 1, bold(12.), INK);
            } else if cards.len() < 5 {
                let res = hit(ui, tile, ("deck", c));
                if res.hovered() {
                    outline(ui, tile.expand(2.), 8, MINT);
                }
                if res.clicked() {
                    cards.push(c);
                }
            }
        }
    }
    if cards.len() < 3 {
        label(
            ui,
            pos2(x + 122., y + 569.),
            "Choose at least three cards.",
            14.,
            GOLD,
        );
    } else if cards.len() == 5 {
        label(
            ui,
            pos2(x + 122., y + 569.),
            "Board full. Remove a card to pick another.",
            14.,
            MUTED,
        );
    }
    cards.len() >= 3
}
