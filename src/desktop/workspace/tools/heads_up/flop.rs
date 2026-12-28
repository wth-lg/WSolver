mod quote;

use super::solve::{Book, Job};
use crate::desktop::{fields, model::Setup, paint::*};
use chop_solver::cards::{Card, parse_board};
use eframe::egui::*;
use quote::Preview;
use std::sync::Arc;
use wsolver::table::Action;

const FIELD: &str = "Flop cards";
const EXAMPLE: &str = "2c 7d 9h";

#[derive(Default)]
pub(super) struct Panel {
    pub active: bool,
    board: String,
    focus: bool,
    job: Option<Job<Preview>>,
    preview: Option<Result<Preview, String>>,
}

impl Panel {
    pub fn open(&mut self) {
        self.board = EXAMPLE.into();
        self.active = true;
        self.focus = true;
    }

    fn invalidate(&mut self) {
        if let Some(job) = &self.job {
            job.cancel();
        }
        self.preview = None;
    }

    pub fn close(&mut self) {
        self.invalidate();
        self.active = false;
    }

    fn update(
        &mut self,
        ctx: &Context,
        book: &Arc<Book>,
        line: &[(Action, usize)],
        cards: [Card; 3],
    ) {
        if let Some(reply) = Job::poll(&mut self.job) {
            self.preview = Some(reply);
        }
        if self.preview.is_none() && self.job.is_none() {
            let book = book.clone();
            let line = line.to_vec();
            match Job::start(ctx, move |stop| Preview::prepare(&book, &line, cards, stop)) {
                Ok(job) => self.job = Some(job),
                Err(message) => self.preview = Some(Err(message)),
            }
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        book: &Arc<Book>,
        line: &[(Action, usize)],
        path: &str,
        busy: bool,
    ) -> Option<Setup> {
        let area = Rect::from_center_size(body.center(), vec2(924., 456.));
        panel(ui, area);
        let r = area.shrink(24.);
        let at = |x, y| r.min + vec2(x, y);
        heading(ui, at(0., 17.), "Study a flop", 23., TEXT);
        label(ui, at(184., 17.), path, 16., MUTED);
        readout(ui, rect(r.left(), r.top(), 740., 34.), "flop line", || {
            format!("Study a flop. {path}")
        });
        let input = rect(r.left(), at(0., 89.).y, 235., 38.);
        label(ui, at(0., 69.), FIELD, 15., TEXT);
        let id = ui.make_persistent_id(FIELD);
        let enabled = ui.is_enabled() && ui.memory(|m| m.allows_interaction(ui.layer_id()));
        if self.focus && enabled {
            ui.memory_mut(|m| m.request_focus(id));
            self.focus = false;
        }
        if fields::input(ui, input, FIELD, &mut self.board, false) {
            self.invalidate();
        }
        ui.ctx()
            .accesskit_node_builder(id, |n| n.set_label("Flop cards, for example 2c 7d 9h"));
        if button(ui, rect(r.right() - 95., r.top(), 95., 34.), "Cancel", None)
            || (enabled && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            self.close();
            ui.ctx().request_discard("Return to the chart exit");
            return None;
        }
        label(
            ui,
            at(0., 149.),
            "Use T for ten and c, d, h or s.",
            14.,
            MUTED,
        );
        let cards = match board(&self.board) {
            Ok(cards) => cards,
            Err(message) => {
                note(ui, r, message, CORAL);
                return None;
            }
        };
        for (i, c) in cards.into_iter().enumerate() {
            card(
                ui,
                rect(r.left() + i as f32 * 72., at(0., 176.).y, 62., 84.),
                c,
            );
        }
        readout(
            ui,
            rect(r.left(), at(0., 176.).y, 210., 84.),
            "chart flop cards",
            || card_names(&cards),
        );
        self.update(ui.ctx(), book, line, cards);
        let preview = match &self.preview {
            None => {
                note(ui, r, "Checking ranges and Compact memory…", MUTED);
                return None;
            }
            Some(Err(message)) => {
                note(ui, r, message, CORAL);
                return None;
            }
            Some(Ok(preview)) => preview,
        };
        details(ui, r, preview);
        let warning = if !preview.estimate.fits_with_reports() {
            "Over the memory limit. This setup cannot open in Study."
        } else if busy {
            "Wait for Study to finish before replacing it."
        } else {
            "Replacing clears unsaved Study work and ends live analysis."
        };
        let ready = preview.estimate.fits_with_reports() && !busy;
        let hint = if ready {
            "Edit the draft in Study. Choose Solve spot to start a separate solve."
        } else {
            "Your current Study is unchanged."
        };
        label(
            ui,
            at(0., 370.),
            warning,
            15.,
            if ready { TEXT } else { GOLD },
        );
        label(ui, at(0., 396.), hint, 15., MUTED);
        readout(
            ui,
            rect(r.left(), at(0., 354.).y, 640., 54.),
            "flop warning",
            || format!("{warning} {hint}"),
        );
        if !ready {
            return None;
        }
        let b = keyed_button(
            ui,
            rect(r.right() - 182., at(0., 360.).y, 182., 44.),
            "Replace Study",
            Some(MINT),
            ("replace chart", path, &preview.setup.stack, cards),
        );
        b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), "Replace Study"));
        ui.ctx()
            .accesskit_node_builder(b.id, |n| n.set_description(format!("{warning} {hint}")));
        if b.clicked()
            && !ui.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, Event::Key { repeat: true, .. }))
            })
        {
            let setup = self.preview.take()?.ok()?.setup;
            self.close();
            ui.ctx().request_discard("Open editable Study");
            return Some(setup);
        }
        None
    }
}

fn board(text: &str) -> Result<[Card; 3], &'static str> {
    let invalid = "Enter three different cards, for example 2c 7d 9h.";
    if text.len() > fields::INLINE_BYTES
        || text
            .bytes()
            .filter(|b| !b.is_ascii_whitespace() && *b != b',')
            .nth(6)
            .is_some()
    {
        return Err(invalid);
    }
    parse_board(text)
        .map_err(|_| invalid)?
        .try_into()
        .map_err(|_| invalid)
}

fn note(ui: &Ui, r: Rect, text: &str, color: Color32) {
    let area = r.with_min_x(r.left() + 282.).with_min_y(r.top() + 88.);
    paragraph(ui, area, text, color);
    readout(ui, area, "chart flop notice", || text.into());
}

fn frequency(p: f64) -> String {
    let percent = 100. * p;
    if percent < 1e-9 {
        return "<0.000000001%".into();
    }
    let digits = (3. - percent.log10().floor()).max(4.) as usize;
    format!("{percent:.digits$}%")
}

fn count(n: usize) -> String {
    let mut s = n.to_string();
    let mut end = s.len();
    while end > 3 {
        end -= 3;
        s.insert(end, ',');
    }
    s
}

fn details(ui: &Ui, r: Rect, q: &Preview) {
    let setup = &q.setup;
    let at = |x, y| r.min + vec2(x, y);
    let summary = [
        ("Pot", format!("{} bb", setup.pot)),
        ("Effective stack", format!("{} bb", setup.stack)),
        ("Compatible pairs", count(q.pairs)),
    ];
    for ((title, value), x) in summary.iter().zip([282., 446., 660.]) {
        label(ui, at(x, 69.), title, 15., MUTED);
        heading(ui, at(x, 106.), value, 21., TEXT);
    }
    let rows = [
        (
            "Big blind  ·  Acts first (OOP)",
            format!("{} hands", count(q.hands[0])),
        ),
        (
            "Button  ·  In position (IP)",
            format!("{} hands", count(q.hands[1])),
        ),
        ("Line before seeing the flop", frequency(q.prior)),
        ("Line given these cards", frequency(q.given)),
    ];
    for (i, (name, value)) in rows.iter().enumerate() {
        let y = 151. + i as f32 * 34.;
        label(ui, at(282., y), name, 16., TEXT);
        right(
            ui,
            pos2(r.right(), r.top() + y),
            value,
            16.,
            if i < 2 { TEXT } else { MINT },
        );
    }
    readout(
        ui,
        r.with_min_x(r.left() + 278.)
            .with_min_y(r.top() + 56.)
            .with_max_y(r.top() + 268.),
        "flop reach",
        || {
            summary
                .iter()
                .chain(rows.iter())
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>()
                .join(". ")
        },
    );
    let rule = format!("Flop only   ·   {}   ·   No raises", q.opening);
    let price = format!(
        "Compact Stock estimate   ·   {:.1} / {} MiB with reports",
        q.estimate.with_reports_bytes as f64 / 1048576.,
        setup.limits.max_memory_mb
    );
    let detail = "Turn and river check through. The chart still assumes no betting after preflop.";
    ui.painter().rect_filled(
        rect(r.left() - 8., r.top() + 279., r.width() + 16., 66.),
        9,
        WELL,
    );
    heading(ui, at(0., 298.), &rule, 16., TEXT);
    right(ui, pos2(r.right(), r.top() + 298.), &price, 15., MINT);
    label(ui, at(0., 326.), detail, 15., MUTED);
    readout(
        ui,
        rect(r.left(), r.top() + 279., r.width(), 66.),
        "flop menu",
        || format!("{rule}. {price}. {detail}"),
    );
}
