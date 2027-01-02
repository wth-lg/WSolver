mod field;
use super::*;
use wsolver::table::turn::Trial;

struct ResultSet {
    rounds: u32,
    percent: f64,
    reading: Reading,
}

enum View {
    Choose,
    Running(Job<ResultSet>),
    Report(ResultSet),
    Error(String),
}

pub(super) struct Compare {
    field: Option<field::Field>,
    trial: Arc<Trial>,
    river: Option<River>,
    tuning: Tuning,
    stop: Arc<AtomicBool>,
    view: View,
}

impl Drop for Compare {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Compare {
    pub(super) fn new(a: &Answer) -> Self {
        let mut tuning = a.tuning;
        let key = if tuning.label() == "DCFR+" {
            "stock"
        } else {
            "dcfr-plus"
        };
        tuning.index = METHODS.iter().position(|m| m.2 == key).unwrap();
        Self {
            field: None,
            trial: Arc::new(a.solution.trial(None).expect("same tree")),
            tuning,
            river: None,
            stop: Arc::default(),
            view: View::Choose,
        }
    }

    fn change_river(&mut self, first: &Answer) {
        use wsolver::table::streets::Sizes;
        let river = if matches!(first.info.river, River::Forced | River::Cached) {
            River::Single
        } else {
            River::Forced
        };
        let menu = Sizes {
            turn: first.turn_sizes.levels(2),
            river: river.levels(first.turn_sizes),
            ..Sizes::default()
        };
        match first.solution.trial(Some(&menu)) {
            Ok(trial) => {
                self.river = Some(river);
                self.trial = Arc::new(trial);
                self.tuning = first.tuning;
                self.view = View::Choose;
            }
            Err(e) => self.view = View::Error(e.into()),
        }
    }

    fn run(&mut self, ctx: &Context, source: &Answer) {
        let stop = Arc::clone(&self.stop);
        let pot = source.info.chips.pot;
        let t = self.tuning;
        let opts = Options {
            method: METHODS[t.index].0,
            rounds: t.rounds,
            check_every: if t.goal().is_some() { 8 } else { 0 },
            target: t.target(pot),
            bytes: t.bytes(),
        };
        let trial = self.trial.clone();
        self.view = View::Running(Job::start(ctx, move || {
            let pool = ThreadPoolBuilder::new()
                .num_threads(t.workers)
                .build()
                .map_err(|e| e.to_string())?;
            let fit = trial
                .train(opts, &pool, &stop, |_| {})?
                .ok_or("Comparison stopped.")?;
            let reading = fit.read(0, None, &pool, &stop)?.ok_or("Reading stopped.")?;
            Ok(ResultSet {
                rounds: fit.rounds(),
                percent: 100. * fit.evaluation().gap() / f64::from(pot),
                reading,
            })
        }));
        ctx.request_discard("Run second study");
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect, first: &Answer) -> bool {
        if let Some(f) = &mut self.field {
            if f.show(ui, head, area, first.tuning, &self.trial) {
                self.field = None;
                ui.ctx().request_discard("Back to the second method");
            }
            return false;
        }
        if let View::Running(job) = &self.view
            && let Some(out) = job.poll(ui.ctx())
        {
            self.view = match out {
                Ok(r) => View::Report(r),
                Err(e) => View::Error(e),
            };
        }
        heading(ui, head.left_center(), "Compare solves", 20., TEXT);
        let back = if matches!(self.view, View::Running(_)) {
            "Stop comparison"
        } else {
            "Back to prices"
        };
        if button(ui, head.with_min_x(head.right() - 178.), back, None) || key(ui, Key::Escape) {
            return true;
        }
        let slot = rect(head.right() - 366., head.top(), 178., head.height());
        match &self.view {
            View::Running(_) => {
                panel(ui, area);
                let status = format!(
                    "Training {} from the same private hands…",
                    self.tuning.label()
                );
                heading(ui, area.left_center() + vec2(26., 0.), &status, 18., MINT);
                readout(ui, area, "comparison job", || status.clone());
            }
            View::Report(r) => {
                if button(
                    ui,
                    slot,
                    if self.river.is_some() {
                        "Compare again"
                    } else {
                        "Another method"
                    },
                    None,
                ) {
                    self.view = View::Choose;
                    ui.ctx().request_discard("Pick another method");
                    return false;
                }
                let top = area.with_max_y(area.top() + (area.height() * 0.29).clamp(138., 181.));
                if self.river.is_some() {
                    first
                        .info
                        .cards(ui, top, Some(&first.reading), "Only river bets change");
                } else {
                    first.info.top(ui, top, Some(&first.reading));
                }
                let b = area.with_min_y(top.bottom() + 12.);
                let a = 100. * first.solution.evaluation().gap() / f64::from(first.info.chips.pot);
                let root = first.solution.plan().tree().root();
                let id = combo_index(first.info.hand[0], first.info.hand[1]) as u16;
                for (side, title, got, limit, gap, reading) in [
                    (
                        0,
                        first.tuning.label(),
                        first.rounds(),
                        first.tuning.rounds,
                        a,
                        &first.reading,
                    ),
                    (
                        1,
                        self.tuning.label(),
                        r.rounds,
                        self.tuning.rounds,
                        r.percent,
                        &r.reading,
                    ),
                ] {
                    let frame = if side == 0 {
                        b.with_max_x(b.center().x - 7.)
                    } else {
                        b.with_min_x(b.center().x + 7.)
                    };
                    panel(ui, frame);
                    let cell = frame.shrink(19.);
                    let point =
                        |x: f32, y: f32| pos2(cell.left() + cell.width() * x, cell.top() + y);
                    let color = if side == 0 { MINT } else { GOLD };
                    let quality = format!("Gap {gap:.5}% of pot");
                    heading(ui, point(0., 10.), title, 19., color);
                    right(ui, point(1., 10.), &quality, 16., TEXT);
                    let mut detail = format!("{got} of {limit} rounds");
                    if let Some(river) = self.river {
                        let menu = if side == 0 { first.info.river } else { river };
                        detail += &format!("    ·    {}", menu.label());
                    }
                    label(ui, point(0., 40.), &detail, 15., MUTED);
                    let mut speech = format!("{title}. {quality}. {detail}.");
                    label(ui, point(0., 78.), "Move", 14., MUTED);
                    for (x, name) in [(0.5, "Hand"), (0.73, "Range"), (1., "From here bb")] {
                        right(ui, point(x, 78.), name, 14., MUTED);
                    }
                    let hand = reading.hand(id);
                    let range = reading.range().unwrap();
                    let h = ((cell.height() - 150.) / range.len() as f32).min(54.);
                    for (i, m) in range.iter().enumerate() {
                        let name = move_name(root, m);
                        let y = 98. + h * (i as f32 + 0.5);
                        let fs = if h < 28. { 14. } else { 16. };
                        let (freq, price) = hand.as_ref().map_or_else(
                            || ("—".into(), "—".into()),
                            |cards| {
                                (
                                    rate(cards[i].frequency),
                                    format!("{:+.4}", cards[i].from_here),
                                )
                            },
                        );
                        let all = rate(m.frequency);
                        label(ui, point(0., y), &name, fs, TEXT);
                        for (x, v) in [(0.5, &freq), (0.73, &all), (1., &price)] {
                            right(ui, point(x, y), v, fs, TEXT);
                        }
                        speech +=
                            &format!(" {name}. Hand {freq}. Range {all}. From here {price} bb.");
                    }
                    let note = explain(root, hand.as_deref());
                    paragraph(ui, cell.with_min_y(cell.bottom() - 40.), &note, TEXT);
                    readout(ui, frame, ("compare root", side), || {
                        format!("{speech} {note}")
                    });
                }
            }
            View::Choose | View::Error(_) => {
                let switch = rect(slot.left() - 187., head.top(), 178., head.height());
                let name = if self.river.is_some() {
                    "Change method"
                } else {
                    "Change river"
                };
                if button(ui, switch, name, None) {
                    if self.river.is_some() {
                        *self = Self::new(first)
                    } else {
                        self.change_river(first)
                    }
                    ui.ctx().request_discard("Switch comparison");
                    return false;
                }
                let all = rect(switch.left() - 162., head.top(), 152., head.height());
                if self.river.is_none() && button(ui, all, "All methods", None) {
                    self.field = Some(field::Field::default());
                    ui.ctx().request_discard("Open the method comparison");
                    return false;
                }
                self.choose(ui, area, first);
                if self.trial.bytes() <= self.tuning.bytes()
                    && (self.river.is_some() || self.tuning.index != first.tuning.index)
                    && (button(ui, slot, "Run comparison", Some(MINT)) || key(ui, Key::S))
                {
                    self.run(ui.ctx(), first);
                }
            }
        }
        false
    }

    fn choose(&mut self, ui: &Ui, area: Rect, first: &Answer) {
        panel(ui, area);
        let b = area.shrink(26.);
        let put = |y| b.min + vec2(0., y);
        let source = format!(
            "Current solve    ·    {}    ·    {} rounds",
            first.tuning.label(),
            first.rounds()
        );
        heading(ui, put(11.), &source, 19., MINT);
        let note = if let Some(river) = self.river {
            let note = "Keep the same turn bets and method. Change only what the players can do on the river.";
            paragraph(ui, b.with_min_y(put(37.).y), note, TEXT);
            let h = ((b.height() - 198.) / 2.).min(121.);
            for (index, kind, menu, tint) in [
                (0, "Current river", first.info.river, MINT),
                (1, "Second river", river, GOLD),
            ] {
                let y = 85. + index as f32 * h;
                let field = rect(b.left(), b.top() + y, b.width(), h - 10.);
                ui.painter().rect_filled(field, 9, WELL);
                let detail = if let River::Custom(menu) = menu {
                    menu.summary(2)
                } else if menu == River::Same {
                    first.info.menu.clone()
                } else {
                    menu.label().to_owned()
                };
                heading(ui, field.left_center() + vec2(20., 0.), kind, 17., tint);
                label(ui, field.left_center() + vec2(186., 0.), &detail, 16., TEXT);
                readout(ui, field, ("alternate river", index), || {
                    format!("{kind}. {detail}")
                });
            }
            note
        } else {
            let note = "Pick a second method. It starts from scratch with the same cards, bet sizes, round limit and stopping rule.";
            paragraph(ui, b.with_min_y(put(37.).y), note, TEXT);
            let w = (b.width() + 8.) / 3.;
            let h = ((b.height() - 198.) / 3.).min(98.);
            for (j, &(_, name, _)) in METHODS.iter().enumerate() {
                let tile = rect(
                    b.left() + (j % 3) as f32 * w,
                    b.top() + 85. + (j / 3) as f32 * h,
                    w - 8.,
                    h - 9.,
                );
                if j == first.tuning.index {
                    ui.painter().rect_filled(tile, 9, WELL);
                    ui.painter().text(
                        tile.center(),
                        Align2::CENTER_CENTER,
                        format!("{name}   ·   Current"),
                        bold(16.),
                        MUTED,
                    );
                } else if button(ui, tile, name, (j == self.tuning.index).then_some(GOLD)) {
                    self.tuning.index = j;
                    ui.ctx().request_discard("Select second method");
                }
            }

            note
        };
        let t = self.tuning;
        let needed = self.trial.bytes() as f64 / 1048576.;
        let fits = self.trial.bytes() <= t.bytes();
        let value = format!(
            "{}    ·    {} rounds max    ·    {needed:.1} MiB needed    ·    {} MiB limit",
            t.label(),
            t.rounds,
            t.mb
        );
        let message = match &self.view {
            View::Error(e) => e,
            _ if !fits => {
                "Keeping the current strategy exceeds the memory limit. Reopen with a higher limit or use fewer bet sizes."
            }
            _ => {
                "Read both local gaps before comparing hand prices. Your current study stays open."
            }
        };
        let at = b.bottom() - 75.;
        heading(
            ui,
            pos2(b.left(), at),
            &value,
            17.,
            if fits { TEXT } else { GOLD },
        );
        paragraph(ui, b.with_min_y(at + 22.), message, MUTED);
        readout(ui, b, "compare setup", || {
            format!("{source}. {note} {value}. {message}")
        });
    }
}

fn explain(
    node: wsolver::table::streets::Node<'_>,
    prices: Option<&[wsolver::table::turn::Price]>,
) -> String {
    let Some(prices) = prices else {
        return "The hand has no compatible opponents. Only range frequencies are available."
            .into();
    };
    let mut moves = prices.iter().collect::<Vec<_>>();
    moves.sort_by(|x, y| x.loss.total_cmp(&y.loss));
    let [best, next, ..] = moves.as_slice() else {
        return "There is only one legal move.".into();
    };
    let describe = |m: &wsolver::table::turn::Price| match m.action {
        Move::Check => "Checking".to_owned(),
        Move::RaiseTo(n) => format!("Betting {} bb", amount(n)),
        _ => move_name(node, m),
    };
    let first = describe(best);
    let second = describe(next).to_lowercase();
    if next.loss < 0.00005 {
        return format!(
            "{first} and {second} are within 0.00005 bb. More rounds may change the order."
        );
    }
    let note = if prices.iter().any(|m| m.frequency > best.frequency) {
        "Another move is more common."
    } else {
        "Prices may shift with more rounds."
    };
    format!(
        "{first} is worth {:.4} bb more than {second} here. {note}",
        next.loss
    )
}
