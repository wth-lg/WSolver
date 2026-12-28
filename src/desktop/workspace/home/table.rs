use super::*;
use chop_solver::cards::{Card, parse_board};

pub(super) struct Table {
    board: Vec<Card>,
    hand: [Card; 2],
    opponent: Option<[Card; 2]>,
    pot: f32,
    call: f32,
}

impl Table {
    // Each lesson faces the opening bet, with nothing paid yet by the caller.
    pub(super) fn new(lesson: &library::Lesson, hand: Option<&str>) -> Self {
        let setup = lesson.setup();
        let tree = setup.tree().expect("guided setup");
        let call = tree
            .decision(lesson.line)
            .and_then(|node| node.choice("call"))
            .expect("guided call")
            .action
            .amount;
        let pair = |s: &str| parse_board(s).unwrap().try_into().expect("two cards");
        Self {
            board: setup.cards().unwrap(),
            hand: hand.map_or_else(|| library::first::cards().1, pair),
            opponent: hand.map(|_| pair(&setup.oop)),
            pot: tree.spot().pot + call,
            call,
        }
    }

    fn readout(&self, ui: &Ui, area: Rect) {
        readout(ui, area, "preview cards", || {
            let opponent = self
                .opponent
                .map_or_else(|| "two face-down cards".to_owned(), |c| card_names(&c));
            format!(
                "Opponent has {opponent}. The board shows {}. You hold {}. Pot {} big blinds. {} big blinds to call.",
                card_names(&self.board),
                card_names(&self.hand),
                self.pot,
                self.call
            )
        });
    }
}

pub(super) fn draw(ui: &Ui, area: Rect, preview: &Table) {
    preview.readout(ui, area);
    let p = ui.painter();
    let w = area.width().min(area.height() * 1.14);
    let h = area.height().min(w);
    let center = area.center();
    let table = Rect::from_center_size(center, vec2(w, h));
    let curve = (h * 0.42) as u8;
    p.rect_filled(table.translate(vec2(0., 5.)), curve, rgb(10, 24, 32));
    p.rect_filled(table, curve, rgb(26, 55, 62));
    outline(ui, table, curve, rgb(62, 99, 105));
    let felt = table.shrink(10.);
    p.rect_filled(felt, curve.saturating_sub(10), rgb(17, 81, 76));
    outline(ui, felt, curve.saturating_sub(10), rgb(11, 42, 47));
    outline(
        ui,
        felt.shrink(7.),
        curve.saturating_sub(17),
        rgb(53, 115, 105),
    );

    let at = |x: f32, y: f32| center + vec2(x * w, y * h);
    let size = vec2(w * 0.151, h * 0.223);
    for (i, &c) in preview.board.iter().enumerate() {
        let offset = i as f32 - (preview.board.len() - 1) as f32 * 0.5;
        card(ui, Rect::from_center_size(at(offset * 0.17, 0.), size), c);
    }
    let pair =
        |i: usize, row: f32| Rect::from_center_size(at(-0.244 + i as f32 * 0.149, row), size * 0.9);
    for (i, c) in preview.hand.into_iter().enumerate() {
        card(ui, pair(i, 0.266), c);
        let back = pair(i, -0.266);
        if let Some(cards) = preview.opponent {
            card(ui, back, cards[i]);
        } else {
            card_back(p, back);
        }
    }
    let font = (w * 0.051).clamp(15., 19.);
    let pot = at(0.174, -0.266);
    let bar = Rect::from_center_size(pot, vec2(font * 7.1, font * 2.36));
    p.rect_filled(bar, 10, rgb(10, 55, 54));
    for (offset, height, color) in [(0.96, 3, GOLD), (1.74, 2, CORAL)] {
        for i in 0..height {
            let c = bar.left_center() + vec2(offset * font, 5. - i as f32 * 4.);
            p.add(Shape::ellipse_filled(c + vec2(0., 2.), vec2(9., 5.), INK));
            p.add(Shape::ellipse_filled(c, vec2(9., 5.), color));
            p.add(Shape::ellipse_stroke(c, vec2(5., 3.), Stroke::new(1., INK)));
        }
    }
    heading(
        ui,
        bar.left_center() + vec2(font * 2.55, 0.),
        format!("Pot {} bb", preview.pot),
        font * 0.92,
        TEXT,
    );
    let price = at(0.174, 0.266);
    p.text(
        price - vec2(0., font * 0.7),
        Align2::CENTER_CENTER,
        "You",
        bold(14.),
        rgb(171, 222, 207),
    );
    p.text(
        price + vec2(0., font * 0.65),
        Align2::CENTER_CENTER,
        format!("{} bb to call", preview.call),
        bold(font),
        TEXT,
    );
}

fn card_back(p: &Painter, back: Rect) {
    p.rect_filled(
        back.translate(vec2(0., 3.)),
        6,
        Color32::from_black_alpha(70),
    );
    p.rect_filled(back, 6, rgb(198, 213, 226));
    p.rect_filled(back.shrink(2.), 5, rgb(34, 62, 96));
    let ink = rgb(102, 147, 181);
    let d = back.width() * 0.113;
    for i in -1..=1 {
        let c = back.center() + vec2(0., i as f32 * d * 2.5);
        let diamond = [vec2(-d, 0.), vec2(0., -d), vec2(d, 0.), vec2(0., d)];
        for x in -1..=1 {
            let center = c + vec2(x as f32 * d * 2.3, 0.);
            p.add(Shape::convex_polygon(
                diamond.map(|v| center + v).to_vec(),
                ink,
                Stroke::NONE,
            ));
        }
    }
}
