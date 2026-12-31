use super::super::{result::price, title};
use super::{Answer, Question, Spot, key};
use crate::desktop::{model::class, paint::*};
use eframe::egui::*;
use wsolver::table::external::Signal;

pub(super) enum Pick {
    Review(usize),
    Again,
    More,
}

pub(super) fn show(ui: &Ui, b: Rect, hands: &[Question], spot: &Spot, a: &Answer) -> Option<Pick> {
    panel(ui, b);
    let r = b.shrink(20.);
    let d = &a.decision;
    let p = spot.pos();
    let action = |i: usize| {
        let m = d.actions[i];
        title(
            m,
            p.play(d.actor, m).unwrap().bets()[d.actor] - p.bets()[d.actor],
        )
    };
    let at = |x: f32, y| r.min + vec2(r.width() * x, y);
    let mut totals = [0; 4];
    let step = ((r.height() - 204.) / 5.).min(92.);
    for (x, t) in [
        (0.012, "Hand"),
        (0.132, "Your move"),
        (0.336, "Compared with"),
        (0.548, "Result"),
        (0.716, "Check 1"),
        (0.858, "Check 2"),
    ] {
        label(ui, at(x, 85.), t, 14., MUTED);
    }
    let mut choice = None;
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    for (i, q) in hands.iter().enumerate() {
        let taken = q.chosen.unwrap();
        let report = q.check.review(taken).unwrap();
        let (index, text, color) = match report.signal {
            Signal::Ahead => (0, "Ahead", MINT),
            Signal::Behind => (1, "Behind", GOLD),
            Signal::Close => (2, "Close", BLUE),
            Signal::Limited => (3, "Limited", MUTED),
        };
        totals[index] += 1;
        let tile = rect(
            r.left(),
            r.top() + 104. + step * i as f32,
            r.width(),
            step - 6.,
        );
        let y = tile.center().y;
        let response = hit(ui, tile, ("checked preflop answer", i));
        let hot = response.has_focus() || response.hovered();
        ui.painter()
            .rect_filled(tile, 8, if hot { rgb(34, 52, 68) } else { WELL });
        if response.has_focus() {
            outline(ui, tile, 8, MINT);
        }
        let pick = action(taken);
        let other = action(report.other);
        let hand = class(q.class);
        let [one, two] = report.gaps.map(|g| price(g.mean / 2.));
        let pos = |x: f32| pos2(r.left() + x * r.width(), y);
        label(ui, pos(0.012), format!("{}   {hand}", i + 1), 15., TEXT);
        label(ui, pos(0.132), &pick, 15., TEXT);
        label(ui, pos(0.336), &other, 15., MUTED);
        label(ui, pos(0.548), text, 15., color);
        label(ui, pos(0.716), &one, 15., TEXT);
        label(ui, pos(0.858), &two, 15., TEXT);
        right(ui, tile.right_center() - vec2(14., 0.), "→", 17., MINT);
        response.widget_info(||WidgetInfo::labeled(Role::Button,true,format!("Review {hand}. Hand {}. {pick} compared with {other}. {text}. Checks {one} and {two} bb.",i+1)));
        if response.clicked() || key(ui, keys[i]) {
            choice = Some(Pick::Review(i));
        }
    }
    let [ahead, behind, close, limited] = totals;
    let label_text = "Your five hands";
    let counts =
        format!("{ahead} ahead   ·   {behind} behind   ·   {close} close   ·   {limited} limited");
    heading(ui, at(0., 14.), label_text, 21., TEXT);
    label(ui, at(0., 46.), &counts, 16., MINT);
    readout(
        ui,
        Rect::from_min_max(at(0., 0.), at(0.61, 64.)),
        "preflop set",
        || format!("{label_text}. {counts}"),
    );
    let hint = "Choose a hand or press 1–5 to review it. Differences are in bb. Positive means your move earned more. Close or limited hands have no clear result on these checks.";
    let key_area = r.with_min_y(r.top() + 116. + 5. * step);
    paragraph(ui, key_area, hint, MUTED);
    readout(ui, key_area, "practice interpretation", || hint.into());
    if button(
        ui,
        rect(r.right() - 350., r.top(), 166., 40.),
        "Retry these five",
        None,
    ) || key(ui, Key::R)
    {
        return Some(Pick::Again);
    }
    if button(
        ui,
        rect(r.right() - 176., r.top(), 176., 40.),
        "Deal five more",
        Some(MINT),
    ) || key(ui, Key::P)
    {
        return Some(Pick::More);
    }
    choice
}
