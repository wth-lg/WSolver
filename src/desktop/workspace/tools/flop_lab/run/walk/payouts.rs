use super::*;
use wsolver::table::turn::Chips;

pub(super) fn show(
    ui: &mut Ui,
    a: Rect,
    line: &Line,
    c: Chips,
    names: [&str; 2],
    choice: &mut usize,
) -> bool {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    let bb = f64::from(c.blind);
    let at = line.node();
    let pots = at.pots().unwrap();
    let fold = at.live_mask().count_ones() == 1;
    let title = if fold {
        format!("{} wins", names[at.live_mask().trailing_zeros() as usize])
    } else if line.board().len() == 5 {
        "Showdown".into()
    } else {
        "Betting complete".into()
    };
    let total = format!("{:.2} bb in the pot", pots.total() as f64 / bb);
    heading(ui, row(0., 28.).left_center(), &title, 22., TEXT);
    heading(ui, row(41., 27.).left_center(), &total, 20., MINT);
    let mut note = format!("{title}. {total}. ");
    if let Some((i, x)) = pots.uncalled {
        let value = format!(
            "{:.2} bb returned uncalled to {}",
            f64::from(x) / bb,
            names[i]
        );
        label(ui, row(90., 34.).left_center(), &value, 16., TEXT);
        note.push_str(&format!("{value}. "));
    }
    let mut strengths = [1, 1];
    if !fold {
        let ask = "The hands are hidden. Try a possible outcome.";
        label(ui, row(81., 24.).left_center(), ask, 15., MUTED);
        let w = (a.width() - 12.) / 3.;
        for (i, label) in [names[0], "Split pot", names[1]].into_iter().enumerate() {
            let b = rect(a.left() + i as f32 * (w + 6.), a.top() + 116., w, 38.);
            if button(ui, b, label, (i == *choice).then_some(MINT))
                || key(ui, [Key::Num1, Key::Num2, Key::Num3][i])
            {
                *choice = i;
                ui.ctx().request_discard("Compare winners");
            }
        }
        let selected = match *choice {
            0 => format!("{} wins", names[0]),
            2 => format!("{} wins", names[1]),
            _ => "Split pot".to_owned(),
        };
        note.push_str(&format!("{ask} {selected}. "));
        strengths = [[2, 1], [1, 1], [1, 2]][*choice];
    }
    let net = line.hand_net(strengths).unwrap();
    let point = |y: f32, f: f32| pos2(a.left() + a.width() * f, a.top() + y);
    label(ui, point(185., 0.), "Player", 14., MUTED);
    for (x, t) in [(0.54, "Paid"), (0.776, "Received"), (1., "Net")] {
        right(ui, point(185., x), t, 14., MUTED);
    }
    let mut received = [0.; 2];
    for (i, &name) in names.iter().enumerate() {
        let paid = (f64::from(c.paid[i]) + f64::from(at.committed()[i])) / bb;
        let result = net[i] as f64 / bb;
        received[i] = paid + result;
        let y = 221. + 38. * i as f32;
        label(ui, point(y, 0.), name, 15., TEXT);
        right(ui, point(y, 0.54), format!("{paid:.2}"), 15., TEXT);
        right(
            ui,
            point(y, 0.776),
            format!("{:.2}", received[i]),
            15.,
            TEXT,
        );
        right(
            ui,
            point(y, 1.),
            format!("{result:+.2}"),
            15.,
            if net[i] < 0 { CORAL } else { MINT },
        );
        note.push_str(&format!(
            "{name} paid {paid:.2} bb, received {:.2} bb, net {result:+.2} bb. ",
            received[i]
        ));
    }
    let help = if !fold && *choice == 1 && pots.total() % 2 == 1 {
        let lucky = names[usize::from(received[1] > received[0])];
        format!(
            "{lucky} gets the extra chip on a split. Net includes the chips put in before the flop."
        )
    } else if fold {
        "Received includes any returned bet. Net subtracts all the chips each player put in, including those before the flop.".to_owned()
    } else {
        "Net counts the whole hand, including preflop. Chips paid by players who folded also go to the winner.".to_owned()
    };
    paragraph(ui, row(302., 94.), &help, MUTED);
    readout(ui, a, "settlement", || format!("{note}{help}"));
    button(ui, a.with_min_y(a.bottom() - 44.), "Start over", Some(MINT)) || key(ui, Key::R)
}
