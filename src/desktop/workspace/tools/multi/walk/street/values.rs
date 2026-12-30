//! Expected net winnings if every player follows the kept strategy.
use super::*;
use wsolver::three::physical::StreetCard;

fn amount(v: Option<[f64; 3]>, seat: usize) -> String {
    v.map_or_else(|| "—".into(), |a| net_bb(a[seat] / 100.))
}

pub(super) fn headline(ui: &Ui, r: Rect, data: &StreetReport, seat: &mut usize) -> String {
    let w = (r.width() + 6.) / 3.;
    for i in 0..3 {
        let tab = rect(r.left() + w * i as f32, r.top(), w - 6., r.height());
        let text = format!("Seat {}   {} bb", i + 1, amount(data.net, i));
        let response = hit(ui, tab, ("compare net", i));
        if response.clicked() {
            *seat = i;
            ui.ctx().request_discard("Compare a different seat");
        }
        let tint = nav_tab(ui, &response, &text, *seat == i);
        ui.painter()
            .text(tab.center(), Align2::CENTER_CENTER, text, bold(15.), tint);
    }
    format!(
        "Net from the start, following all future moves. Green is above Seat {}’s average, red below.",
        *seat + 1
    )
}

pub(super) fn detail(row: &StreetCard, seat: usize) -> String {
    format!(
        "Seat {}   {} bb     ·     Card chance   {}",
        seat + 1,
        amount(row.net, seat),
        grid::rate(row.probability)
    )
}

pub(super) fn summary(row: &StreetCard) -> String {
    let [a, b, c] = [0, 1, 2].map(|s| amount(row.net, s));
    format!("Seat 1   {a} bb     ·     Seat 2   {b} bb     ·     Seat 3   {c} bb")
}

pub(super) struct Scale {
    seat: usize,
    average: f64,
    span: f64,
}

impl Scale {
    pub(super) fn new(data: &StreetReport, seat: usize) -> Self {
        let average = data.net.map_or(0., |a| a[seat]);
        let span = data
            .rows
            .iter()
            .filter_map(|r| r.net)
            .map(|a| (a[seat] - average).abs())
            .fold(0.05, f64::max);
        Self {
            seat,
            average,
            span,
        }
    }
    pub(super) fn tile(&self, row: &StreetCard) -> (String, Color32, String) {
        let Some(v) = row.net else {
            return (
                "—".into(),
                WELL,
                "No deals take this line on this card.".into(),
            );
        };
        let n = v[self.seat];
        let delta = n - self.average;
        let color = if delta > 0. {
            rgb(26, 98, 88)
        } else {
            rgb(121, 55, 61)
        };
        let bg = if delta.abs() < 0.05 {
            WELL
        } else {
            WELL.lerp_to_gamma(color, (delta.abs() / self.span).sqrt() as f32)
        };
        let net = n / 100.;
        let label = if net.abs() < 0.005 {
            "0.00".into()
        } else if net.abs() >= 10000. {
            format!("{net:+.0e}")
        } else if net.abs() >= 100. {
            format!("{net:+.0}")
        } else {
            format!("{net:+.2}")
        };
        (
            label,
            bg,
            format!(
                "{}. {} bb vs average. {}",
                detail(row, self.seat),
                net_bb(delta / 100.),
                summary(row)
            ),
        )
    }
}
