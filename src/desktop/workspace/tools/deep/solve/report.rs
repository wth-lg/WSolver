mod hands;
mod path;
use super::Spot;
#[derive(Clone, Copy)]
pub(super) enum View {
    Closed,
    Summary,
    Move(usize),
    Range {
        step: usize,
        hand: usize,
        focus: bool,
    },
}
use super::{Answer, key, options, result::price};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn number(n: u64) -> String {
    if n < 1000 {
        return n.to_string();
    }
    format!("{},{:03}", number(n / 1000), n % 1000)
}

fn metric(ui: &Ui, r: Rect, y: f32, name: &str, value: &str, color: Color32) {
    let row = r
        .with_min_y(r.top() + y - 15.)
        .with_max_y(r.top() + y + 15.);
    label(ui, row.left_center(), name, 15., MUTED);
    right(ui, row.right_center(), value, 16., color);
    readout(ui, row, ("preflop statistic", name), || {
        format!("{name}. {value}")
    });
}

pub(super) fn show(ui: &Ui, head: Rect, area: Rect, spot: &Spot, a: &Answer) -> View {
    if let View::Range { step, hand, focus } = a.report {
        return hands::show(ui, head, area, spot, a, (step, hand, focus));
    }
    if let View::Move(i) = a.report {
        return path::show(ui, head, area, spot, a, i);
    }
    if !spot.line.is_empty()
        && (button(
            ui,
            rect(head.right() - 346., head.top(), 170., 36.),
            "Earlier moves",
            None,
        ) || key(ui, Key::H))
    {
        ui.ctx().request_discard("Review earlier actions");
        return View::Move(0);
    }
    heading(ui, head.left_center(), "Solve report", 20., TEXT);
    if button(
        ui,
        head.with_min_x(head.right() - 166.),
        "Back to prices",
        Some(MINT),
    ) || key(ui, Key::Escape)
    {
        ui.ctx().request_discard("Back to the selected hand");
        return View::Closed;
    }
    let c = &a.check;
    let x = area.left() + area.width() * 0.47;
    let left = area.with_max_x(x - 6.);
    panel(ui, left);
    let r = left.shrink(20.);
    let at = |y| r.min + vec2(0., y);
    let o = a.profile.options();
    let name = format!(
        "{}   ·   {} batches",
        options::name(o.rule),
        number(o.batches as u64)
    );
    heading(ui, at(13.), &name, 19., TEXT);
    let top = |y, k, v: &str| metric(ui, r, y, k, v, TEXT);
    top(61., "All training deals", &number(a.profile.next()));
    top(96., "Deals at this decision", &number(a.profile.accepted()));
    top(
        131.,
        "Effective deals here",
        &number(a.profile.effective().round() as u64),
    );
    top(
        166.,
        "Hand and position records",
        &number(a.profile.rows() as u64),
    );
    top(
        201.,
        "Worker and memory limits",
        &format!("{}   ·   {} MiB", o.threads, o.max_memory_mb),
    );
    let known = a
        .decision
        .classes
        .iter()
        .filter(|v| v.strategy().is_some())
        .count();
    let hands = format!("{known} of 169 hands have a strategy");
    heading(ui, at(264.), &hands, 17., MINT);
    let bar = Rect::from_min_size(at(289.), vec2(r.width(), 9.));
    ui.painter().rect_filled(bar, 4, WELL);
    ui.painter().rect_filled(
        bar.with_max_x(bar.left() + bar.width() * known as f32 / 169.),
        4,
        MINT,
    );
    let why = format!(
        "Missing hands represent {:.4}% of this range. Equal frequencies fill gaps during evaluation. Effective deals account for unequal weights after earlier actions. A large count cannot guarantee a good strategy.",
        c.chart.unobserved * 100.
    );
    paragraph(ui, r.with_min_y(at(320.).y), &why, MUTED);
    readout(ui, r.with_min_y(at(242.).y), "observed classes", || {
        format!("{name}. {hands}. {why}")
    });

    let b = area.with_min_x(x + 6.);
    panel(ui, b);
    let r = b.shrink(20.);
    let at = |y| r.min + vec2(0., y);
    let title = "What if we changed just this decision?";
    heading(ui, at(13.), title, 18., TEXT);
    let intro = format!(
        "Pick the highest estimated move for each starting hand. Compare that plan with the trained mix on {} new deals. Keep later choices fixed.",
        number(c.test.end - c.test.start)
    );
    paragraph(
        ui,
        r.with_min_y(at(46.).y).with_max_y(at(118.).y),
        &intro,
        MUTED,
    );
    readout(ui, r.with_max_y(at(115.).y), "test of a change", || {
        format!("{title} {intro}")
    });
    let value = |v: f64| format!("{} bb", price(v / 2.));
    metric(ui, r, 134., "Trained mix", &value(c.original.mean), TEXT);
    metric(
        ui,
        r,
        169.,
        "One move per hand",
        &value(c.changed.mean),
        TEXT,
    );
    metric(
        ui,
        r,
        204.,
        "Estimated change",
        &value(c.gain.mean),
        if c.gain.mean >= 0. { MINT } else { GOLD },
    );
    metric(
        ui,
        r,
        239.,
        "Standard error of change",
        &format!("{:.4} bb", c.gain.error / 2.),
        TEXT,
    );
    metric(
        ui,
        r,
        274.,
        "Effective test deals",
        &number(c.effective.round() as u64),
        TEXT,
    );
    let notes = format!(
        "Whole-hand returns include earlier payments. The mix used untrained later replies on {:.4}% of deals, the new plan on {:.4}%.",
        c.later[0] * 100.,
        c.later[1] * 100.
    );
    let limit = "One change can lose value. This check cannot measure full exploitability or certify an equilibrium.";
    let foot = r.with_min_y(at(309.).y);
    paragraph(ui, foot.with_max_y(at(382.).y), &notes, MUTED);
    paragraph(ui, r.with_min_y(at(391.).y), limit, GOLD);
    readout(ui, foot, "test limits", || format!("{notes} {limit}"));
    View::Summary
}
