mod breakdown;

use super::*;
use crate::desktop::model::{class, class_index};
use chop_solver::{
    cards::{Card, card_name},
    range::Combo,
};
use equity::{Outcome, Row};

const COLORS: [Color32; 2] = [MINT, BLUE];
const SEATS: [&str; 2] = ["First seat", "Second seat"];

enum Street {
    Preflop(usize),
    Postflop([breakdown::Breakdown; 2]),
}

enum Game {
    Holdem(equity::Equity, Street),
    Omaha(omaha::Equity, [Vec<omaha::Selection>; 2]),
}

pub struct Report {
    game: Game,
    seat: usize,
    class: Option<usize>,
    selected: usize,
    by_category: bool,
}

impl Report {
    pub fn holdem(data: equity::Equity) -> Result<Self, String> {
        let build = |seat| breakdown::Breakdown::new(&data.board, &data.players[seat]);
        let groups = [build(0)?, build(1)?];
        Ok(Self::new(Game::Holdem(data, Street::Postflop(groups))))
    }
    pub fn preflop(data: equity::preflop::Report) -> Self {
        Self::new(Game::Holdem(data.equity, Street::Preflop(data.pairs)))
    }
    pub fn omaha(data: omaha::Equity) -> Result<Self, String> {
        let choices = |player: &omaha::Player| {
            player
                .combos
                .iter()
                .map(|row| omaha::best_five(&data.board, row.hand.cards))
                .collect::<Result<Vec<_>, _>>()
        };
        let best = [choices(&data.players[0])?, choices(&data.players[1])?];
        Ok(Self::new(Game::Omaha(data, best)))
    }
    fn new(game: Game) -> Self {
        Self {
            game,
            seat: 0,
            class: None,
            selected: 0,
            by_category: false,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, gap: f32) {
        let summary = r.with_max_y(r.top() + if gap < 15. { 157. } else { 172. });
        let previous = self.by_category;
        if let Some(seat) = overview(ui, summary, &self.game, self.seat, &mut self.by_category)
            && seat != self.seat
        {
            self.seat = seat;
            self.class = None;
            self.selected = 0;
        }
        let panels = r.with_min_y(summary.bottom() + gap);
        let first = panels.with_max_x(
            panels.left() + ((panels.width() - gap) * 0.515).min(panels.height() - 55.),
        );
        let second = panels.with_min_x(first.right() + gap);
        panel(ui, first);
        panel(ui, second);
        let left = first.shrink(gap + 2.);
        let right = second.shrink(gap + 2.);
        match &self.game {
            Game::Holdem(e, street) => {
                let player = &e.players[self.seat];
                let mut reveal = self.class.is_none() || previous != self.by_category;
                let index = self.class.get_or_insert_with(|| {
                    player
                        .classes
                        .iter()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| a.reach.total_cmp(&b.reach))
                        .unwrap()
                        .0
                });
                let start = |class| {
                    player
                        .combos
                        .partition_point(|c| class_index(c.hand.cards) < class)
                };
                if let Street::Postflop(groups) = street
                    && self.by_category
                {
                    let current = start(player.classes[*index].hand) + self.selected;
                    let next = groups[self.seat].show(
                        ui,
                        left,
                        right,
                        current,
                        e.board.len() == 5,
                        reveal,
                    );
                    if current != next {
                        let class = class_index(player.combos[next].hand.cards);
                        *index = player.classes.partition_point(|row| row.hand < class);
                        self.selected = next - start(class);
                    }
                    return;
                }
                if let Some(next) = matrix(ui, left, player, *index)
                    && *index != next
                {
                    *index = next;
                    self.selected = 0;
                    reveal = true;
                }
                let row = &player.classes[*index];
                let group = &player.combos[start(row.hand)..];
                let len = group.partition_point(|c| class_index(c.hand.cards) == row.hand);
                detail(ui, right, row, &group[..len], &mut self.selected, reveal);
            }
            Game::Omaha(e, choices) => {
                let hands = &e.players[self.seat].combos;
                heading(ui, left.min + vec2(0., 12.), "Omaha hands", 19., TEXT);
                right_label(ui, left, 12., format!("{} live", hands.len()));
                let table = left
                    .with_min_y(left.top() + 43.)
                    .with_max_y(left.bottom() - 64.);
                combo_table(ui, table, hands, &mut self.selected, false, |h| {
                    (h.cards.as_slice(), h.weight)
                });
                paragraph(
                    ui,
                    left.with_min_y(table.bottom() + 12.),
                    "Deal share counts weighted matchups after removing hands that share a card with the board or the other player.",
                    MUTED,
                );
                best(
                    ui,
                    right,
                    choices[self.seat][self.selected],
                    &hands[self.selected],
                );
            }
        }
    }
}

fn pct(value: f64) -> String {
    if value > 0. && value < 0.00005 {
        "<0.01%".into()
    } else {
        format!("{:.2}%", value * 100.)
    }
}

fn overview(ui: &Ui, r: Rect, game: &Game, seat: usize, by_category: &mut bool) -> Option<usize> {
    panel(ui, r);
    let p = ui.painter();
    let r = r.shrink(if r.height() > 160. { 19. } else { 14. });
    heading(ui, r.min + vec2(0., 10.), "Showdown equity", 20., TEXT);
    let players = match game {
        Game::Holdem(e, _) => e.players.each_ref().map(|p| (p.overall, p.combos.len())),
        Game::Omaha(e, _) => e.players.each_ref().map(|p| (p.overall, p.combos.len())),
    };
    match game {
        Game::Holdem(_, Street::Postflop(_)) => {
            let x = r.right() - 178.;
            let y = r.top() - 5.;
            right(
                ui,
                pos2(x - 18., y + 15.),
                "Select a seat  ·  No betting  ·  Ties split the pot",
                13.,
                MUTED,
            );
            for (category, title, slot) in [
                (false, "Grid", rect(x, y, 62., 30.)),
                (true, "Breakdown", rect(x + 68., y, 110., 30.)),
            ] {
                let accent = (*by_category == category).then_some(MINT);
                if button(ui, slot, title, accent) {
                    *by_category = category;
                }
            }
        }
        Game::Holdem(_, Street::Preflop(n)) => right_label(
            ui,
            r,
            10.,
            format!("Legal matchups  {n}   ·   No betting   ·   Ties split the pot"),
        ),
        Game::Omaha(_, _) => right_label(
            ui,
            r,
            10.,
            "Select a seat   ·   No betting   ·   Each tie earns half the pot",
        ),
    }
    let bar = rect(r.left(), r.top() + 34., r.width(), 10.);
    let boundary = bar.left() + bar.width() * players[0].0.equity() as f32;
    let mut next = None;
    for (i, (outcome, count)) in players.into_iter().enumerate() {
        let color = COLORS[i];
        let part = if i == 0 {
            bar.with_max_x(boundary)
        } else {
            bar.with_min_x(boundary)
        };
        if part.width() > 0. {
            p.rect_filled(part, 4, color);
        }
        let width = (r.width() - 10.) / 2.;
        let block = rect(
            r.left() + i as f32 * (width + 10.),
            r.top() + 57.,
            width,
            r.height() - 57.,
        );
        let b = hit(ui, block, ("explore seat", i));
        let hot = b.hovered() || b.has_focus();
        let current = i == seat;
        b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, current, SEATS[i]));
        p.rect_filled(
            block,
            9,
            if current {
                PANEL.lerp_to_gamma(color, 0.11)
            } else {
                WELL
            },
        );
        outline(
            ui,
            block,
            9,
            if hot {
                TEXT
            } else if current {
                color
            } else {
                LINE
            },
        );
        let org = block.min + vec2(13., 21.);
        heading(ui, org, SEATS[i], 16., color);
        label(
            ui,
            org + vec2(106., 0.),
            format!("{count} live"),
            13.,
            MUTED,
        );
        p.text(
            block.right_top() + vec2(-13., 21.),
            Align2::RIGHT_CENTER,
            pct(outcome.equity()),
            bold(24.),
            color,
        );
        outcomes(
            ui,
            block.shrink(13.).with_min_y(block.bottom() - 26.),
            outcome,
        );
        if b.clicked() {
            next = Some(i);
        }
        b.on_hover_text("Select this seat to inspect its live hands.");
    }
    next
}

fn outcomes(ui: &Ui, r: Rect, outcome: Outcome) {
    for (i, (name, v)) in [
        ("Win", outcome.win),
        ("Tie", outcome.tie),
        ("Loss", outcome.loss),
    ]
    .into_iter()
    .enumerate()
    {
        let p = pos2(r.left() + r.width() * i as f32 / 2., r.center().y);
        let align = [
            Align2::LEFT_CENTER,
            Align2::CENTER_CENTER,
            Align2::RIGHT_CENTER,
        ][i];
        ui.painter().text(
            p,
            align,
            format!("{name}  {}", pct(v)),
            FontId::proportional(14.),
            TEXT,
        );
    }
}

fn right_label(ui: &Ui, r: Rect, y: f32, text: impl ToString) {
    right(ui, r.right_top() + vec2(0., y), text, 14., MUTED);
}

fn shade(value: f64) -> Color32 {
    let v = value as f32;
    if v < 0.5 {
        rgb(99, 87, 143).lerp_to_gamma(rgb(54, 119, 150), v * 2.)
    } else {
        rgb(54, 119, 150).lerp_to_gamma(MINT, (v - 0.5) * 2.)
    }
}

fn matrix(ui: &Ui, r: Rect, player: &equity::Player, selected: usize) -> Option<usize> {
    heading(ui, r.min + vec2(0., 11.), "Hand equity", 18., TEXT);
    let n = player.classes.len();
    let unit = if n == 1 { "class" } else { "classes" };
    right_label(ui, r, 11., format!("{n} live {unit}"));
    let grid = r.with_min_y(r.top() + 35.).with_max_y(r.bottom() - 30.);
    let step = grid.size() / 13.;
    let mut next = None;
    let p = ui.painter();
    for i in 0..169 {
        let rect = Rect::from_min_size(
            grid.min + vec2((i % 13) as f32, (i / 13) as f32) * step,
            step,
        )
        .shrink(1.);
        let name = class(i);
        let (bg, fg) = if let Ok(n) = player.classes.binary_search_by_key(&i, |h| h.hand) {
            let row = &player.classes[n];
            let value = row.outcome.equity();
            let b = hit(ui, rect, ("hand equity", i));
            if b.clicked() {
                next = Some(n);
            }
            if n == selected || b.hovered() || b.has_focus() {
                p.rect_filled(rect.expand(1.7), 5, TEXT);
            }
            b.on_hover_text(format!(
                "{name}   ·   {} equity   ·   {} of deals",
                pct(value),
                pct(row.reach)
            ));
            (shade(value), if value > 0.66 { INK } else { TEXT })
        } else {
            (rgb(31, 40, 54), rgb(104, 119, 140))
        };
        p.rect_filled(rect, 4, bg);
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            name,
            bold((step.x * 0.435).clamp(11., 14.)),
            fg,
        );
    }
    let y = r.bottom() - 8.;
    label(ui, pos2(r.left(), y), "0%", 12., MUTED);
    for i in 0..16 {
        p.rect_filled(
            rect(r.left() + 24. + i as f32 * 6., y - 3., 6., 6.),
            0,
            shade(i as f64 / 15.),
        );
    }
    label(ui, pos2(r.left() + 128., y), "100%", 12., MUTED);
    right(ui, pos2(r.right(), y), "Select a colored hand", 13., MUTED);
    next
}

fn detail(
    ui: &mut Ui,
    r: Rect,
    group: &Row<usize>,
    hands: &[Row<Combo>],
    selected: &mut usize,
    reveal: bool,
) {
    let pos = r.min;
    heading(ui, pos + vec2(0., 13.), class(group.hand), 23., TEXT);
    label(
        ui,
        pos + vec2(70., 14.),
        format!(
            "{} {}",
            hands.len(),
            if hands.len() == 1 { "combo" } else { "combos" }
        ),
        14.,
        MUTED,
    );
    right(
        ui,
        r.right_top() + vec2(0., 13.),
        format!("{} equity", pct(group.outcome.equity())),
        16.,
        MINT,
    );
    outcomes(
        ui,
        r.with_min_y(r.top() + 33.).with_max_y(r.top() + 59.),
        group.outcome,
    );
    label(
        ui,
        pos + vec2(0., 76.),
        format!("{} of deals after card removal", pct(group.reach)),
        14.,
        MUTED,
    );
    let table = r.with_min_y(r.top() + 100.).with_max_y(r.bottom() - 94.);
    combo_table(ui, table, hands, selected, reveal, |h| {
        (h.cards.as_slice(), h.weight as f64)
    });
    let row = &hands[*selected];
    let foot = r.with_min_y(r.bottom() - 82.);
    ui.painter().rect_filled(foot, 9, WELL);
    for (i, c) in row.hand.cards.into_iter().enumerate() {
        card(
            ui,
            rect(
                foot.left() + 12. + i as f32 * 35.,
                foot.top() + 7.,
                29.,
                37.,
            ),
            c,
        );
    }
    right(
        ui,
        foot.right_top() + vec2(-12., 23.),
        format!("{} equity", pct(row.outcome.equity())),
        15.,
        MINT,
    );
    outcomes(
        ui,
        foot.shrink(12.).with_min_y(foot.top() + 40.),
        row.outcome,
    );
}

fn combo_table<T>(
    ui: &mut Ui,
    r: Rect,
    hands: &[Row<T>],
    selected: &mut usize,
    reveal: bool,
    cards: impl Fn(&T) -> (&[Card], f64),
) {
    let width = r.width() - 12.;
    let labels = ["Cards", "Weight", "Deal share", "Equity"];
    let xs = if cards(&hands[0].hand).0.len() == 4 {
        [0., width * 0.56, width * 0.79, width - 6.]
    } else {
        [0., width * 0.47, width * 0.75, width - 6.]
    };
    let p = ui.painter();
    for (i, name) in labels.iter().enumerate() {
        let at = r.min + vec2(xs[i], 8.);
        let a = if i == 0 {
            Align2::LEFT_CENTER
        } else {
            Align2::RIGHT_CENTER
        };
        p.text(at, a, name, bold(12.), MUTED);
    }
    let start = r.with_min_y(r.top() + 24.);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(start)
            .id_salt(("equity list", cards(&hands[0].hand).0)),
    );
    child.shrink_clip_rect(start);
    let mut scroll = ScrollArea::vertical();
    if reveal {
        let step = 33. + child.spacing().item_spacing.y;
        let offset = *selected as f32 * step - (start.height() - 33.) / 2.;
        scroll = scroll.vertical_scroll_offset(offset.max(0.));
    }
    scroll.show_rows(&mut child, 33., hands.len(), |ui, visible| {
        for i in visible {
            let row = &hands[i];
            let (hand, weight) = cards(&row.hand);
            let (_, tile) = ui.allocate_space(vec2(width, 33.));
            let b = hit(ui, tile, ("equity combo", i));
            if b.clicked() {
                *selected = i;
            }
            let p = ui.painter();
            if *selected == i || b.hovered() || b.has_focus() {
                let fill = if *selected == i { rgb(33,69,74) } else { LINE };
                p.rect_filled(tile, 6, fill);
            }
            let org = tile.left_center();
            for (j, pair) in hand.as_chunks::<2>().0.iter().enumerate() {
                let slot = rect(org.x + 4. + j as f32 * 56., org.y - 15., 56., 30.);
                combo(ui, slot, *pair);
            }
            let values = [weight, row.reach, row.outcome.equity()];
            for (col, value) in values.into_iter().enumerate() {
                let color = if col == 2 { MINT } else { TEXT };
                right(ui, org + vec2(xs[col+1],0.), pct(value), 13., color);
            }
            let name = hand.iter().copied().map(card_name).collect::<String>();
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, *selected == i, &name));
            b.on_hover_text(format!(
                "{name}   ·   Input weight {weight}\nDeal share counts weighted matchups after card removal."
            ));
        }
    });
}

pub(super) fn best_cards(ui: &Ui, r: Rect, choice: omaha::Selection) -> f32 {
    use omaha::Category::*;
    let name = match choice.category {
        HighCard => "High card",
        OnePair => "One pair",
        TwoPair => "Two pair",
        ThreeOfAKind => "Three of a kind",
        Straight => "Straight",
        Flush => "Flush",
        FullHouse => "Full house",
        FourOfAKind => "Four of a kind",
        StraightFlush => "Straight flush",
    };
    heading(ui, r.min + vec2(0., 12.), "Best five now", 19., TEXT);
    let x = r.left();
    let y = r.top();
    label(ui, pos2(x, y + 48.), "Two from hand", 14., MINT);
    let w = ((r.width() - 40.) / 5.).min(66.);
    label(
        ui,
        pos2(x + 2. * w + 21., y + 48.),
        "Three from board",
        14.,
        MUTED,
    );
    for (i, c) in choice.hole.into_iter().chain(choice.board).enumerate() {
        let slot = rect(
            x + i as f32 * (w + 6.) + if i >= 2 { 10. } else { 0. },
            y + 68.,
            w,
            1.35 * w,
        );
        card(ui, slot, c);
        if i < 2 {
            outline(ui, slot.expand(2.), 8, MINT);
        }
    }
    let middle = y + 97. + 1.35 * w;
    heading(ui, pos2(x, middle), name, 22., TEXT);
    middle
}

fn best(ui: &Ui, r: Rect, choice: omaha::Selection, row: &Row<omaha::Combo>) {
    let middle = best_cards(ui, r, choice);
    let x = r.left();
    paragraph(
        ui,
        rect(x, middle + 23., r.width(), 64.),
        "Omaha always uses two hole cards and three board cards. Equity includes every legal runout.",
        MUTED,
    );
    let foot = r.with_min_y(r.bottom() - 84.);
    ui.painter().rect_filled(foot, 9, WELL);
    heading(ui, foot.min + vec2(12., 22.), "Hand equity", 15., TEXT);
    right(
        ui,
        foot.right_top() + vec2(-12., 22.),
        pct(row.outcome.equity()),
        17.,
        MINT,
    );
    outcomes(
        ui,
        foot.shrink(12.).with_min_y(foot.top() + 40.),
        row.outcome,
    );
}
