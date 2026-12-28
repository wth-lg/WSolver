//! A private draft for one replay step. The quote has no grade or Study handoff.
mod lesson;
use super::*;
use history::review::fees::{Quote, RANGE_LIMIT, River};

pub(super) struct Panel {
    river: Result<River, &'static str>,
    stakes: String,
    input: [String; 3],
    result: Option<Result<Quote, &'static str>>,
    focus: bool,
    entry: Option<Id>,
    lesson: Option<lesson::Lesson>,
}

fn cash(cents: i64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

fn ev(cents: f64) -> String {
    let sign = if cents < 0. {
        "−"
    } else if cents > 0. {
        "+"
    } else {
        ""
    };
    if cents != 0. && cents.abs() < 0.01 {
        return format!("{sign}<$0.0001");
    }
    let digits = if cents.fract() == 0. { 2 } else { 4 };
    format!("{sign}${:.*}", digits, cents.abs() / 100.)
}

pub(super) fn entry(ui: &mut Ui, r: Rect, hand: &Hand, index: usize) -> Option<Panel> {
    // At a larger table offer a price only at the actual final decision.
    let spot = River::at(hand, index);
    if hand.players.len() > 2 && spot.is_err() {
        return None;
    }
    let name = "Compare river price";
    let response = button_response(ui, r, name, None);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    // Wait until the replay layer accepts focus again after the modal closes.
    if ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.data_mut(|d| d.remove_temp::<()>(response.id)).is_some()
    {
        response.request_focus();
    }
    (response.clicked() && !repeating(ui)).then(|| Panel {
        river: spot,
        stakes: stakes(hand),
        input: Default::default(),
        result: None,
        focus: true,
        entry: Some(response.id),
        lesson: None,
    })
}

fn stakes(hand: &Hand) -> String {
    format!(
        "USD   ·   {} / {}   ·   {} dealt, 2 on river",
        cash(hand.small_blind),
        cash(hand.big_blind),
        hand.players.len()
    )
}

impl Panel {
    pub fn show(&mut self, ctx: &Context) -> bool {
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        let modal = Modal::new(Id::unique("river price"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| self.content(ui));
        if modal.inner || modal.should_close() {
            if let Some(entry) = self.entry {
                ctx.data_mut(|d| d.insert_temp(entry, ()));
            }
            return true;
        }
        false
    }

    fn content(&mut self, ui: &mut Ui) -> bool {
        if let (Some(question), Ok(river), Some(Ok(quote))) =
            (&mut self.lesson, &self.river, &self.result)
        {
            match question.show(ui, river, quote) {
                lesson::Step::Edit => {
                    self.lesson = None;
                    ui.ctx().request_discard("Edit this example");
                }
                lesson::Step::Close => return true,
                lesson::Step::Stay => {}
            }
            return false;
        }
        let (_, r) = ui.allocate_space(vec2(760., if self.river.is_ok() { 548. } else { 138. }));
        let at = |x, y, w, h| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
        let line = |ui: &mut Ui, y, text: &str| fit(ui, at(0., y, 760., 22.), text, 14., MUTED);
        heading(ui, r.min + vec2(0., 15.), "River call price", 23., TEXT);
        readout(ui, at(0., 0., 340., 30.), "fee title", || {
            "River call price".into()
        });
        line(
            ui,
            35.,
            "Use your own range and rake rule. No site preset, extra fees, opponent reveal or solver grade.",
        );
        match &self.river {
            Err(reason) => {
                fit(ui, at(0., 72., 760., 26.), reason, 17., GOLD);
                line(
                    ui,
                    106.,
                    "Choose a USD river that began heads-up, where the bet or call puts a player all-in.",
                );
            }
            Ok(spot) => {
                cards(ui, at(0., 72., 385., 92.), spot);
                receipt(ui, at(390., 72., 370., 92.), spot, &self.stakes);
                let (changed, enter) = fields(ui, r, &mut self.input, self.focus);
                if changed {
                    self.result = None;
                }
                line(
                    ui,
                    253.,
                    "Count only hands that reach this bet. Later weights replace earlier ones. We remove the board and your cards.",
                );
                let compare = button(ui, at(0., 290., 160., 36.), "Compare prices", Some(MINT));
                if (compare || enter) && !self.focus && !repeating(ui) {
                    let [hands, rate, cap] = &self.input;
                    self.result = Some(spot.compare(hands, rate, cap));
                }
                let hint = "Fold = $0. Call EV is your average payout minus this call.";
                label(ui, r.min + vec2(180., 308.), hint, 15., TEXT);
                readout(ui, at(180., 290., 570., 36.), "ev basis", || hint.into());
                match &self.result {
                    Some(Ok(q)) => results(ui, at(0., 345., 760., 133.), q),
                    Some(Err(msg)) => {
                        fit(ui, at(0., 362., 760., 30.), msg, 16., GOLD);
                    }
                    None => {
                        line(
                            ui,
                            356.,
                            "Any unmatched bet goes back to the bettor. Only the contested pot is subject to rake.",
                        );
                        line(
                            ui,
                            386.,
                            "Each hand has weight 1 unless you add a weight from 0 to 1 after a colon (up to six decimal places).",
                        );
                        line(
                            ui,
                            416.,
                            "We check every legal combination. Win and tie payouts include your call. Expected value (EV) deducts it.",
                        );
                    }
                }
                line(
                    ui,
                    494.,
                    "No flop, no rake. Round the fee on the contested pot to the nearest cent (half to even), then cap once.",
                );
                line(
                    ui,
                    520.,
                    &format!(
                        "For ties, seat {} gets any odd cent here as the first active seat left of the button.",
                        spot.first_seat
                    ),
                );
            }
        }
        self.focus = false;
        button(ui, at(608., 0., 152., 34.), "Back to Review", None) && !repeating(ui)
    }
}

fn fields(ui: &mut Ui, r: Rect, input: &mut [String; 3], focus: bool) -> (bool, bool) {
    let mut changed = false;
    let mut enter = false;
    for (i, (x, w, title, hint)) in [
        (
            0.,
            420.,
            "Opponent hands at this bet",
            "e.g. 88, AJs:0.5, 6s5s",
        ),
        (436., 142., "Rake rate (%)", "0 to 100"),
        (594., 166., "Cap (USD)", "Dollars and cents"),
    ]
    .into_iter()
    .enumerate()
    {
        let name = ui
            .new_child(
                UiBuilder::new()
                    .max_rect(rect(r.left() + x, r.top() + 183., w, 20.))
                    .layout(Layout::left_to_right(Align::Center)),
            )
            .label(RichText::new(title).strong())
            .id;
        let id = ui.make_persistent_id(("fee field", i));
        if focus {
            TextEdit::store_state(ui.ctx(), id, Default::default());
        }
        let field = ui
            .put(
                rect(r.left() + x, r.top() + 209., w, 36.),
                TextEdit::singleline(&mut input[i])
                    .id(id)
                    .font(FontId::proportional(16.))
                    .char_limit(if i == 0 { RANGE_LIMIT + 1 } else { 13 })
                    .margin(Margin::symmetric(9, 8))
                    .hint_text(hint),
            )
            .labelled_by(name);
        if focus && i == 0 {
            field.request_focus();
        }
        changed |= field.changed();
        enter |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    }

    (changed, enter)
}

fn receipt(ui: &Ui, receipt: Rect, spot: &River, stakes: &str) {
    ui.painter().rect_filled(receipt, 9, WELL);
    let prices = [
        stakes.to_owned(),
        format!("Pot {}   +   Call {}", cash(spot.pot), cash(spot.call)),
        format!(
            "Refund {}   ·   Contested pot {}",
            cash(spot.refund),
            cash(spot.contested)
        ),
    ];
    for (i, text) in prices.iter().enumerate() {
        let p = receipt.min + vec2(13., 19. + 27. * i as f32);
        if i == 1 {
            heading(ui, p, text, 16., TEXT);
        } else {
            label(ui, p, text, 14., MUTED);
        }
    }
    readout(ui, receipt, "call amounts", || prices.join(". "));
}

fn cards(ui: &mut Ui, r: Rect, s: &River) {
    let who = format!("You · Seat {}", s.hero_seat);
    for (cards, x, title) in [
        (s.board.as_slice(), 0., "Board"),
        (&s.hero, 286., who.as_str()),
    ] {
        label(ui, r.min + vec2(x, 10.), title, 14., MUTED);
        for (i, &c) in cards.iter().enumerate() {
            card(
                ui,
                rect(r.left() + x + 52. * i as f32, r.top() + 27., 46., 61.),
                c,
            );
        }
    }
    readout(ui, r, "river cards", || {
        format!(
            "Board {}. {who} {}",
            card_names(&s.board),
            card_names(&s.hero)
        )
    });
}

fn results(ui: &mut Ui, r: Rect, q: &Quote) {
    let summary = ["Win", "Tie", "Lose"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let pct = q.percent[i];
            let share = if pct > 0. && pct < 0.005 {
                "<0.01%".into()
            } else if pct > 99.995 && pct < 100. {
                ">99.99%".into()
            } else {
                format!("{pct:.2}%")
            };
            format!("{name}  {}  ({share})", q.counts[i])
        })
        .collect::<Vec<_>>()
        .join("     ·     ");
    let title = format!("Hands  ·  weighted chances      {summary}");
    label(ui, r.min + vec2(0., 10.), &title, 15., TEXT);
    readout(ui, r.with_max_y(r.top() + 22.), "hand outcomes", || {
        title.clone()
    });
    let headers = [
        "Assumption",
        "Rake",
        "Win payout",
        "Tie payout",
        "Call EV vs fold",
    ];
    let x = [14., 152., 272., 430., 590.];
    for (name, left) in headers.into_iter().zip(x) {
        label(ui, r.min + vec2(left, 43.), name, 14., MUTED);
    }
    for (i, (name, fee, p)) in [("No rake", 0, &q.free), ("Capped rake", q.fee, &q.capped)]
        .into_iter()
        .enumerate()
    {
        let row = rect(r.left(), r.top() + 58. + 39. * i as f32, r.width(), 36.);
        ui.painter().rect_filled(row, 6, WELL);
        let values = [
            name.to_owned(),
            cash(fee),
            cash(p.pot),
            cash(p.split),
            ev(p.ev_cents),
        ];
        for (j, (text, left)) in values.iter().zip(x).enumerate() {
            let color = if j != 4 || p.ev_cents == 0. {
                TEXT
            } else if p.ev_cents > 0. {
                MINT
            } else {
                CORAL
            };
            heading(ui, row.min + vec2(left, 18.), text, 16., color);
        }
        readout(ui, row, ("fee outcome", i), || {
            headers
                .into_iter()
                .zip(&values)
                .map(|(a, b)| format!("{a} {b}"))
                .collect::<Vec<_>>()
                .join(". ")
        });
    }
}
