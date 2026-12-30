//! Choose a public card. No private range is pinned by the opening example.
use super::super::super::settings::{Draft, Setup};
use super::super::{Launch, ResultView, Screen, train};
use super::{Action, FULL, Study, bb, key, name};
use crate::desktop::paint::*;
use chop_solver::equity::{combo_cards, combo_index};
use eframe::egui::*;
use wsolver::table::sampled::six::flop::Flop;

struct Preview {
    card: u8,
    next: Result<Flop, &'static str>,
    counts: [usize; 3],
    example: [u8; 2],
}
pub(super) struct Picker {
    comparison: Option<Box<super::joint::Panel>>,
    choice: Option<Preview>,
    pair: [u8; 2],
    solve: Screen<ResultView>,
    setup: Setup,
    settings: Option<Box<Draft>>,
}

pub(super) fn card_at(i: u8) -> u8 {
    (12 - i % 13) * 4 + i / 13
}

impl Drop for Picker {
    fn drop(&mut self) {
        self.solve.stop();
    }
}

impl Picker {
    pub(super) fn new(pair: [u8; 2], study: &Study) -> Self {
        Self {
            pair,
            choice: None,
            comparison: None,
            solve: Screen::First,
            setup: Setup::half(study.rule()),
            settings: None,
        }
    }
    pub(super) fn four_of_spades(
        pair: [u8; 2],
        study: &Study,
        line: &[(usize, Action)],
        board: [u8; 3],
    ) -> Result<Self, String> {
        let mut picker = Self::new(pair, study);
        picker.change(chop_solver::cards::parse_card("4s")?, study, line);
        let preview = picker.choice.as_ref().unwrap();
        let f = preview.next.as_ref().map_err(|e| e.to_string())?;
        picker.comparison = Some(Box::new(super::joint::Panel::new(
            f,
            board,
            preview.example,
            picker.setup.bet(f),
        )));
        Ok(picker)
    }
    fn change(&mut self, c: u8, study: &Study, line: &[(usize, Action)]) {
        self.solve = Screen::First;
        let next = study.advance(line, c);
        let mut example = self.pair;
        let mut best = 0.;
        let mut counts = [0, 0, 0];
        if let Ok(f) = &next {
            for id in 0..1326 {
                if let Some(p) = f.prior(f.first(), id) {
                    counts[0] += 1;
                    if p.likelihood > 0. {
                        if p.likelihood > best {
                            example = combo_cards(id as usize);
                            best = p.likelihood;
                        }
                        counts[1] += 1;
                        counts[2] += usize::from(p.fallback);
                    }
                }
            }
            let id = combo_index(self.pair[0], self.pair[1]) as u16;
            if f.first() == study.plan().start().first()
                && f.prior(f.first(), id).is_some_and(|p| p.likelihood > 0.)
            {
                example = self.pair;
            }
        }
        self.choice = Some(Preview {
            card: c,
            next,
            counts,
            example,
        });
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        [left, side]: [Rect; 2],
        board: [u8; 3],
        study: &Study,
        line: &[(usize, Action)],
    ) -> bool {
        let area = left.union(side);
        if let Some(panel) = &mut self.comparison {
            if panel.show(ui, row, area) {
                self.comparison = None;
                ui.ctx().request_discard("Keep the same turn selected");
            }
            return false;
        }
        if self.solve.running(ui,row,area,"Solving the next street…","Keeping earlier choices fixed. Training all six ranges, then pricing the example pair."){
            return false;
        }
        if let Screen::Ready(view) = &mut self.solve {
            if view.show(ui, row, left, side, board) {
                self.solve = Screen::First;
                ui.ctx().request_discard("Return to the card selection");
            }
            return false;
        }
        if let Some(draft) = &mut self.settings {
            if draft.show(ui, row, left, side, &mut self.setup) {
                self.settings = None;
                self.solve = Screen::First;
                ui.ctx().request_discard("Return to this board");
            }
            return false;
        }
        let old = study.plan().start().community();
        let mut cards = [&board[..], &old[3..]].concat();
        let title = if old.len() == 3 {
            "Choose turn"
        } else {
            "Choose river"
        };
        heading(ui, row.left_center(), title, 20., TEXT);
        if button(ui, row.with_min_x(row.right() - 140.), "Back to line", None)
            || key(ui, Key::Escape)
        {
            return true;
        }
        let previous = self.choice.as_ref().map(|c| c.card);
        for (k, step) in [
            (Key::ArrowLeft, 51),
            (Key::ArrowRight, 1),
            (Key::ArrowUp, 39),
            (Key::ArrowDown, 13),
        ] {
            if key(ui, k) {
                let (mut index, step) =
                    previous.map_or((51, 1), |c| (c % 4 * 13 + 12 - c / 4, step));
                for _ in 0..52 {
                    index = (index + step) % 52;
                    let c = card_at(index);
                    if !old.contains(&c) {
                        self.change(c, study, line);
                        break;
                    }
                }
            }
        }
        panel(ui, area);
        let b = area.shrink(16.);
        let grid = b.with_min_y(b.top() + 84.).with_max_y(b.bottom() - 102.);
        let size = vec2(grid.width() / 13., grid.height() / 4.);
        let h = (size.y - 13.).min(91.).min(size.x * 1.08);
        for i in 0..52 {
            let c = card_at(i);
            let p = grid.min
                + vec2(
                    (f32::from(i % 13) + 0.5) * size.x,
                    (f32::from(i / 13) + 0.5) * size.y,
                );
            let face = Rect::from_center_size(p, vec2(h * 0.77, h));
            card(ui, face, c);
            if old.contains(&c) {
                ui.painter()
                    .rect_filled(face.expand(1.), 7, Color32::from_black_alpha(160));
                continue;
            }
            let response = hit(ui, face.expand(2.), ("next card", c));
            let selected = self.choice.as_ref().is_some_and(|v| v.card == c);
            response.widget_info(|| {
                WidgetInfo::selected(Role::Button, response.enabled(), selected, card_names(&[c]))
            });
            if selected || response.hovered() || response.has_focus() {
                outline(ui, face.expand(4.), 9, if selected { MINT } else { TEXT });
            }
            if response.clicked() {
                self.change(c, study, line);
                ui.ctx().request_discard("Preview a different card");
                return false;
            }
        }
        if let Some(v) = &self.choice {
            cards.push(v.card);
        }
        for (i, &c) in cards.iter().enumerate() {
            let r = rect(b.left() + 10. + i as f32 * 53., b.top() + 1., 46., 66.);
            card(ui, r, c);
            if i >= old.len() {
                outline(ui, r.expand(3.), 8, MINT);
            }
        }
        let top = b.with_min_x(b.left() + 291.).with_max_y(grid.top() - 10.);
        let bottom = b.with_min_y(grid.bottom() + 12.);
        let (state,tip,ink)=match &self.choice{
            Some(Preview{next:Ok(f),counts:[available,possible,missing],..})=>(
                format!("{} first   ·   {} bb pot   ·   {} bb left",FULL[f.first()],bb(f.pot() as u32),bb(f.remaining()[f.first()])),
                format!("{possible} of {available} unblocked pairs can take this line for the first player. {missing} use a fallback at a previous decision. This count ignores cards other players might hold."),
                if *missing==0{TEXT}else{GOLD}
            ),
            Some(Preview{next:Err(e),..})=>("This line has no continuation".into(),e.to_string(),CORAL),
            None=>("Which card comes next?".into(),"Preview any unused card. The opening example does not reserve its two cards. All six ranges include the effect of every earlier move, including folds.".into(),TEXT),
        };
        heading(ui, top.min + vec2(0., 17.), &state, 19., TEXT);
        let hint = format!(
            "{} available cards   ·   Click or use arrow keys   ·   Esc to go back",
            52 - old.len()
        );
        label(ui, top.min + vec2(0., 49.), &hint, 14., MUTED);
        readout(ui, top, "next board", || {
            format!("{title}. Board {}. {state} {hint}.", card_names(&cards))
        });
        let mut note = bottom.shrink2(vec2(10., 0.));
        if let Some(Preview {
            next: Ok(f),
            example,
            ..
        }) = &self.choice
        {
            let action = if old.len() == 3 {
                "Solve turn"
            } else {
                "Solve river"
            };
            let cta = rect(bottom.right() - 166., bottom.center().y - 22., 156., 44.);
            let same = self.pair == *example && study.plan().start().first() == f.first();
            let label = if same { "Example" } else { "New example" };
            let setup = self.setup;
            let title = if old.len() == 3 {
                "Turn settings"
            } else {
                "River settings"
            };
            if button(
                ui,
                rect(row.right() - 305., row.top(), 156., row.height()),
                title,
                Some(BLUE),
            ) {
                self.settings = Some(Box::new(Draft::new(setup, f)));
                ui.ctx().request_discard("Change this street");
                return false;
            }
            if f.community().len() == 4
                && f.live_mask().count_ones() == 2
                && (button(
                    ui,
                    rect(row.right() - 481., row.top(), 166., row.height()),
                    "Include river",
                    Some(MINT),
                ) || key(ui, Key::B))
            {
                self.comparison = Some(Box::new(super::joint::Panel::new(
                    f,
                    board,
                    *example,
                    setup.bet(f),
                )));
                ui.ctx().request_discard("Compare both streets");
                return false;
            }
            let fee = bb(setup.bet(f));
            let summary = format!(
                "{label} {}   ·   {}   ·   Check or bet {fee} bb",
                card_names(example),
                name(setup.rule)
            );
            note.set_right(cta.left() - 18.);
            heading(ui, note.left_top() + vec2(0., 10.), &summary, 15., MINT);
            readout(
                ui,
                note.with_max_y(note.top() + 21.),
                "next example",
                || summary.clone(),
            );
            note.set_top(note.top() + 29.);
            if button(ui, cta, action, Some(MINT)) || key(ui, Key::Enter) {
                let f = f.clone();
                let cards = *example;
                self.solve = Screen::launch(move |stop| {
                    let mut view = train(f, cards, setup, Launch::Solve, stop)?;
                    view.back = "Back to cards";
                    Ok(view)
                });
                ui.ctx().request_discard("Solve from this board");
                return false;
            }
        }
        let (tip, ink) = match &self.solve {
            Screen::Error(e) => (e.as_str(), CORAL),
            _ => (tip.as_str(), ink),
        };
        paragraph(ui, note, tip, ink);
        readout(ui, note, "next ranges", || tip.into());
        false
    }
}
