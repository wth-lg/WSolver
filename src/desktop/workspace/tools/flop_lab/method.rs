use super::*;
use wsolver::postflop::update::{METHODS, Method};

pub(super) fn name(method: Method) -> &'static str {
    METHODS.iter().find(|m| m.0 == method).unwrap().1
}
pub(super) fn description(key: &str) -> &'static str {
    match key {
        "stock" => {
            "A discounted reference. It gives later strategies more weight and gradually forgets old mistakes."
        }
        "hs-15" => {
            "The weight on recent play changes with your round limit. HS-15 starts with less emphasis on new rounds than HS-30."
        }
        "hs-30" => {
            "Like HS-15, with more weight on the newest strategies at the start. The round limit affects the whole run."
        }
        "cfr-plus" => {
            "Forget a move’s accumulated regret when it falls below zero. Give later strategies linearly more weight."
        }
        "dcfr-plus" => {
            "A useful starting point. Focus on recent mistakes, set negative totals to zero and give later strategies more weight."
        }
        "dcfr" => {
            "Negative regret can carry over to the next round. Losses and missed gains fade at different rates."
        }
        "pcfr-plus" => {
            "Use the latest missed gains at each decision to predict the next update. Average with more weight on later rounds."
        }
        "pdcfr-plus" => {
            "Combine a local prediction with discounting. Older mistakes fade away and recent strategies carry more weight."
        }
        "half" => {
            "An experiment. Use half the local prediction of PCFR+ with the same weighting of past strategies."
        }
        _ => unreachable!("validated solve rule"),
    }
}
pub(super) fn show(ui: &mut Ui, a: Rect, d: &mut FlopStudy) -> bool {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    heading(
        ui,
        row(0., 29.).left_center(),
        "How should the solver learn?",
        21.,
        TEXT,
    );
    let prompt = "One method runs through all three streets. Each round compares a move with the other plays available.";
    paragraph(ui, row(42., 60.), prompt, MUTED);
    let width = (a.width() + 8.) / 3.;
    let keys = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ];
    for (i, &(_, title, k)) in METHODS.iter().enumerate() {
        let b = rect(
            a.left() + (i % 3) as f32 * width,
            a.top() + 103. + (i / 3) as f32 * 49.,
            width - 8.,
            41.,
        );
        if button(ui, b, title, (d.method == k).then_some(MINT)) || key(ui, keys[i]) {
            d.method = k.into();
            ui.ctx().request_discard("Select the rule");
        }
    }
    let info = description(&d.method);
    let title = METHODS.iter().find(|m| m.2 == d.method).unwrap().1;
    heading(ui, row(258., 24.).left_center(), title, 17., MINT);
    paragraph(ui, row(292., 78.), info, TEXT);
    let tip = "Compare the local gap on the same game and budget.";
    label(ui, row(373., 22.).left_center(), tip, 14., MUTED);
    readout(ui, a, "flop method", || {
        format!("{prompt} Selected {title}. {info} {tip}")
    });
    button(
        ui,
        a.with_min_y(a.bottom() - 44.),
        "Back to settings",
        Some(MINT),
    ) || key(ui, Key::Escape)
}
