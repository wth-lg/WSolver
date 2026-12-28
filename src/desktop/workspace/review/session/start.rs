//! The entry page reads the active replay. Opening a copy or building a
//! selection always requires the corresponding button.
use super::*;

pub(super) struct Page {
    pub whole: Rect,
    pub matches: Rect,
    pub sample: bool,
    pub browse: bool,
}

pub(super) fn draw(
    ui: &Ui,
    r: Rect,
    selected: Option<(usize, &Record)>,
    source: Source,
    filter: &filter::Filter,
    queue: &Queue,
    total: usize,
) -> Page {
    let at = |x, y| r.min + vec2(x, y);
    let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    let shown = filter.hits.len();
    let examples = source == Source::Examples;
    let top = area(0., 58., 800., 183.);
    ui.painter().rect_filled(top, 13, WELL);
    let (title, info, help) = if let Some((index, record)) = selected {
        if let Outcome::Replayed { hand } = &record.outcome
            && let Some(cards) = hero_cards(hand)
        {
            readout(ui, area(613., 103., 148., 92.), "Session cards", || {
                format!("Your cards, {}", card_names(&cards))
            });
            for (i, c) in cards.into_iter().enumerate() {
                card(ui, area(613. + i as f32 * 80., 103., 68., 92.), c);
            }
        }
        let review = record.review.as_ref().expect("selected replay");
        let n = review
            .decisions
            .iter()
            .enumerate()
            .filter(|(i, d)| selection::exclusion(filter, queue, index, *i, d).is_none())
            .count();
        let count = if n == 1 {
            "1 decision to model".to_owned()
        } else {
            format!("{n} decisions to model")
        };
        (
            format!("{}   ·   {count}", hand_id(record)),
            "Follow one hand",
            if n == 0 {
                "There are no choices to grade here. Open Whole hand to see which actions were skipped and why."
            } else {
                "Give each player a range of possible hands at the start of each street. Choose which decisions to grade."
            },
        )
    } else {
        (
            "No hand selected".into(),
            "Pick a hand to review",
            "Close Session and select a hand that replayed successfully. Try clearing the filters if the list is empty.",
        )
    };
    readout(ui, area(22., 72., 540., 106.), "Session selection", || {
        format!("{title}. {info}. {help}")
    });
    label(ui, at(22., 85.), title, 15., MINT);
    heading(ui, at(22., 116.), info, 23., TEXT);
    paragraph(ui, area(22., 139., 535., 47.), help, TEXT);
    let whole = area(22., 187., 158., 36.);

    let left = area(0., 257., 392., 220.);
    let right = area(408., 257., 392., 220.);
    for panel in [left, right] {
        ui.painter().rect_filled(panel, 13, WELL);
    }
    let (eyebrow, lead, guide) = if examples {
        (
            "Guided example",
            "Try five questions",
            "The ranges are ready. After loading, choose Grade session to see how three decisions score and why two are skipped.",
        )
    } else {
        (
            "Saved copies",
            "Resume a session",
            "Open an earlier copy, or choose Queue only to bring its questions into the hands you have open.",
        )
    };
    label(ui, at(22., 287.), eyebrow, 15., GOLD);
    heading(ui, at(22., 319.), lead, 20., TEXT);
    paragraph(ui, area(22., 344., 348., 70.), guide, TEXT);
    let action = area(22., 419., 190., 38.);
    let sample = examples && button(ui, action, "Load sample queue", Some(MINT)) && !repeating(ui);
    let saved = if examples {
        area(383., 0., 159., 34.)
    } else {
        action
    };
    let browse = button(ui, saved, "Open saved copy", None) && !repeating(ui);

    label(
        ui,
        at(430., 287.),
        if total == 1 && shown == 1 {
            "1 hand shown".to_owned()
        } else {
            format!("{shown} of {total} shown")
        },
        15.,
        BLUE,
    );
    heading(ui, at(430., 319.), "Compare similar decisions", 20., TEXT);
    paragraph(
        ui,
        area(430., 344., 343., 70.),
        if shown == 0 {
            "No hands match right now. Go back to Review to change the filters or load another hand list."
        } else {
            "Find decisions on the same street across the hands shown in Review. Preview which ones qualify before adding them."
        },
        TEXT,
    );
    let matches = area(430., 419., 158., 38.);
    Page {
        whole,
        matches,
        sample,
        browse,
    }
}
