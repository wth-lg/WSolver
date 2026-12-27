mod editor;
mod model;
mod paint;
mod range;
mod study;

use editor::Editor;
use eframe::egui::*;
use model::Setup;
use paint::*;
use range::{RangeEditor, Seat};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use study::Session;
use wsolver::Stop;

pub fn launch() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("gg.wsolver.desktop")
            .with_inner_size([1280., 820.])
            .with_min_inner_size([1024., 680.]),
        ..Default::default()
    };
    eframe::run_native(
        "WSolver",
        options,
        Box::new(|cc| Ok(Box::new(Desk::new(&cc.egui_ctx)))),
    )
}

enum State {
    Editing,
    Running {
        started: Instant,
        input: Box<Setup>,
        rx: Receiver<Result<model::Study, String>>,
    },
    Failed(String),
    Ready(Box<Session>),
}

pub struct Desk {
    example: Setup,
    setup: Setup,
    editor: Option<Editor>,
    state: State,
}

impl Desk {
    pub fn new(ctx: &Context) -> Self {
        theme(ctx);
        let example = Setup::default();
        let mut desk = Self {
            setup: example.clone(),
            example,
            editor: None,
            state: State::Editing,
        };
        desk.start(ctx);
        desk
    }

    fn start(&mut self, ctx: &Context) {
        let (tx, rx) = mpsc::channel();
        let input = self.setup.clone();
        let ctx = ctx.clone();
        self.state = State::Running {
            started: Instant::now(),
            input: Box::new(input.clone()),
            rx,
        };
        thread::spawn(move || {
            let _ = tx.send(input.solve());
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &Context) {
        let State::Running { rx, input, .. } = &self.state else {
            return;
        };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                Err("The solver stopped unexpectedly. Try a smaller range.".into())
            }
            Ok(result) => result,
        };
        self.state = if **input != self.setup {
            State::Editing
        } else {
            match result {
                Ok(study) => State::Ready(Box::new(Session::new(study))),
                Err(error) => State::Failed(error),
            }
        };
    }

    fn header(&mut self, ui: &Ui, r: Rect) {
        let y = r.center().y;
        brand(ui, pos2(r.left() + 24., y - 11.));
        label(ui, pos2(r.left() + 179., y), "Heads-up Hold’em", 15., MUTED);
        let State::Ready(session) = &mut self.state else {
            return;
        };
        let study = &session.study;
        let (reason, col) = match study.stopped {
            Stop::Target => ("Target met", MINT),
            Stop::Iterations => ("Iteration limit", GOLD),
            Stop::Deadline => ("Time limit", GOLD),
        };
        let x = r.right() - 684.;
        ui.painter().circle_filled(pos2(x, y), 4., col);
        heading(ui, pos2(x + 12., y), reason, 14., col);
        label(
            ui,
            pos2(x + 117., y),
            if study.gap > 0. && study.gap < 0.001 {
                "Gap  <0.001% pot".into()
            } else {
                format!("Gap  {:.3}% pot", study.gap)
            },
            14.,
            TEXT,
        );
        ui.interact(rect(x + 116., y - 18., 130., 36.), Id::unique("gap"), Sense::hover())
            .on_hover_text("Exploitability is the average gain available by adjusting to the other player. Smaller is closer to equilibrium.");
        let memory = if study.mib < 0.01 {
            format!("{:.1} KiB", study.mib * 1024.)
        } else if study.mib >= 100. {
            format!("{:.0} MiB", study.mib)
        } else {
            format!("{:.2} MiB", study.mib)
        };
        right(
            ui,
            pos2(r.right() - 222., y),
            format!("{} iterations   ·   Est. {memory}", study.iterations),
            14.,
            MUTED,
        );
        let practice = session.practicing();
        if (practice || !session.current().hands.is_empty())
            && button(
                ui,
                rect(r.right() - 200., y - 19., 180., 38.),
                if practice {
                    "Back to study"
                } else {
                    "Practice this spot"
                },
                Some(MINT),
            )
        {
            session.toggle();
        }
    }

    fn controls(&mut self, ui: &mut Ui, r: Rect) {
        panel(ui, r);
        let body = r.shrink(18.);
        let x = body.left();
        let top = body.top();
        let w = body.width();

        heading(ui, pos2(x, top + 13.), "Spot setup", 20., TEXT);
        if !matches!(self.state, State::Running { .. })
            && self.setup != self.example
            && button(
                ui,
                rect(body.right() - 98., top - 2., 98., 30.),
                "Example",
                None,
            )
        {
            self.setup.clone_from(&self.example);
            self.start(ui.ctx());
        }
        let busy = matches!(self.state, State::Running { .. });
        let prior = self.setup.clone();
        if self
            .editor
            .as_mut()
            .is_some_and(|e| e.show(ui.ctx(), &mut self.setup))
        {
            self.editor = None;
        }
        form(ui, body, &mut self.setup, &mut self.editor);
        if !busy && prior != self.setup {
            self.state = State::Editing;
        }
        let solve = rect(x, body.bottom() - 42., w, 42.);
        if busy {
            ui.painter().text(
                solve.center(),
                Align2::CENTER_CENTER,
                "Solving locally…",
                bold(15.),
                MINT,
            );
        } else if button(
            ui,
            solve,
            "Solve spot",
            (!matches!(self.state, State::Ready(_))).then_some(MINT),
        ) {
            self.start(ui.ctx());
        }
    }
}

impl eframe::App for Desk {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.poll(ui.ctx());
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0, BG);
        let small = screen.width() < 1150. || screen.height() < 760.;
        let gap = if small { 12. } else { 18. };
        let top = if small { 60. } else { 68. };
        let content = screen.shrink(gap);
        let left = rect(
            content.left(),
            screen.top() + top + 6.,
            (screen.width() * 0.238).clamp(266., 326.),
            content.height() + gap - top - 6.,
        );
        let main = Rect::from_min_max(left.right_top() + vec2(gap, 0.), content.max);
        self.controls(ui, left);
        self.header(ui, screen.with_max_y(screen.top() + top));
        let (title, body, color) = match &mut self.state {
            State::Ready(session) => {
                session.show(ui, main, gap);
                return;
            }
            State::Failed(e) => ("Check your spot", e.clone(), CORAL),
            State::Editing => match self.setup.cards() {
                Ok(_) => (
                    "Ready to solve",
                    "Choose Solve spot to calculate a new strategy for these settings.".into(),
                    TEXT,
                ),
                Err(e) => ("Check the board", e, CORAL),
            },
            State::Running { started, input, .. } => {
                let message = if **input != self.setup {
                    "Settings changed. This result will be discarded. Solve again when the current job finishes."
                } else {
                    "The solver checks its 15-second limit after each iteration. Large trees may take longer."
                };
                (
                    "Solving locally",
                    format!(
                        "{:.1} s elapsed   ·   {message}",
                        started.elapsed().as_secs_f32()
                    ),
                    MINT,
                )
            }
        };
        panel(ui, main);
        let p = main.center() - vec2(210., 74.);
        heading(ui, p, title, 25., color);
        paragraph(
            ui,
            Rect::from_min_size(p + vec2(0., 34.), vec2(430., 130.)),
            body,
            MUTED,
        );
        paragraph(
            ui,
            Rect::from_min_size(p + vec2(0., 170.), vec2(430., 70.)),
            "Use 3 to 5 cards, for example Qs 9h 4d. Suits are s, h, d and c. For ranges, try 22+, AJs+, KQo, 76s:0.5.",
            MUTED,
        );
    }
}

fn field(ui: &mut Ui, r: Rect, name: &str, value: &mut String, multi: bool) {
    if name != "Community cards" {
        label(ui, r.left_top() - vec2(0., 15.), name, 13., MUTED);
    }
    let id = Id::unique(name);
    ui.painter().rect_filled(r, 7, WELL);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r.shrink2(vec2(9., 5.))),
    );
    inner.shrink_clip_rect(r.shrink(3.));
    let area = inner.max_rect();
    let edit = if multi {
        TextEdit::multiline(value)
            .desired_rows(1)
            .char_limit(wsolver::MAX_INPUT_BYTES)
    } else {
        TextEdit::singleline(value).char_limit(64)
    };
    let edit = edit
        .id(id)
        .font(FontId::proportional(if multi { 13.5 } else { 15. }))
        .frame(Frame::NONE)
        .margin(0)
        .desired_width(area.width())
        .min_size(area.size());
    let response = if multi {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut inner, |ui| ui.add(edit))
            .inner
    } else {
        inner.add(edit.align(Align2::LEFT_CENTER))
    };
    if multi {
        response.clone().on_hover_text("Use commas to separate hands. AJs means suited, AJo means offsuit and 44:0.5 includes fours at half weight.");
    } else if name == "Bet sizes (% of pot)" {
        response.clone().on_hover_text(
            "Enter one or two sizes, like 50, 100. Later streets offer a half-pot bet. No raises.",
        );
    } else if name == "Community cards" {
        response
            .clone()
            .on_hover_text("Type 3, 4 or 5 cards. Suits are s, h, d or c. Use T for a ten.");
    }
    let col = if response.has_focus() {
        MINT
    } else if response.hovered() {
        MUTED
    } else {
        LINE
    };
    outline(ui, r, 7, col);
}

fn form(ui: &mut Ui, r: Rect, s: &mut Setup, editor: &mut Option<Editor>) {
    let x = r.left();
    let w = r.width();
    let half = (w - 12.) / 2.;
    let h = r.height();
    let compact = ((680. - h) / 110.).clamp(0., 1.);
    let dy = 39. - compact * 12.;
    let field_h = 36. - compact * 5.;
    let card_h = 66. - compact * 16.;
    let cw = ((w - 24.) / 5.).min(card_h * 0.78);
    let mut y = r.top() + 53. - compact * 8.;
    let strip = rect(x, y + 16., w, card_h);
    let open = hit(ui, strip, "board picker");
    if editor_link(ui, pos2(r.right(), y), "Pick cards", "board") || open.clicked() {
        *editor = Some(Editor::board(s));
    }
    if let Ok(cards) = s.cards() {
        label(
            ui,
            pos2(x, y),
            ["Board  ·  Flop", "Board  ·  Turn", "Board  ·  River"][cards.len() - 3],
            13.,
            MUTED,
        );
        for i in 0..5 {
            let cr = rect(x + (w - cw) * i as f32 / 4., y + 16., cw, card_h);
            if let Some(c) = cards.get(i) {
                card(ui, cr, *c)
            } else {
                outline(ui, cr, 6, LINE);
            }
            if open.hovered() {
                outline(ui, cr.expand(2.), 8, MINT);
            }
        }
    } else {
        label(ui, pos2(x, y), "Board", 13., MUTED);
        paragraph(
            ui,
            rect(x, y + 17., w, card_h),
            "Enter 3 to 5 distinct cards using s, h, d or c.",
            CORAL,
        );
    }
    y += card_h + 28.;
    field(
        ui,
        rect(x, y, w, field_h),
        "Community cards",
        &mut s.board,
        false,
    );
    y += field_h + dy;
    field(ui, rect(x, y, half, field_h), "Pot (bb)", &mut s.pot, false);
    field(
        ui,
        rect(x + half + 12., y, half, field_h),
        "Effective stack (bb)",
        &mut s.stack,
        false,
    );
    y += field_h + dy;
    let range_h = (r.bottom() - y - 62. - 2. * field_h - 3. * dy) / 2.;
    for seat in [Seat::First, Seat::Second] {
        field(ui, rect(x, y, w, range_h), seat.label(), seat.text(s), true);
        if editor_link(ui, pos2(r.right(), y - 15.), "Paint range", seat.label()) {
            *editor = Some(Editor::Range(Box::new(RangeEditor::new(seat, s))));
        }
        y += range_h + dy;
    }
    field(
        ui,
        rect(x, y, w, field_h),
        "Bet sizes (% of pot)",
        &mut s.bets,
        false,
    );
    y += field_h + dy;
    field(
        ui,
        rect(x, y, half, field_h),
        "Threads",
        &mut s.threads,
        false,
    );
    field(
        ui,
        rect(x + half + 12., y, half, field_h),
        "Target gap (%)",
        &mut s.target,
        false,
    );
}
