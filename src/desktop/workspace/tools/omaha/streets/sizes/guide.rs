use super::{Draft, Report, Study, Verdict, cards, name};
use crate::desktop::paint::*;
use chop_solver::cards::parse_board;
use eframe::egui::*;

const HELP: &str = "How to read this";

#[derive(Default)]
pub(super) struct Guide {
    example: bool,
    pot_bet: bool,
}

fn note(ui: &Ui, r: Rect, id: &str, title: &str, text: &str) {
    heading(ui, r.min + vec2(0., 10.), title, 17., TEXT);
    paragraph(ui, r.with_min_y(r.top() + 30.), text, MUTED);
    readout(ui, r, id, || format!("{title}. {text}"));
}

impl Study {
    pub(super) fn offer_guide(&mut self, ui: &Ui, r: Rect) {
        if self.transfer_error.is_none() && button(ui, r, HELP, None) {
            self.guide = Some(Guide {
                example: false,
                pot_bet: true,
            });
            ui.ctx().request_discard("Explain the bet comparison");
        }
    }

    pub(super) fn show_guide(&mut self, ui: &mut Ui) {
        let Some(guide) = self.guide.as_mut() else {
            return;
        };
        ui.disable();
        let guide_box = Modal::new(Id::unique("Read Omaha sizes"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(180))
            .show(ui.ctx(), |ui| {
                let (_, r) = ui.allocate_space(vec2(628., 510.));
                heading(
                    ui,
                    r.min + vec2(0., 17.),
                    if self.all {
                        "Compare menus"
                    } else {
                        "One bet for a range"
                    },
                    23.,
                    TEXT,
                );
                for (i, (title, example)) in [("Read results", false), ("Why bluff?", true)]
                    .into_iter()
                    .enumerate()
                {
                    let area = rect(r.right() - 255. + i as f32 * 132., r.top(), 123., 36.);
                    let active = guide.example == example;
                    let b = button_response(ui, area, title, active.then_some(BLUE));
                    b.widget_info(|| WidgetInfo::selected(Role::Tab, b.enabled(), active, title));
                    if b.clicked() {
                        guide.example = example;
                    }
                }
                let body = r.with_min_y(r.top() + 61.).with_max_y(r.bottom() - 51.);
                if guide.example {
                    guide.lesson(ui, body);
                } else if self.summary.as_ref().is_some_and(|s|s.open) {
                    let block=|i:f32|rect(body.left(),body.top()+i*96.,body.width(),84.);
                    note(ui,block(0.),"limit","How much can you give up?","Set Max cost as a share of the starting pot. We suggest the fewest bets we can place within that limit. You can change it without solving again.");
                    note(ui,block(1.),"example","Why call it an example?","We show the menu with the highest lower estimate at each count. If other menus could be just as good, select the row to see how many are close.");
                    note(ui,block(2.),"gain","What does one more size buy?","Gain compares the best menus at consecutive counts. They can have different bets. If the range includes zero, we cannot tell whether the extra size helps.");
                    note(ui,block(3.),"cost","How do we estimate the cost?","We compare the highest value possible with all prices to the lowest for this example, using best replies. All games shows every row. You can study up to three bets.");
                } else {
                    Guide::read(
                        ui,
                        body,
                        self.result.as_ref().and_then(|r| r.as_ref().ok()),
                        self.selected,
                        self.all,
                    );
                }
                if button(
                    ui,
                    rect(r.right() - 138., r.bottom() - 38., 138., 38.),
                    "Back to bets",
                    Some(MINT),
                ) {
                    ui.close();
                }
                label(
                    ui,
                    pos2(r.left(), r.bottom() - 19.),
                    "Esc to return to your game",
                    14.,
                    MUTED,
                );
            });
        if guide_box.should_close() {
            self.guide = None;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(HELP)));
            ui.ctx().request_discard("Back to the tested sizes");
        }
    }
}

impl Guide {
    fn read(ui: &Ui, body: Rect, report: Option<&Report>, selected: usize, all: bool) {
        let (focus, message) = if let Some(report) = report {
            let choice = &report.rows[selected].candidate;
            let focus = format!(
                "{}   ·   {}",
                name(choice, all),
                ["OOP", "IP"][report.seat as usize]
            );
            let message=match report.verdict() {
                            Verdict::Best(i)=>format!("{} leads. Even its lower value is above every other upper value. This applies only to the sizes, hands and rules you tested.",name(&report.rows[i].candidate,all)),
                            Verdict::Overlap=>"The estimates overlap. Another run with a smaller gap goal and enough rounds may separate the sizes. They may also be worth the same.".into(),
                            Verdict::Provisional=>"At least one game missed its goal. Select a row to see where it stopped. Try more rounds if the work limit allows it.".into(),
                            Verdict::Incomplete=>"At least one game is missing. Select that row for the reason. Try fewer hands or fewer rounds if it exceeded the work limit.".into(),
                        };
            (focus, message)
        } else if all {
            ("What changes between games?".into(),"Test all combinations of your current and requested bets, up to four chip prices. A slash separates bets in the same game. Both players learn each game from scratch.".into())
        } else {
            ("What changes between games?".into(),"Only the opening options change. Each bet gets its own game. Full menu offers the original sizes together. Both players learn each game from scratch.".into())
        };
        let block = |i: f32| rect(body.left(), body.top() + i * 96., body.width(), 84.);
        note(ui, block(0.), "status", &focus, &message);
        note(
            ui,
            block(1.),
            "value",
            "Expected value (EV)",
            "The dot is the average chips earned across the player’s hands from the start. The vertical mark is your original game. A gain means the option helps the range, even if some hands check.",
        );
        note(
            ui,
            block(2.),
            "rate",
            "How often the player bets",
            "Count bets at any price when the player can open. IP can open only after OOP checks. EV still counts every line. A dash means no bet was available or the player never got to choose.",
        );
        note(
            ui,
            block(3.),
            "range",
            "Why show two numbers?",
            "Each player can try the best possible reply to the other’s strategy. Those replies give low and high estimates. The gap is the average gain available to the two players as a share of the pot.",
        );
    }

    fn lesson(&mut self, ui: &Ui, r: Rect) {
        let at = |y| r.min + vec2(0., y);
        let draft = Draft::sizing();
        let title = "River example   ·   Pot 100   ·   No raises";
        heading(ui, at(10.), title, 17., TEXT);
        let [oop, ip] = draft.hands;
        let groups = oop.split(',').chain([ip.as_str()]).zip([
            "OOP  ·  Kings",
            "OOP  ·  Missed draw",
            "IP  ·  Queens",
        ]);
        for (i, (text, who)) in groups.enumerate() {
            let x = r.left() + i as f32 * 212.;
            label(ui, pos2(x, at(62.).y), who, 14., MUTED);
            let hand = parse_board(text).expect("included four-card example");
            cards(ui, pos2(x, at(80.).y), 32., &hand, &[]);
            readout(ui, rect(x, at(52.).y, 195., 77.), ("hand", i), || {
                format!("{who}. {}", card_names(&hand))
            });
        }
        let board = parse_board(&draft.board).expect("included river");
        cards(ui, r.right_top() - vec2(178., 0.), 30., &board, &[]);
        readout(ui, r.with_max_y(r.top() + 33.), "river", || {
            format!("{title}. Board, {}", card_names(&board))
        });

        let y = at(149.).y;
        for (i, (title, full)) in [("Bet 50", false), ("Bet 100", true)]
            .into_iter()
            .enumerate()
        {
            if button(
                ui,
                rect(r.left() + i as f32 * 103., y, 95., 36.),
                title,
                (self.pot_bet == full).then_some(BLUE),
            ) {
                self.pot_bet = full;
            }
        }
        let (cost, why, earn) = if self.pot_bet {
            (
                "Call 100 to play for 300   ·   Need 1 win in 3",
                "Always bet the kings. Bluff with half the missed draws. One in three bets is a bluff. Queens break even on a call. If queens call half the time, bluffing wins 100 as often as it loses 100.",
                "Kings earn 150 on average and the draw earns 0. Each hand arrives half the time, so OOP earns 75 chips across the range.",
            )
        } else {
            (
                "Call 50 to play for 200   ·   Need 1 win in 4",
                "Always bet the kings. Bluff with a third of the missed draws. One in four bets is a bluff. Queens break even on a call. Calling twice in three tries makes bluffing break even too.",
                "Kings earn about 133.33 on average and the draw earns 0. Each hand arrives half the time, so OOP earns about 66.67 chips across the range.",
            )
        };
        heading(ui, pos2(r.left() + 218., y + 18.), cost, 16., MINT);
        readout(
            ui,
            rect(r.left() + 218., y, r.width() - 218., 36.),
            "price",
            || cost.into(),
        );
        note(
            ui,
            r.with_min_y(at(208.).y).with_max_y(at(295.).y),
            "mix",
            "Kings and bluffs",
            why,
        );
        note(
            ui,
            r.with_min_y(at(308.).y),
            "earn",
            "What both hands earn",
            earn,
        );
    }
}
