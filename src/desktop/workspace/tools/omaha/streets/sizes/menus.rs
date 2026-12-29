use super::{Openings, Seat, Spot, percentages};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn plan(
    spot: &Spot,
    seat: Seat,
    sizes: &[u8],
    all: bool,
) -> Result<Openings, &'static str> {
    if all {
        Openings::subsets(&spot.game,seat,sizes).map_err(|reason| {
            if Openings::including_menu(&spot.game,seat,sizes).is_ok(){
                "Keep up to four prices including your existing bets. Use defaults to see a list that fits."
            }else{reason}
        })
    } else {
        Openings::including_menu(&spot.game, seat, sizes)
    }
}

pub(super) fn defaults(spot: &Spot, seat: Seat) -> Vec<u8> {
    let mut sizes = Vec::new();
    for pct in [100, 50, 25, 75] {
        sizes.push(pct);
        if plan(spot, seat, &sizes, true).is_err() {
            sizes.pop();
        }
    }
    sizes.sort_unstable();
    sizes
}

pub(super) fn preview(ui: &Ui, r: Rect, p: &Openings) {
    let total = p.candidates().len();
    let pool = p.candidates().last().unwrap();
    let count = pool.amounts.len();
    let title = format!("Compare all {total} menus");
    heading(ui, r.min + vec2(0., 14.), &title, 22., TEXT);
    let info = "Both players learn each game from the start. Only this opening changes.";
    label(ui, r.min + vec2(0., 43.), info, 14., MUTED);
    readout(ui, r.with_max_y(r.top() + 54.), "menu plan", || {
        format!("{title}. {info}")
    });
    let gap = 10.;
    let w = (r.width() + gap) / count as f32 - gap;
    for (j, bet) in p.candidates()[1..=count].iter().enumerate() {
        let card = rect(r.left() + j as f32 * (w + gap), r.top() + 67., w, 65.);
        ui.painter().rect_filled(card, 9, WELL);
        let chips = format!("{} chips", bet.chips);
        let pct = match bet.percentages.len() {
            1 => format!("{}% of pot", bet.percentages[0]),
            n => format!("{n} sizes"),
        };
        let is_current = p.candidates()[p.current()].amounts.contains(&bet.chips);
        if is_current {
            outline(ui, card, 9, BLUE)
        }
        let x = card.left() + 13.;
        heading(
            ui,
            pos2(x, card.top() + 20.),
            &chips,
            17.,
            if is_current { BLUE } else { TEXT },
        );
        label(ui, pos2(x, card.top() + 44.), &pct, 14., MUTED);
        readout(ui, card, ("bet", j), || {
            format!(
                "{chips} from {}. {}",
                percentages(&bet.percentages),
                if is_current { "In your game." } else { "" }
            )
        });
    }
    let original = if p.current() == 0 {
        "Your game starts with check only."
    } else {
        "Blue outlines mark bets in your game."
    };
    label(ui, r.min + vec2(0., 151.), original, 14., BLUE);
    let h = ((r.height() - 247.) / (count + 1) as f32).clamp(22., 47.);
    let mut detail = original.to_owned();
    for (k, title) in [
        "Check only",
        "One size",
        "Two sizes",
        "Three sizes",
        "All four · reference only",
    ]
    .into_iter()
    .enumerate()
    .take(count + 1)
    {
        let n = p
            .candidates()
            .iter()
            .filter(|c| c.amounts.len() == k)
            .count();
        let text = if n == 1 {
            "1 game".to_string()
        } else {
            format!("{n} games")
        };
        let y = r.top() + 174. + (k as f32 + 0.5) * h;
        label(ui, pos2(r.left(), y), title, 14., TEXT);
        let bar = rect(r.left() + 182., y - 4., r.width() - 280., 8.);
        ui.painter().rect_filled(bar, 4, LINE);
        let max = [1., 1., 2., 3., 6.][count];
        ui.painter().rect_filled(
            bar.with_max_x(bar.left() + bar.width() * n as f32 / max),
            4,
            MINT,
        );
        right(ui, pos2(r.right(), y), &text, 15., TEXT);
        detail += &format!(" {title}. {text}.");
    }
    let footer = if p.omitted().is_empty() {
        "Compare expected chips from the start. Check is always available. You can open any result with up to three sizes in the editor.".to_string()
    } else {
        format!(
            "Skipped bets below the minimum or rounded to zero · {}",
            percentages(p.omitted())
        )
    };
    let notes = r.with_min_y(r.bottom() - 54.);
    paragraph(ui, notes, &footer, MUTED);
    readout(ui, r.with_min_y(r.top() + 139.), "counts", || {
        format!("{detail} {footer}")
    });
}

pub(super) fn recover(
    ui: &Ui,
    r: Rect,
    spot: &Spot,
    seat: Seat,
    sizes: &[u8],
    reason: &str,
) -> Option<Vec<u8>> {
    let Ok(prices) = plan(spot, seat, sizes, false) else {
        super::warning(ui, r, reason);
        return None;
    };
    let current = &prices.candidates()[prices.current()];
    let count = prices
        .candidates()
        .iter()
        .filter(|c| c.amounts.len() == 1)
        .count();
    let title = format!("{count} prices in the pool");
    let lead = "Compare as many as four prices together. We keep your original bets and include each additional price only once.";
    heading(ui, r.min + vec2(0., 14.), &title, 22., TEXT);
    paragraph(ui, r.with_min_y(r.top() + 44.), lead, MUTED);
    let mut keep = Vec::new();
    for &pct in sizes {
        keep.push(pct);
        if plan(spot, seat, &keep, true).is_err() {
            keep.pop();
        }
    }
    let original = if current.amounts.is_empty() {
        "Check only".into()
    } else {
        format!("Bet {} chips", super::prices(current))
    };
    let additions = prices
        .candidates()
        .iter()
        .filter(|c| c.amounts.len() == 1 && !current.amounts.contains(&c.chips))
        .map(|c| c.chips.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let proposal = percentages(&keep);
    let mut summary = format!("{title}. {lead}");
    for (i, (name, value)) in [
        ("In your game", original),
        ("Additional prices", additions),
        ("Suggested test list", proposal),
    ]
    .into_iter()
    .enumerate()
    {
        let row = rect(r.left(), r.top() + 100. + 57. * i as f32, r.width(), 48.);
        ui.painter().rect_filled(row, 8, WELL);
        label(ui, row.left_center() + vec2(14., 0.), name, 15., MUTED);
        right(
            ui,
            row.right_center() - vec2(14., 0.),
            &value,
            15.,
            if i == 2 { MINT } else { TEXT },
        );
        summary += &format!(" {name}. {value}.");
    }
    let note =
        "This keeps the first prices that fit. To enter your own percentages, choose Test sizes.";
    paragraph(ui, r.with_min_y(r.top() + 282.), note, TEXT);
    readout(ui, r.with_max_y(r.bottom() - 54.), "fit pool", || {
        format!("{summary} {note}")
    });
    button(
        ui,
        rect(r.left(), r.bottom() - 42., 202., 42.),
        "Use suggested list",
        Some(MINT),
    )
    .then_some(keep)
}
