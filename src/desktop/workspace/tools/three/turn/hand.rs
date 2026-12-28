//! Compare one move for the actor, conditional on the current public line.
use super::super::report::{frequency, number};
use super::{
    Nav,
    data::Holding,
    repeating,
    view::{move_name, note},
};
use crate::desktop::paint::*;
use chop_solver::cards::card_name;
use eframe::egui::*;
use wsolver::three::Prices;

pub(super) fn signed(n: f64) -> String {
    if n > 0. {
        format!("+{}", number(n))
    } else {
        number(n)
    }
}

pub(super) fn summary(ui: &Ui, r: Rect, prices: Option<&Prices>, error: Option<&str>) {
    let Some(p) = prices else {
        note(
            ui,
            r,
            error.unwrap_or("No prices available for this hand."),
            GOLD,
        );
        return;
    };
    let best = p.actions.iter().position(|a| a.net == p.best).unwrap();
    let name = move_name(p.actions[best].action);
    let other = p
        .actions
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != best)
        .map(|(_, a)| a)
        .max_by(|a, b| a.net.total_cmp(&b.net));
    let msg = match other {
        Some(a) if a.net == p.best => {
            format!("Tied for best   ·   {name} and {}", move_name(a.action))
        }
        Some(a) if number(a.net) == number(p.best) => format!(
            "Near tie   ·   {name} leads by {} bb",
            number(p.best - a.net)
        ),
        Some(a) => format!(
            "{name} leads {} by {} bb",
            move_name(a.action),
            number(p.best - a.net)
        ),
        None => format!("Only move   ·   {name}"),
    };
    heading(ui, r.min + vec2(0., 10.), &msg, 18., MINT);
    readout(ui, r.with_max_y(r.top() + 24.), "best here", || msg.clone());
    note(
        ui,
        r.with_min_y(r.top() + 30.),
        "Later play stays fixed. Seat gain compares whole strategies. Choose a move to follow the full range.",
        MUTED,
    );
}

pub(super) fn picker(
    ui: &mut Ui,
    area: Rect,
    hands: &[Holding],
    selected: usize,
    first: bool,
) -> Option<Nav> {
    panel(ui, area);
    let r = area.shrink(16.);
    heading(ui, r.min + vec2(0., 16.), "Hands on this line", 17., TEXT);
    if button(
        ui,
        rect(r.right() - 125., r.top(), 125., 32.),
        "Close detail",
        None,
    ) && !repeating(ui)
    {
        return Some(Nav::Hand(None));
    }
    let list = r.with_min_y(r.top() + 44.);
    let mut child = ui.new_child(UiBuilder::new().id_salt("reached hands").max_rect(list));
    child.shrink_clip_rect(list);
    let mut nav = None;
    ScrollArea::vertical().show(&mut child, |ui| {
        for (i, h) in hands.iter().enumerate() {
            let (_, cell) = ui.allocate_space(vec2(list.width() - 12., 39.));
            let name = card_names(&h.cards);
            let [a, b] = h.cards.map(card_name);
            let tile = cell.shrink(3.);
            if h.share == 0. {
                label(
                    ui,
                    tile.left_center(),
                    format!("{a}{b}    ·    No reach or prices"),
                    14.,
                    MUTED,
                );
                readout(ui, tile, ("unsupported", i), || {
                    format!("{name}, no reach. No prices available.")
                });
                continue;
            }
            let share = frequency(h.share);
            let active = i == selected;
            let button = keyed_button(
                ui,
                tile,
                &format!("{a}{b}     ·     {share} of hands"),
                active.then_some(BLUE),
                i,
            );
            button.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    button.enabled(),
                    active,
                    format!("{name}, {share} of reached hands"),
                )
            });
            if first && active {
                button.request_focus();
            }
            if button.gained_focus() {
                button.scroll_to_me(None);
            }
            if button.clicked() && !repeating(ui) && (!active || h.prices.is_none()) {
                nav = Some(Nav::Hand(Some(i)));
            }
        }
    });
    nav
}
