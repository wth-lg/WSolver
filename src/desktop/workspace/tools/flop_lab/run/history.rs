use super::*;
use crate::desktop::paint::right;
use std::sync::atomic::AtomicU64;

pub(super) struct Live {
    pub round: AtomicU32,
    gap: AtomicU64,
}
impl Default for Live {
    fn default() -> Self {
        Self {
            round: AtomicU32::new(0),
            gap: AtomicU64::new(f64::NAN.to_bits()),
        }
    }
}
impl Live {
    pub(super) fn advance(&self, v: Progress, pot: u32, start: Instant, record: &mut Vec<Sample>) {
        if let Some(g) = v.gap {
            let gap = 100. * g / f64::from(pot);
            self.gap.store(gap.to_bits(), Ordering::Relaxed);
            record.push(Sample {
                round: v.round,
                gap,
                seconds: start.elapsed().as_secs_f32(),
            });
        }
        self.round.store(v.round, Ordering::Relaxed);
    }
    pub(super) fn message(&self, goal: Option<u16>) -> String {
        let Some(target) = goal else {
            return "The solver measures the local gap at the end.".into();
        };
        let gap = f64::from_bits(self.gap.load(Ordering::Relaxed));
        let status = if gap.is_finite() {
            format!("Last gap   {gap:.5}%")
        } else {
            "Waiting for first check".into()
        };
        format!("{status}    ·    Goal   {}", stop::display(target))
    }
}
pub(super) struct Sample {
    round: u32,
    gap: f64,
    seconds: f32,
}
pub(super) fn show(
    ui: &mut Ui,
    a: Rect,
    values: &[Sample],
    index: &mut usize,
    goal: Option<u16>,
) -> bool {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    let n = values.len();
    let last = &values[n - 1];
    let p = ui.painter().clone();
    let selected = &values[*index];
    let main = if let Some(t) = goal {
        format!("Goal   {}", stop::display(t))
    } else {
        "Final check only".into()
    };
    heading(ui, row(0., 27.).left_center(), "Gap history", 21., TEXT);
    right(ui, row(0., 27.).right_center(), &main, 15., MUTED);
    let t = goal.map(|bp| f64::from(bp) / 100.);
    let max = values
        .iter()
        .map(|s| s.gap)
        .fold(t.unwrap_or(0.).max(0.00001), f64::max);
    let chart = row(53., 155.);
    p.rect_filled(chart, 9, WELL);
    let mut r = chart.shrink2(vec2(16., 19.));
    r.min.x += 60.;
    r.max.y -= 12.;
    let y = |v: f64| r.bottom() - r.height() * (v / max) as f32;
    let point = |s: &Sample| {
        pos2(
            r.left() + r.width() * s.round as f32 / last.round as f32,
            y(s.gap),
        )
    };
    for v in [0., max / 2., max] {
        p.hline(r.x_range(), y(v), Stroke::new(1., LINE));
        right(
            ui,
            pos2(r.left() - 10., y(v)),
            format!("{v:.2}%"),
            12.,
            MUTED,
        );
    }
    if let Some(g) = t {
        p.hline(r.x_range(), y(g), Stroke::new(1., GOLD));
    }
    for pair in values.windows(2) {
        p.line_segment([point(&pair[0]), point(&pair[1])], Stroke::new(2., MINT));
    }
    for (i, v) in values.iter().enumerate() {
        let here = point(v);
        p.circle_filled(
            here,
            if i == *index { 5. } else { 2.75 },
            if i == *index { TEXT } else { MINT },
        );
    }
    label(ui, pos2(r.left(), r.bottom() + 17.), "Round 0", 12., MUTED);
    right(
        ui,
        pos2(r.right(), r.bottom() + 17.),
        format!("{}", last.round),
        12.,
        MUTED,
    );
    let mut changed = None;
    if n > 1 {
        let change = hit(ui, chart, "gap checks");
        if let Some(loc) = change.interact_pointer_pos() {
            changed = Some(
                values
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        (point(a).x - loc.x)
                            .abs()
                            .total_cmp(&(point(b).x - loc.x).abs())
                    })
                    .unwrap()
                    .0,
            );
        }
        if change.has_focus() {
            outline(ui, chart, 9, MINT);
        }
        change.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Select a checkpoint"));
    }
    let report = format!(
        "Round {}    ·    {:.5}%    ·    {:.1} s",
        selected.round, selected.gap, selected.seconds
    );
    heading(ui, row(226., 26.).left_center(), &report, 18., MINT);
    let note = if n > 1 {
        "Lower gaps mean less room for a better reply. The gold line marks the goal. Select a dot or use the arrow keys to review a check."
    } else {
        "Only the final gap was measured. Set an early stop goal and allow more than eight rounds to see earlier checks."
    };
    paragraph(ui, row(267., 81.), note, MUTED);
    readout(ui, a, "selected checkpoint", || {
        format!("{main}. {report}. Check {} of {n}. {note}", *index + 1)
    });
    let b = row(a.height() - 99., 42.);
    if *index > 0
        && (button(ui, b.with_max_x(b.center().x - 4.), "Previous check", None)
            || key(ui, Key::ArrowLeft))
    {
        changed = Some(*index - 1);
    }
    if *index + 1 < n
        && (button(ui, b.with_min_x(b.center().x + 4.), "Next check", None)
            || key(ui, Key::ArrowRight))
    {
        changed = Some(*index + 1);
    }
    if let Some(i) = changed
        && i != *index
    {
        *index = i;
        ui.ctx().request_discard("Select measurement");
    }
    button(ui, a.with_min_y(a.bottom() - 44.), "Back to accuracy", None) || key(ui, Key::Escape)
}
