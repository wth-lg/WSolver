//! Filter individual grades before totalling a group.
use super::*;

pub(super) fn caption(loss: Loss) -> &'static str {
    match loss {
        Loss::All => "Loss filter",
        Loss::Graded => "Graded only",
        Loss::Ungraded => "Ungraded only",
        Loss::Tenth => "Loss ≥ 0.1 bb",
        Loss::Half => "Loss ≥ 0.5 bb",
        Loss::One => "Loss ≥ 1 bb",
    }
}

pub(super) fn choose(ui: &mut Ui, r: Rect, page: &Page) -> Option<Loss> {
    let p = r.min;
    let at = |x, y| p + vec2(x, y);
    heading(ui, at(0., 17.), "Which decisions count?", 23., TEXT);
    if button(
        ui,
        rect(p.x + 643., p.y, 157., 34.),
        "Back to patterns",
        None,
    ) && !repeating(ui)
    {
        return Some(page.loss);
    }
    fit(
        ui,
        rect(p.x, p.y + 45., 800., 28.),
        &page.description,
        15.,
        MUTED,
    );
    label(ui, at(0., 99.), "Show decisions", 17., TEXT);
    label(
        ui,
        at(0., 291.),
        "Or set a minimum loss for each decision",
        17.,
        TEXT,
    );
    for (i, (loss, count)) in Loss::OPTIONS.into_iter().zip(page.data.by_loss).enumerate() {
        let x = (i % 3) as f32 * 270.;
        let y = if i < 3 { 124. } else { 316. };
        let tile = rect(p.x + x, p.y + y, 260., 126.);
        let active = page.loss == loss;
        let name = if loss == Loss::All {
            "All decisions"
        } else {
            caption(loss)
        };
        let quantity = if count == 1 {
            "1 decision".into()
        } else {
            format!("{count} decisions")
        };
        ui.painter()
            .rect_filled(tile, 10, if active { rgb(23, 56, 61) } else { WELL });
        heading(
            ui,
            tile.min + vec2(16., 28.),
            &quantity,
            18.,
            if active { MINT } else { TEXT },
        );
        let note = [
            "Include every recorded choice",
            "Include zero loss",
            "Include skipped choices",
            "At least one tenth of a blind",
            "At least half a big blind",
            "At least one big blind",
        ][i];
        label(ui, tile.min + vec2(16., 56.), note, 14., MUTED);
        let b = keyed_button(
            ui,
            rect(tile.left() + 14., tile.top() + 78., 232., 34.),
            name,
            active.then_some(MINT),
            ("loss filter", i),
        );
        b.widget_info(|| {
            WidgetInfo::selected(
                Role::Button,
                true,
                active,
                format!("{name}. {quantity}. {note}"),
            )
        });
        if b.clicked() && !repeating(ui) {
            return Some(loss);
        }
    }
    label(
        ui,
        at(0., 474.),
        "EV loss estimates the value given up under your ranges and bet sizes. Only grades that met the target count.",
        14.,
        TEXT,
    );
    label(
        ui,
        at(0., 502.),
        "Thresholds use full precision before rounding. A choice without a grade has no estimated loss.",
        14.,
        MUTED,
    );
    None
}
