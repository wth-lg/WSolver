use super::*;
pub(super) fn display(bp: u16) -> String {
    format!("{}%", f64::from(bp) / 100.)
}
pub(super) fn show(ui: &mut Ui, a: Rect, d: &mut FlopStudy) -> bool {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    heading(
        ui,
        row(0., 30.).left_center(),
        "When should it stop?",
        21.,
        TEXT,
    );
    label(
        ui,
        row(44., 24.).left_center(),
        "Maximum training rounds",
        15.,
        MUTED,
    );
    resources::buttons(
        ui,
        row(75., 39.),
        &[
            (8, "8"),
            (32, "32"),
            (64, "64"),
            (128, "128"),
            (256, "256"),
            (512, "512"),
        ],
        &mut d.rounds,
    );
    label(
        ui,
        row(136., 24.).left_center(),
        "Stop early at a local gap of",
        15.,
        MUTED,
    );
    resources::buttons(
        ui,
        row(167., 39.),
        &[
            (None, "Off"),
            (Some(500), "5%"),
            (Some(100), "1%"),
            (Some(50), "0.5%"),
            (Some(10), "0.1%"),
            (Some(1), "0.01%"),
        ],
        &mut d.goal_bp,
    );
    let title = if let Some(bp) = d.goal_bp {
        format!("{} rounds or {} of the pot", d.rounds, display(bp))
    } else {
        format!("All {} rounds", d.rounds)
    };
    heading(ui, row(234., 25.).left_center(), &title, 17., MINT);
    let note = if d.goal_bp.is_some() {
        "Every eight rounds and at the end, the solver checks what each player could gain by adapting. It stops if the average gain is low enough. A small target can take longer than the round limit allows."
    } else {
        "The solver measures the gap once at the end. More rounds give it longer to learn, but the gap can rise or fall. HS-15 and HS-30 use your round limit from the start."
    };
    paragraph(ui, row(282., 119.), note, MUTED);
    readout(ui, a, "early stop", || format!("{title}. {note}"));
    button(
        ui,
        a.with_min_y(a.bottom() - 44.),
        "Back to settings",
        Some(MINT),
    ) || key(ui, Key::Escape)
}
