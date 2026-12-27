//! Equity owns its draft. Study is only read on entry or an explicit copy.
mod report;

use super::super::{
    editor::Editor,
    model::Setup,
    paint::*,
    range::{RangeEditor, Seat},
};
use eframe::egui::*;
use report::Report;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use wsolver::equity::{self, Options, omaha};

// A full list of Hold’em combos fits here. Larger pastes keep their full
// text for the engine without asking egui to lay out thousands of rows.
const INLINE_BYTES: usize = 32 * 1024;

pub struct Calculator {
    setup: Setup,
    alternate: Setup,
    plo: bool,
    editor: Option<(Editor, Setup)>,
    result: Option<Result<Report, String>>,
    job: Option<Receiver<Result<Report, String>>>,
    requested: bool,
    edited: bool,
}

fn example(plo: bool) -> Setup {
    let (board, oop, ip) = if plo {
        (
            "Ah 7h 2c",
            "KhQhJcTc:0.5,AdAs9d8d,AhJsKsQd",
            "Ac7d6s5s,KhTh9s8s:0.5,Ad7s6d5d:0.25",
        )
    } else {
        (
            "2c 3d 4h 5s",
            "AsAd,6c6d:0.5,2c2d",
            "AsAd,AcAh:0.25,6cKh:0.5",
        )
    };
    Setup {
        board: board.into(),
        oop: oop.into(),
        ip: ip.into(),
        ..Setup::default()
    }
}

impl Calculator {
    pub fn new(study: &Setup) -> Self {
        Self {
            setup: study.clone(),
            alternate: example(true),
            plo: false,
            editor: None,
            result: None,
            job: None,
            requested: true,
            edited: false,
        }
    }

    pub fn copy_study(&mut self, study: &Setup) {
        if self.plo {
            self.switch();
        }
        self.setup.clone_from(study);
        self.invalidate(true);
    }

    fn switch(&mut self) {
        self.plo = !self.plo;
        std::mem::swap(&mut self.setup, &mut self.alternate);
        self.invalidate(true);
    }

    fn invalidate(&mut self, run: bool) {
        self.result = None;
        self.edited = true;
        self.requested = run;
    }

    // Only one calculation runs at a time. Edits retire it immediately, even
    // if a later edit restores the old text, and a new request waits its turn.
    fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.job {
            let value = match rx.try_recv() {
                Ok(report) => report,
                Err(TryRecvError::Disconnected) => {
                    Err("Calculation stopped. Try smaller ranges.".into())
                }
                Err(TryRecvError::Empty) => return,
            };
            self.job = None;
            if !self.edited {
                self.result = Some(value);
            }
        }
        if std::mem::take(&mut self.requested) {
            if self.setup.board.len() + self.setup.oop.len() + self.setup.ip.len()
                > wsolver::MAX_INPUT_BYTES
            {
                self.result = Some(Err(
                    "Equity input exceeds 1 MiB. Shorten the board or ranges.".into(),
                ));
                return;
            }
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            let plo = self.plo;
            let Setup { board, oop, ip, .. } = self.setup.clone();
            self.job = Some(rx);
            self.edited = false;
            thread::spawn(move || {
                let options = Options::default();
                let result = if plo {
                    omaha::calculate(&board, [&oop, &ip], options).and_then(Report::omaha)
                } else {
                    equity::calculate(&board, [&oop, &ip], options).map(Report::holdem)
                };
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let left = body.with_max_x(body.left() + (body.width() * 0.255).clamp(266., 332.));
        let main = body.with_min_x(left.right() + gap);
        if let Some((editor, draft)) = &mut self.editor
            && editor.show(ui.ctx(), draft)
        {
            if *draft != self.setup {
                std::mem::swap(draft, &mut self.setup);
                self.invalidate(false);
            }
            self.editor = None;
        }
        panel(ui, left);
        ui.push_id(("equity setup", self.plo), |ui| {
            self.form(ui, left.shrink(16.))
        });
        self.poll(ui.ctx());
        if let Some(Ok(report)) = &mut self.result {
            report.show(ui, main, gap);
            return;
        }
        panel(ui, main);
        let limited = matches!(&self.result,Some(Err(msg)) if msg.starts_with("need ") && msg.contains("limit is"));
        let (title, note, color) = match &self.result {
            Some(Err(message)) if limited => ("Calculation limit reached", message.as_str(), GOLD),
            Some(Err(message)) => ("Check your inputs", message.as_str(), CORAL),
            _ if self.requested => (
                "Waiting for the previous calculation",
                "Your latest inputs will run next.",
                MINT,
            ),
            _ if self.job.is_some() && !self.edited => (
                "Calculating equity…",
                "Checking every legal board completion on this Mac.",
                MINT,
            ),
            _ => (
                "Ready to compare",
                "Choose Calculate equity for the current board and ranges. Each win earns the whole pot and each tie earns half.",
                TEXT,
            ),
        };
        let r = Rect::from_center_size(main.center(), vec2(450., 140.));
        heading(ui, r.min, title, 23., color);
        paragraph(
            ui,
            r.with_min_y(r.top() + 32.),
            note.chars().take(230).collect::<String>(),
            MUTED,
        );
        label(
            ui,
            r.left_bottom(),
            if limited {
                "Try fewer hands or add another board card."
            } else {
                "Hands that overlap the board or every opponent are blocked."
            },
            15.,
            MUTED,
        );
    }

    fn form(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let small = r.height() < 640.;
        heading(ui, pos2(x, y + 15.), "Equity setup", 20., TEXT);
        if button(ui, rect(r.right() - 84., y, 84., 30.), "Example", None) {
            self.setup = example(self.plo);
            self.invalidate(true);
        }
        for (i, name) in ["Hold’em", "Omaha 4"].into_iter().enumerate() {
            let active = self.plo == (i == 1);
            let step = (w + 6.) / 2.;
            if button(
                ui,
                rect(x + step * i as f32, y + 46., step - 6., 34.),
                name,
                active.then_some(MINT),
            ) && !active
            {
                self.switch();
            }
        }
        let board = (self.setup.board.len() <= INLINE_BYTES)
            .then(|| self.setup.cards().ok())
            .flatten();
        let title = match &board {
            Some(cards) => {
                ["Board   ·   Flop", "Board   ·   Turn", "Board   ·   River"][cards.len() - 3]
            }
            None => "Board",
        };
        label(ui, pos2(x, y + 106.), title, 14., MUTED);
        let h = if small { 55. } else { 70. };
        let strip = rect(x, y + 126., w, h);
        let response = hit(ui, strip, "equity cards");
        if editor_link(ui, pos2(r.right(), y + 106.), "Pick cards", "equity") || response.clicked()
        {
            self.editor = Some((Editor::board(&self.setup), self.setup.clone()));
        }
        let cw = ((w - 24.) / 5.).min(h * 0.78);
        for i in 0..5 {
            let slot = rect(x + (w - cw) * i as f32 / 4., strip.top(), cw, h);
            if let Some(c) = board.as_ref().and_then(|cards| cards.get(i)) {
                card(ui, slot, *c);
            } else {
                outline(ui, slot, 7, LINE);
            }
            if response.hovered() {
                outline(ui, slot.expand(2.), 8, MINT);
            }
        }
        let board_text = rect(x, strip.bottom() + 10., w, 34.);
        if input(ui, board_text, "Board", &mut self.setup.board, false) {
            self.invalidate(false);
        }
        let start = board_text.bottom() + 36.;
        let step = (r.bottom() - start - 103.) / 2.;
        for (i, seat) in [Seat::First, Seat::Second].into_iter().enumerate() {
            let field = rect(x, start + step * i as f32, w, step - 35.);
            let name = seat.label();
            label(ui, pos2(x, field.top() - 16.), name, 13., MUTED);
            if !self.plo
                && seat.text(&mut self.setup).len() <= INLINE_BYTES
                && editor_link(ui, pos2(r.right(), field.top() - 16.), "Paint range", name)
            {
                self.editor = Some((
                    Editor::Range(Box::new(RangeEditor::new(seat, &mut self.setup))),
                    self.setup.clone(),
                ));
            }
            if input(ui, field, name, seat.text(&mut self.setup), true) {
                self.invalidate(false);
            }
        }
        let note = if self.plo {
            "Enter four cards per hand, like AsKdQhJs:0.5. Separate hands with commas."
        } else {
            "Use AKs for matching suits, AKo for different suits or AA:0.5 for aces at half weight."
        };
        paragraph(ui, rect(x, r.bottom() - 121., w, 69.), note, MUTED);
        let action = rect(x, r.bottom() - 42., w, 42.);
        if self.requested || self.job.is_some() && !self.edited {
            ui.painter().text(
                action.center(),
                Align2::CENTER_CENTER,
                "Calculating…",
                bold(15.),
                MUTED,
            );
        } else if button(ui, action, "Calculate equity", Some(MINT)) {
            self.invalidate(true);
        }
    }
}

fn input(ui: &mut Ui, r: Rect, name: &str, text: &mut String, multi: bool) -> bool {
    let id = ui.make_persistent_id(("equity input", name));
    ui.painter().rect_filled(r, 7, WELL);
    let pasted = large_paste(ui, id, text);
    if text.len() > INLINE_BYTES {
        let child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
        let y = r.center().y;
        label(
            &child,
            pos2(r.left() + 8., y),
            format!("{} bytes", text.len()),
            13.,
            MUTED,
        );
        if button(
            &child,
            rect(r.right() - 121., y - 14., 54., 28.),
            "Copy",
            None,
        ) {
            child.ctx().copy_text(text.clone());
        }
        if button(
            &child,
            rect(r.right() - 61., y - 14., 54., 28.),
            "Clear",
            None,
        ) {
            text.clear();
            return true;
        }
        return pasted;
    }
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r.shrink2(vec2(8., 5.))),
    );
    child.shrink_clip_rect(r.shrink(3.));
    let area = child.max_rect();
    let edit = if multi {
        TextEdit::multiline(text).desired_rows(1)
    } else {
        TextEdit::singleline(text)
    };
    let edit = edit
        .id(id)
        .font(FontId::proportional(14.))
        .frame(Frame::NONE)
        .margin(0)
        .desired_width(area.width())
        .min_size(area.size());
    let b = if multi {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |ui| ui.add(edit))
            .inner
    } else {
        child.add(edit.align(Align2::LEFT_CENTER))
    };
    outline(
        ui,
        r,
        7,
        if b.has_focus() {
            MINT
        } else if b.hovered() {
            MUTED
        } else {
            LINE
        },
    );
    pasted || b.changed()
}

fn large_paste(ui: &Ui, id: Id, text: &mut String) -> bool {
    if !ui.memory(|m| m.has_focus(id)) {
        return false;
    }
    let paste = ui.input_mut(|input| {
        let index = input.events.iter().position(|event| {
            matches!(event, Event::Paste(s) | Event::Text(s) if s.len() > INLINE_BYTES)
        })?;
        let all = input.events[..index].iter().any(|event| {
            matches!(event, Event::Key { key: Key::A, pressed: true, modifiers, .. } if modifiers.command)
        });
        match input.events.remove(index) {
            Event::Paste(value) | Event::Text(value) => Some((value, all)),
            _ => unreachable!()
        }
    });
    let Some((value, all)) = paste else {
        return false;
    };
    if !all
        && let Some(selection) =
            TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range())
    {
        let range = selection.as_sorted_char_range();
        let start = text.byte_index_from_char_index(range.start);
        let end = text.byte_index_from_char_index(range.end);
        text.replace_range(start.0..end.0, &value);
    } else {
        *text = value;
    }
    ui.memory_mut(|m| m.surrender_focus(id));
    true
}
