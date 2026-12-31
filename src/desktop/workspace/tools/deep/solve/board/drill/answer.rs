use super::super::super::result::price;
use super::*;

pub(super) fn title(signal: Signal) -> (&'static str, Color32) {
    match signal {
        Signal::Ahead => ("Ahead", MINT),
        Signal::Behind => ("Behind", CORAL),
        Signal::Close => ("Close", GOLD),
        Signal::Limited => ("Limited", GOLD),
    }
}

pub(super) fn show(
    ui: &Ui,
    b: Rect,
    q: &Question,
    chosen: usize,
    node: Node<'_>,
    actions: &[Move],
    n: u32,
) {
    let at = |y| b.min + vec2(0., y);
    let result = q.assess(chosen);
    let signal = result.as_ref().map_or(Signal::Limited, |r| r.signal);
    let (grade, color) = title(signal);
    let answer = format!("You chose {}", prices::name(node, actions[chosen]));
    heading(ui, at(14.), grade, 23., color);
    heading(ui, at(57.), &answer, 17., TEXT);
    let Ok(item) = result else {
        let text = "This hand did not have support in both checks. No grade.";
        paragraph(ui, b.with_min_y(b.top() + 115.), text, MUTED);
        readout(ui, b, "board grade", || {
            format!("{grade}. {answer}. {text}")
        });
        return;
    };
    let how = format!(
        "Your move minus {}",
        prices::name(node, actions[item.other])
    );
    label(ui, at(88.), &how, 15., MUTED);
    let mut description = format!("{grade}. {answer}. {how}.");
    for (j, gap) in item.gaps.iter().enumerate() {
        let row = rect(b.left(), b.top() + 121. + 64. * j as f32, b.width(), 57.);
        ui.painter().rect_filled(row, 9, WELL);
        let block = format!("Set {}", j + 1);
        let value = format!("{} bb", price(gap.ticks / 2.));
        let error = gap.error.map_or("Unknown error".into(), |e| {
            format!("Error {:.4} bb", e / 2.)
        });
        label(ui, row.left_center() + vec2(14., 0.), &block, 15., MUTED);
        heading(ui, row.left_center() + vec2(94., 0.), &value, 17., TEXT);
        right(ui, row.right_center() - vec2(14., 0.), &error, 14., MUTED);
        description.push_str(&format!(" {block}. {value}. {error}."));
    }
    let note = match signal {
        Signal::Ahead => {
            "Your choice beat every other move by more than two standard errors in both sets."
        }
        Signal::Behind => {
            "The other move did better by more than two standard errors in both sets."
        }
        Signal::Close => "The order changed or a gap was within two standard errors. No grade.",
        Signal::Limited => {
            "There were too few effective deals to rely on the difference. No grade."
        }
    };
    let scope = format!("{n} draws per set. Both use the same trained strategy.");
    paragraph(ui, b.with_min_y(b.top() + 267.), note, TEXT);
    paragraph(ui, b.with_min_y(b.top() + 334.), &scope, MUTED);
    readout(ui, b.with_max_y(b.bottom() - 54.), "board grade", || {
        format!("{description} {note} {scope}")
    });
}
