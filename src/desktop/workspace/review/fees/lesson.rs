//! One fictional betting range, priced twice using Review's normal calculator.
use super::*;

#[derive(Default)]
pub(super) struct Lesson {
    with_rake: bool,
    picked_call: Option<bool>,
}

impl Panel {
    pub(in super::super) fn example() -> Result<Self, &'static str> {
        let source = include_str!("../../../../../examples/acr.txt");
        let rows = history::replay(source);
        let [
            Record {
                outcome: Outcome::Replayed { hand },
                ..
            },
        ] = rows.as_slice()
        else {
            return Err("Could not read the sample hand.");
        };
        let river = River::at(hand, 1)?;
        // The model is fixed independently of the later cards, call and fees.
        let input = ["AsAd:0.85,8h8d:0.15", "5", "1"].map(String::from);
        let quote = river.compare(&input[0], &input[1], &input[2])?;
        Ok(Self {
            stakes: stakes(hand),
            river: Ok(river),
            input,
            result: Some(Ok(quote)),
            focus: true,
            entry: None,
            lesson: Some(Lesson::default()),
        })
    }
}

pub(super) enum Step {
    Stay,
    Edit,
    Close,
}

impl Lesson {
    pub fn show(&mut self, ui: &mut Ui, river: &River, q: &Quote) -> Step {
        let (_, r) = ui.allocate_space(vec2(676., 493.));
        let at = |x, y, w, h| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
        let p = r.min;
        let stage = if self.with_rake { "2 of 2" } else { "1 of 2" };
        let title = format!("Fictional ACR hand   ·   5 dealt, 2 left   /   {stage}");
        label(ui, p + vec2(0., 10.), &title, 14., MINT);
        let question = if self.with_rake {
            "What changes after rake?"
        } else {
            "Would you call with three kings?"
        };
        heading(ui, p + vec2(0., 44.), question, 24., TEXT);
        readout(ui, at(0., 0., 525., 62.), "question", || {
            format!("{title}. {question}")
        });
        if button(ui, at(524., 0., 152., 34.), "Back to Review", None) && !repeating(ui) {
            return Step::Close;
        }

        cards(ui, at(0., 78., 385., 92.), river);
        let bill = at(390., 78., 286., 92.);
        ui.painter().rect_filled(bill, 10, WELL);
        let bet = river.call + river.refund;
        let terms = [
            format!("The pot was {}", cash(river.pot - bet)),
            format!("They bet {}", cash(bet)),
            format!("You have {} left", cash(river.call)),
        ];
        for (i, t) in terms.iter().enumerate() {
            heading(
                ui,
                bill.min + vec2(16., 20. + 26. * i as f32),
                t,
                16.,
                if i == 2 { MINT } else { TEXT },
            );
        }
        readout(ui, bill, "chips", || terms.join(". "));
        let summary = format!(
            "You can match only {}. They get {} back. A call makes the pot {}.",
            cash(river.call),
            cash(river.refund),
            cash(river.contested)
        );
        label(ui, p + vec2(0., 194.), &summary, 15., MUTED);
        let model = "Suppose they have three aces 85% of the time and three eights 15%.";
        heading(ui, p + vec2(0., 234.), model, 17., TEXT);
        let chance = q.percent[0];
        let bar = at(0., 257., r.width(), 9.);
        ui.painter().rect_filled(bar, 4, CORAL);
        ui.painter().rect_filled(
            bar.with_min_x(bar.right() - bar.width() * chance as f32 / 100.),
            4,
            MINT,
        );
        label(
            ui,
            p + vec2(0., 288.),
            "You lose to aces   ·   85%",
            15.,
            CORAL,
        );
        right(
            ui,
            p + vec2(r.width(), 288.),
            "You beat eights   ·   15%",
            15.,
            MINT,
        );
        readout(ui, at(0., 178., r.width(), 128.), "model", || {
            format!("{summary} {model} You win {chance:.0} percent.")
        });

        let (rule, price) = if self.with_rake {
            ("Now assume 5% rake, capped at $1.", &q.capped)
        } else {
            ("Start with no rake. The room takes no fee.", &q.free)
        };
        let panel = at(0., 319., r.width(), 174.);
        ui.painter().rect_filled(panel, 12, WELL);
        let x = panel.min + vec2(18., 27.);
        heading(ui, x, rule, 17., TEXT);
        readout(ui, panel.with_max_y(panel.top() + 43.), "rule", || {
            rule.into()
        });
        if let Some(called) = self.picked_call {
            let best_call = price.ev_cents > 0.;
            let verdict = match (called, best_call) {
                (true, true) | (false, false) => "Correct.",
                (false, true) => "You folded.",
                (true, false) => "You called.",
            };
            let verb = if best_call { "earns" } else { "loses" };
            let answer = format!(
                "{verdict} Calling {verb} {:.2}¢ on average compared with folding.",
                price.ev_cents.abs()
            );
            let math = format!(
                "Break even at {:.2}% ({} ÷ {}). You win {chance:.0}% of the time.",
                100. * river.call as f64 / price.pot as f64,
                cash(river.call),
                cash(price.pot)
            );
            heading(
                ui,
                x + vec2(0., 34.),
                &answer,
                16.,
                if called == best_call { MINT } else { GOLD },
            );
            label(ui, x + vec2(0., 62.), &math, 15., MUTED);
            readout(ui, at(18., 363., 635., 60.), "feedback", || {
                format!("{answer} {math}")
            });
            let name = if self.with_rake {
                "Edit assumptions"
            } else {
                "Try with rake"
            };
            if button(ui, at(18., 437., 198., 39.), name, Some(MINT)) && !repeating(ui) {
                if self.with_rake {
                    return Step::Edit;
                }
                self.picked_call = None;
                self.with_rake = true;
                ui.ctx().request_discard("Second price");
            }
        } else {
            let prompt = format!(
                "The winner gets {}. Is the chance to win worth the call?",
                cash(price.pot)
            );
            label(ui, x + vec2(0., 34.), &prompt, 16., MUTED);
            readout(ui, at(18., 366., 635., 35.), "prompt", || {
                format!("{prompt} Press 1 to fold or 2 to call.")
            });
            right(
                ui,
                panel.right_top() + vec2(-18., 61.),
                "1 to fold   ·   2 to call",
                14.,
                MUTED,
            );
            for (call, name, left, key) in [
                (false, "Fold".into(), 18., Key::Num1),
                (true, format!("Call {}", cash(river.call)), 344., Key::Num2),
            ] {
                let pressed = ui.input(|i| i.events.iter().any(|e|matches!(e,Event::Key{key:k,pressed:true,repeat:false,modifiers:Modifiers::NONE,..} if *k==key)));
                if (button(ui, at(left, 422., 314., 52.), &name, None) || pressed) && !repeating(ui)
                {
                    self.picked_call = Some(call);
                    ui.ctx().request_discard("Explain the price");
                }
            }
        }
        Step::Stay
    }
}
