//! Recorded cash outcomes belong to this import and filter only.
mod chart;
mod data;

use super::*;
use data::Report;
use filter::Hit;

pub(super) struct Results {
    report: Report,
    in_bb: bool,
    first_frame: bool,
}

impl Table {
    pub(super) fn show_results(&mut self, ctx: &Context) {
        let Some(view) = &mut self.results else {
            return;
        };
        let modal = Modal::new(Id::unique("recorded results"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(195))
            .show(ctx, |ui| view.draw(ui, &self.hands, &self.filter));
        if let Some(hit) = modal.inner {
            self.select(hit);
            self.filter.reset_scroll = true;
        } else if !modal.should_close() {
            return;
        }
        self.results = None;
        ctx.request_discard("Back to masked replay");
    }
}

impl Results {
    pub fn new(records: &[Record], hits: &[Hit]) -> Self {
        Self {
            report: Report::new(records, hits),
            in_bb: false,
            first_frame: true,
        }
    }

    fn draw(&mut self, ui: &mut Ui, records: &[Record], filter: &filter::Filter) -> Option<Hit> {
        let size = (ui.ctx().content_rect().size() - Vec2::splat(96.)).min(vec2(1100., 720.));
        let (_, r) = ui.allocate_space(size);
        let p = r.min;
        let s = &self.report;
        let count = s.hands.len();
        heading(ui, p + vec2(0., 16.), "Recorded results", 23., TEXT);
        let matches = format!(
            "Counted  {count}    ·    Matched  {} / {} records",
            s.matched,
            records.len()
        );
        heading(ui, p + vec2(217., 17.), matches, 15., MINT);
        if button(ui, rect(r.right() - 88., p.y, 88., 34.), "Close", None) {
            ui.close();
        }
        label(
            ui,
            p + vec2(0., 48.),
            if let Some(span) = filter.dates {
                format!(
                    "{} inclusive   ·   Filtered out by date: {} undated, {} outside   ·   Other filters: {}",
                    span.label(),
                    filter.undated,
                    filter.outside,
                    records.len() - s.matched - filter.undated - filter.outside
                )
            } else {
                "Net is what you collected minus what you put in after returns. Session measures modeled EV loss.".to_owned()
            },
            14.,
            MUTED,
        );

        let bottom = r.left_bottom();
        let skipped = format!(
            "Excluded    ·    Filtered out  {}    ·    Replay errors  {}    ·    Repeated IDs  {}    ·    Missing hero  {}",
            records.len() - s.matched,
            s.errors,
            s.duplicates,
            s.missing
        );
        label(ui, bottom - vec2(0., 34.), skipped, 14., MUTED);
        label(
            ui,
            bottom - vec2(0., 10.),
            "Only the first replayed copy of each ID is eligible, even when a filter hides it.",
            14.,
            MUTED,
        );
        if count == 0 {
            let area = r.with_min_y(p.y + 76.).with_max_y(r.bottom() - 63.);
            ui.painter().rect_filled(area, 12, WELL);
            let at = area.left_center() + vec2(28., -18.);
            heading(ui, at, "No results to chart", 20., TEXT);
            let tip = if s.matched == 0 {
                "Close this view and clear the filters to see more hands."
            } else {
                "Check the exclusions below. Use a complete hand with a Dealt to line for your seat."
            };
            label(ui, at + vec2(0., 34.), tip, 15., MUTED);
            return None;
        }

        metrics(ui, r, s);
        let body = r.with_min_y(p.y + 157.).with_max_y(r.bottom() - 98.);
        let split = body.left() + body.width() * 0.54;
        let left = body.with_max_x(split - 7.);
        let graph = left.with_max_y(left.top() + left.height() * 0.59);
        let stakes = left.with_min_y(graph.bottom() + 10.);
        let hands = body.with_min_x(split + 7.);
        let reset = std::mem::take(&mut self.first_frame);
        let chart_hit = chart::show(ui, graph, &s.hands, records, &mut self.in_bb);
        levels(ui, stakes, s, reset);
        let row_hit = list(ui, hands, s, records, reset);

        let pre = format!(
            "Preflop    ·    Called or raised  {} / {count}     ·     Raised  {} / {count}",
            s.voluntary, s.raised
        );
        heading(ui, bottom - vec2(0., 75.), pre, 14., TEXT);
        right(
            ui,
            r.right_bottom() - vec2(0., 75.),
            "Each hand counts once. Blind posts alone don’t count.",
            14.,
            MUTED,
        );
        ui.painter()
            .hline(r.x_range(), r.bottom() - 53., Stroke::new(1., LINE));
        chart_hit.or(row_hit)
    }
}

fn dollars(cents: i64) -> String {
    let n = cents.unsigned_abs();
    format!("${}.{:02}", n / 100, n % 100)
}

fn sign(n: f64) -> &'static str {
    if n > 0. {
        "+"
    } else if n < 0. {
        "−"
    } else {
        ""
    }
}

fn usd(n: i64) -> String {
    format!("{}{}", sign(n as f64), dollars(n))
}

fn blinds(n: f64) -> String {
    let magnitude = n.abs();
    let amount = if magnitude != 0. && !(0.005..1e8).contains(&magnitude) {
        format!("{magnitude:.2e}")
    } else {
        format!("{magnitude:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    };
    format!("{}{amount}", sign(n))
}

pub(super) fn color(value: f64) -> Color32 {
    if value > 0. {
        MINT
    } else if value < 0. {
        CORAL
    } else {
        TEXT
    }
}

fn fitted(ui: &Ui, at: Pos2, value: String, mut font: FontId, col: Color32, width: f32) {
    let painter = ui.painter();
    let measured = painter
        .layout_no_wrap(value.clone(), font.clone(), col)
        .size()
        .x;
    font.size *= (width / measured).min(1.);
    painter.text(at, Align2::LEFT_CENTER, value, font, col);
}

fn metrics(ui: &Ui, r: Rect, s: &Report) {
    let items = [
        ("Net · USD", usd(s.net.cents), color(s.net.cents as f64)),
        (
            "Net · big blinds",
            format!("{} bb", blinds(s.net.bb)),
            color(s.net.bb),
        ),
        (
            "bb per 100 hands",
            blinds(s.net.bb * 100. / s.hands.len() as f64),
            TEXT,
        ),
        ("Whole table rake", dollars(s.rake), TEXT),
        ("Table jackpot fees", dollars(s.jackpot_fee), TEXT),
    ];
    let count = if s.jackpot_fee > 0 { 5 } else { 4 };
    let w = (r.width() + 10.) / count as f32;
    for (i, (title, value, col)) in items.into_iter().take(count).enumerate() {
        let p = r.min + vec2(w * i as f32, 68.);
        ui.painter()
            .rect_filled(Rect::from_min_size(p, vec2(w - 10., 75.)), 10, WELL);
        label(ui, p + vec2(14., 18.), title, 14., MUTED);
        readout(
            ui,
            Rect::from_min_size(p, vec2(w - 10., 75.)),
            ("recorded metric", i),
            || format!("{title}. {value}"),
        );
        fitted(ui, p + vec2(14., 47.), value, bold(23.), col, w - 38.);
    }
}

fn rows(
    ui: &mut Ui,
    area: Rect,
    reset: bool,
    height: f32,
    count: usize,
    mut draw: impl FnMut(&Ui, Rect, usize),
) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(area));
    child.shrink_clip_rect(area);
    let mut scroll = ScrollArea::vertical();
    if reset {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    scroll.show_rows(&mut child, height, count, |ui, visible| {
        for i in visible {
            let (_, row) = ui.allocate_space(vec2(area.width() - 8., height));
            draw(ui, row, i);
        }
    });
}

fn levels(ui: &mut Ui, r: Rect, s: &Report, reset: bool) {
    ui.painter().rect_filled(r, 10, WELL);
    let x = r.left() + 14.;
    let y = r.top() + 19.;
    let end = r.right() - 22.;
    let title = format!("Blinds · USD  ({})", s.levels.len());
    heading(ui, pos2(x, y), title, 14., TEXT);
    for (offset, title) in [(252., "Hands"), (115., "Net · USD"), (0., "Net · bb")] {
        right(ui, pos2(end - offset, y), title, 13., MUTED);
    }
    let area = r.with_min_y(y + 15.).with_max_y(r.bottom() - 34.);
    rows(ui, area, reset, 26., s.levels.len(), |ui, row, i| {
        let ((small, big), level) = &s.levels[i];
        let y = row.center().y;
        fitted(
            ui,
            pos2(x, y),
            format!("{} / {}", dollars(*small), dollars(*big)),
            FontId::proportional(14.),
            TEXT,
            end - 296. - x,
        );
        right(ui, pos2(end - 252., y), level.hands, 14., TEXT);
        right(
            ui,
            pos2(end - 115., y),
            usd(level.net.cents),
            14.,
            color(level.net.cents as f64),
        );
        right(
            ui,
            pos2(end, y),
            blinds(level.net.bb),
            14.,
            color(level.net.bb),
        );
    });
    label(
        ui,
        pos2(x, r.bottom() - 17.),
        "Each hand uses its own big blind. Larger blinds mean more dollars per bb.",
        13.,
        MUTED,
    );
}

fn list(ui: &mut Ui, r: Rect, s: &Report, records: &[Record], reset: bool) -> Option<Hit> {
    ui.painter().rect_filled(r, 10, WELL);
    let x = r.left() + 14.;
    let y = r.top() + 20.;
    heading(ui, pos2(x, y), "Hands in file order", 17., TEXT);
    label(
        ui,
        pos2(x, y + 25.),
        "Select a row or chart point to replay the hand.",
        14.,
        MUTED,
    );
    let end = r.right() - 32.;
    label(ui, pos2(x, y + 55.), "Hand / big blind", 13., MUTED);
    for (offset, title) in [(112., "Net · USD"), (0., "Net · bb")] {
        right(ui, pos2(end - offset, y + 55.), title, 13., MUTED);
    }
    let mut selected = None;
    let area = r.shrink2(vec2(6., 7.)).with_min_y(y + 72.);
    rows(ui, area, reset, 39., s.hands.len(), |ui, row, i| {
        let entry = &s.hands[i];
        let hit = entry.hit;
        let b = super::hit(ui, row, ("replay result", hit.index));
        if b.clicked() {
            selected = Some(hit);
        }
        let fill = if b.hovered() || b.has_focus() {
            LINE
        } else {
            PANEL
        };
        ui.painter().rect_filled(row, 7, fill);
        let y = row.center().y;
        let id = hand_id(&records[hit.index]);
        heading(ui, pos2(x, y - 8.), id, 14., TEXT);
        label(
            ui,
            pos2(x, y + 9.),
            format!("{} BB", dollars(entry.blind)),
            12.,
            MUTED,
        );
        let col = color(entry.delta.bb);
        right(ui, pos2(end - 112., y), usd(entry.delta.cents), 14., col);
        right(ui, pos2(end, y), blinds(entry.delta.bb), 14., col);
        right(ui, pos2(row.right() - 5., y), "›", 19., MUTED);
    });
    selected
}
