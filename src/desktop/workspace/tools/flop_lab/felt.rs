use super::*;
use crate::desktop::workspace::tools::deep::seat;
use wsolver::table::turn::Chips;

pub(super) struct Felt<'a> {
    pub board: &'a [u8],
    pub hand: Option<[u8; 2]>,
    pub pot: f64,
    pub stage: Option<&'static str>,
    pub seats: [&'static str; 2],
    pub stacks: [f64; 2],
}

pub(super) fn roles(d: &FlopStudy, seats: [usize; 2]) -> [&'static str; 2] {
    let game = &d.source.preflop.game;
    let n = game.stacks.len();
    let reference = n.saturating_sub(3);
    seats.map(|s| seat(n, (s + n - game.button + reference) % n))
}
pub(super) struct Snapshot {
    pub setup: FlopStudy,
    seats: [usize; 2],
    chips: Chips,
}
impl Snapshot {
    pub(super) fn new(setup: FlopStudy) -> Result<Self, String> {
        let (seats, chips) = setup.opening()?;
        Ok(Self {
            setup,
            seats,
            chips,
        })
    }
    pub(super) fn view(&self, hand: [u8; 2]) -> Felt<'_> {
        let c = self.chips;
        let bb = f64::from(c.blind);
        Felt {
            board: &self.setup.source.board,
            hand: Some(hand),
            stage: None,
            pot: f64::from(c.pot) / bb,
            seats: roles(&self.setup, self.seats),
            stacks: c.left.map(|x| f64::from(x) / bb),
        }
    }
}

/// The player to act sits nearest us. A visible hand describes that
/// seat's range and never restricts the opponent's combinations.
pub(super) fn table(ui: &Ui, r: Rect, view: Felt<'_>) {
    let Felt {
        board,
        hand: hole,
        stage,
        pot,
        seats: [actor, other],
        stacks: [mine, theirs],
    } = view;
    let large = pot >= 30.;
    let p = ui.painter();
    let mid = r.center();
    let h = (r.height() / 499.).min(r.width() / 541.).min(1.35);
    let at = |x: f32, y: f32| mid + vec2(x * h, y * h);
    let area =
        |x: f32, y: f32, w: f32, t: f32| Rect::from_center_size(at(x, y), vec2(w * h, t * h));
    panel(ui, r);
    let felt = area(0., 0., 489., 359.);
    for (inset, col) in [
        (0., rgb(10, 18, 27)),
        (3., LINE),
        (5., rgb(32, 48, 59)),
        (14., rgb(13, 39, 44)),
        (17., rgb(15, 63, 62)),
        (27., rgb(23, 90, 78)),
        (28., rgb(17, 72, 66)),
    ] {
        let b = felt.shrink(inset * h);
        p.rect_filled(b, (b.height() / 2.) as u8, col);
    }
    let back = |a: Rect, scale: f32| {
        let h = h * scale;
        p.rect_filled(a, 5, rgb(167, 200, 221));
        p.rect_filled(a.shrink(2.), 4, rgb(39, 67, 100));
        outline(ui, a.shrink(5.), 3, rgb(86, 124, 155));
        for y in -1..=1 {
            for col in -1..=1 {
                let x = a.center() + vec2(8. * col as f32, 10. * y as f32) * h;
                let radius = 3.5 * h;
                let points = [
                    vec2(0., -radius),
                    vec2(radius, 0.),
                    vec2(0., radius),
                    vec2(-radius, 0.),
                ]
                .map(|v| x + v);
                p.add(Shape::convex_polygon(
                    points.to_vec(),
                    if (col + y) % 2 == 0 {
                        BLUE
                    } else {
                        rgb(112, 151, 174)
                    },
                    Stroke::NONE,
                ));
            }
        }
    };
    for x in [-23., 23.] {
        back(area(x, -172., 41., 56.), 1.);
    }
    let size = (15. * h).min(17.);
    let rival = format!("{other}    ·    {theirs} bb");
    let player = format!(
        "{}{actor}    ·    {mine} bb",
        if stage.is_some() { "" } else { "You  ·  " }
    );
    for (title, y, color) in [(&rival, -124., TEXT), (&player, 108., MINT)] {
        p.text(at(0., y), Align2::CENTER_CENTER, title, bold(size), color);
    }
    let gold = if large { GOLD } else { MINT };
    for i in 0..if large { 6 } else { 3 } {
        let origin = at(-58., -76. - 3. * i as f32);
        let radii = vec2(13., 6.) * h;
        p.add(epaint::EllipseShape::filled(
            origin + vec2(0., 2.),
            radii,
            INK,
        ));
        p.add(epaint::EllipseShape::filled(origin, radii, gold));
        p.add(epaint::EllipseShape::filled(
            origin,
            radii * 0.68,
            rgb(22, 58, 62),
        ));
    }
    heading(
        ui,
        at(-32., -82.),
        format!("Pot  {pot} bb"),
        (18. * h).min(21.),
        TEXT,
    );
    for j in 0..5 {
        let b = area((j as f32 - 2.) * 78., 0., 70., 98.);
        if let Some(c) = board.get(j) {
            card(ui, b, *c)
        } else {
            p.rect_filled(b, 8, Color32::from_black_alpha(32));
            outline(ui, b, 8, rgb(61, 138, 123));
            p.text(
                b.center(),
                Align2::CENTER_CENTER,
                if j == 3 { "Turn" } else { "River" },
                bold(size),
                rgb(152, 203, 191),
            );
        }
    }
    let detail = if let Some(hole) = hole {
        let hand = wsolver::equity::features::describe(board, hole).expect("valid displayed hand");
        let name = if hole.iter().any(|&c| c / 4 == 11)
            && board.iter().all(|&c| c / 4 <= 10)
            && hand.label() == "Top pair"
        {
            "Top pair, king kicker"
        } else {
            hand.label()
        };
        p.text(at(0., 73.), Align2::CENTER_CENTER, name, bold(size), TEXT);
        for (i, c) in hole.iter().enumerate() {
            card(
                ui,
                area(if i == 0 { -35. } else { 35. }, 173., 63., 87.),
                *c,
            );
        }
        format!("Your example hand {}. {name}.", card_names(&hole))
    } else {
        for x in [-35., 35.] {
            back(area(x, 173., 63., 87.), 1.54);
        }
        p.text(
            at(0., 73.),
            Align2::CENTER_CENTER,
            stage.unwrap_or("Whole range"),
            bold(size),
            TEXT,
        );
        stage
            .unwrap_or("Showing the whole range. No private cards selected.")
            .to_owned()
    };
    let hidden = match board.len() {
        3 => "Turn and river unknown. ",
        4 => "River unknown. ",
        _ => "",
    };
    let action = if stage.is_none() {
        " to act with"
    } else {
        " has"
    };
    readout(ui, r, "board and seat", || {
        format!(
            "Board {}. {hidden}{detail} Pot {pot} bb. {actor}{action} {mine} bb. {other} has {theirs} bb.",
            card_names(board)
        )
    });
}
