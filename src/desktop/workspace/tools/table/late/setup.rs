use super::*;

pub(super) fn table(
    ui: &Ui,
    r: Rect,
    seat: usize,
    decision: Option<wsolver::table::streets::Node<'_>>,
) -> Option<usize> {
    scene(ui, r, seat, decision, decision.is_none())
}

pub(super) fn scene(
    ui: &Ui,
    r: Rect,
    seat: usize,
    decision: Option<wsolver::table::streets::Node<'_>>,
    selectable: bool,
) -> Option<usize> {
    let mut next = None;
    let mid = r.center();
    let size = r.size() - vec2(105., 70.);
    let felt = Rect::from_center_size(mid, size);
    let p = ui.painter();
    for (pad, col) in [
        (10., BG),
        (6., rgb(54, 83, 92)),
        (2., rgb(20, 65, 63)),
        (-9., rgb(23, 76, 73)),
    ] {
        let b = felt.expand(pad);
        p.rect_filled(b, (b.height() * 0.5) as u8, col);
    }
    p.text(
        mid - vec2(0., 12.),
        Align2::CENTER_CENTER,
        "POT",
        bold(13.),
        MINT,
    );
    p.text(
        mid + vec2(0., 13.),
        Align2::CENTER_CENTER,
        match decision {
            Some(n) => format!("{} bb", n.committed().iter().sum::<u32>() as f64 / 4.),
            None if seat == 0 => "1.5 bb".into(),
            None => "4 bb".into(),
        },
        bold(24.),
        TEXT,
    );
    let loc = [
        (-0.31, -0.49),
        (0.31, -0.49),
        (0.50, 0.),
        (0.31, 0.49),
        (-0.31, 0.49),
        (-0.50, 0.),
    ];
    let sb = if seat == 2 { "Fold" } else { "0.5 bb" };
    let state = [
        "Fold",
        "Fold",
        "Fold",
        if seat == 0 { "Dealer" } else { "2.5 bb" },
        sb,
        "1 bb",
    ];
    for (i, (x, y)) in loc.into_iter().enumerate() {
        let name = ["UTG", "HJ", "CO", "BTN", "SB", "BB"][i];
        let turn = 3 + seat == i;
        let fold = decision.map_or(state[i] == "Fold", |n| n.live_mask() & (1 << i) == 0);
        let center = mid + vec2(size.x * x, size.y * y);
        let b = Rect::from_center_size(center, vec2(88., 56.));
        let response = (i >= 3 && selectable).then(|| hit(ui, b, ("position", i)));
        if let Some(ref resp) = response {
            resp.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    turn,
                    format!("View from the {}", SEATS[i - 3]),
                )
            });
            if resp.clicked() {
                next = Some(i - 3);
            }
        }
        p.rect_filled(
            b,
            11,
            if turn {
                MINT
            } else if fold {
                WELL
            } else {
                rgb(37, 50, 68)
            },
        );
        outline(
            ui,
            b,
            11,
            if response.is_some_and(|r| r.has_focus() || r.hovered()) {
                TEXT
            } else if turn {
                MINT
            } else {
                LINE
            },
        );
        let col = if turn {
            INK
        } else if fold {
            MUTED
        } else {
            TEXT
        };
        p.text(
            center - vec2(0., 10.),
            Align2::CENTER_CENTER,
            name,
            bold(15.),
            col,
        );
        p.text(
            center + vec2(0., 11.),
            Align2::CENTER_CENTER,
            if turn {
                "You".to_string()
            } else if fold {
                "Fold".to_string()
            } else if let Some(n) = decision {
                format!("{} bb", n.committed()[i] as f64 / 4.)
            } else {
                state[i].to_string()
            },
            FontId::proportional(14.),
            col,
        );
        if i == 3 {
            let d = b.left_top() + vec2(2., 4.);
            p.circle_filled(d, 12., GOLD);
            p.text(d, Align2::CENTER_CENTER, "D", bold(14.), INK);
        }
    }
    next
}

pub(super) fn start(
    ui: &Ui,
    r: Rect,
    gap: f32,
    active: &mut usize,
    ready: bool,
    error: Option<&str>,
) -> bool {
    let seat = *active;
    let left = r.with_max_x(r.left() + r.width() * 0.505);
    let right = r.with_min_x(left.right() + gap);
    panel(ui, left);
    panel(ui, right);
    let a = left.shrink(22.);
    let b = right.shrink(24.);
    let run = button(
        ui,
        b.with_min_y(b.bottom() - 46.),
        if ready {
            "Back to charts"
        } else {
            "Train all three seats"
        },
        Some(MINT),
    );
    heading(ui, a.min + vec2(0., 15.), SEATS[seat], 25., TEXT);
    label(ui, a.min + vec2(0., 49.), LINES[seat], 16., MINT);
    if let Some(next) = table(
        ui,
        a.with_min_y(a.top() + 74.).with_max_y(a.bottom() - 80.),
        seat,
        None,
    ) {
        *active = next;
        ui.ctx().request_discard("Changed seat from the table");
    }
    let what = [
        "You act before the blinds. Open to 2.5 bb or fold. If both blinds fold, you win their 1.5 bb.",
        "You posted half a big blind. Add 2 bb to call, raise to 9 bb or fold. The big blind still gets to act.",
        "You posted 1 bb. Add 1.5 bb to call, raise to 9 bb or fold. A call takes you to the flop.",
    ][seat];
    paragraph(ui, a.with_min_y(a.bottom() - 55.), what, TEXT);
    heading(
        ui,
        b.min + vec2(0., 14.),
        "Play the last three seats",
        23.,
        TEXT,
    );
    let points = [
        (
            "Deal six hands",
            "Everyone gets two cards. The first three players always fold. Their cards stay out of the deck.",
        ),
        (
            "Learn through the flop",
            "Open to 2.5 bb. One raise to 9 bb is allowed. On the flop, check or bet half the pot. Facing a bet, call or fold.",
        ),
        (
            "Read the estimates",
            "Similar flops share a strategy. Turn and river check through. This simplified model can miss real-game moves.",
        ),
    ];
    let step = ((b.height() - 167.) / 3.).clamp(87., 118.);
    for (i, (title, text)) in points.iter().enumerate() {
        let top = b.top() + 54. + i as f32 * step;
        let dot = pos2(b.left() + 13., top + 10.);
        ui.painter().circle_filled(dot, 13., rgb(33, 69, 72));
        ui.painter()
            .text(dot, Align2::CENTER_CENTER, i + 1, bold(14.), MINT);
        let x = b.left() + 40.;
        heading(ui, pos2(x, top + 10.), title, 17., TEXT);
        paragraph(
            ui,
            rect(x, top + 28., b.right() - x, step - 26.),
            text,
            MUTED,
        );
    }
    let note = error.unwrap_or(if ready {
        "Your charts are ready. Switching seats reuses the same deals."
    } else {
        "Four workers   ·   1,048,576 training deals   ·   No rake"
    });
    paragraph(
        ui,
        b.with_min_y(b.bottom() - 93.).with_max_y(b.bottom() - 53.),
        note,
        if error.is_some() { GOLD } else { MUTED },
    );
    readout(ui, a, "seat information", || {
        format!("You are the {}. {}. {what}", SEATS[seat], LINES[seat])
    });
    readout(ui, b, "method", || {
        format!("{} {note}", points.map(|(_, s)| s).join(" "))
    });
    run
}
