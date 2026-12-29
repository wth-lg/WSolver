mod filter;
use super::*;
use crate::desktop::model::{class, class_index};
use chop_solver::cards::card_name;

#[derive(Default)]
pub(crate) struct Inspector {
    selected: usize,
    opened: bool,
    filter: filter::Filter,
}

impl Inspector {
    pub(crate) fn show(&mut self, ctx: &Context, lab: &Lab, pair: &Pair) -> bool {
        let modal = Modal::new(Id::unique("lab opening hands"))
            .frame(Frame::new().fill(PANEL).inner_margin(22).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(215))
            .show(ctx, |ui| {
                let size = (ctx.content_rect().size() - Vec2::splat(80.)).min(vec2(1090., 720.));
                let (_, r) = ui.allocate_space(size);
                let p = r.min;
                heading(ui, p + vec2(0., 15.), "Opening hands", 24., TEXT);
                let summary = format!(
                    "{}   ·   First player to act   ·   Sizes in bb",
                    lab.draft.source
                );
                label(ui, p + vec2(0., 47.), summary, 15., MUTED);
                let board = &lab.draft.board;
                let start = r.right() - 118. - board.len() as f32 * 43.;
                for (i, &c) in board.iter().enumerate() {
                    card(ui, rect(start + i as f32 * 43., p.y, 37., 50.), c);
                }
                readout(
                    ui,
                    rect(p.x, p.y, r.width() - 105., 54.),
                    "opening board",
                    || {
                        format!(
                            "{} opening hands. First player to act. Board {}.",
                            lab.draft.source,
                            card_names(board)
                        )
                    },
                );
                if button(ui, rect(r.right() - 84., p.y, 84., 34.), "Close", None) {
                    return false;
                }
                let body = r.with_min_y(p.y + 75.).with_max_y(r.bottom() - 43.);
                let list = body.with_max_x(p.x + 277.);
                let previous = self.filter.matches.get(self.selected).copied();
                self.list(ui, list, pair);
                let right = body.with_min_x(list.right() + 24.);
                if let Some(&index) = self.filter.matches.get(self.selected) {
                    pair.detail(ui,right,index,lab.trials().map(trial_name), previous!=Some(index));
                    let filter=rect(right.right()-114.,right.top()+37.,114.,31.);
                    if let Some(selected)=self.filter.same_class(ui,filter,pair,index){
                        self.selected=selected;
                        self.opened=false;
                    }else{self.opened=true;}
                }else{
                    self.opened=true;
                    let help="Try a hand like KdQd or a class like KQs. Only hands in the opening range with a possible opponent appear here.";
                    heading(ui,right.min+vec2(0.,42.),"No playable hands match",20.,GOLD);
                    paragraph(ui,right.with_min_y(right.top()+70.),help,MUTED);
                    readout(ui,right,"no hands",||format!("No playable hands match. {help}"));
                }
                label(
                    ui,
                    r.left_bottom() - vec2(0., 12.),
                    "Up / Down to change hands     ·     Esc to close",
                    14.,
                    MUTED,
                );
                true
            });
        modal.inner && !modal.should_close()
    }

    fn list(&mut self, ui: &mut Ui, r: Rect, pair: &Pair) {
        ui.painter().rect_filled(r, 12, WELL);
        let r = r.shrink(10.);
        let p = r.min;
        let field = rect(p.x + 3., p.y + 33., r.width() - 6., 32.);
        if self.filter.field(ui, field) || !self.opened {
            self.filter.update(pair);
            if self.opened {
                self.selected = 0;
            }
            self.opened = false;
        }
        let n = self.filter.matches.len();
        let count = if n == 1 {
            "1 hand".into()
        } else {
            format!("{n} hands")
        };
        heading(ui, p + vec2(6., 14.), count, 16., TEXT);
        right(
            ui,
            r.right_top() + vec2(-6., 14.),
            "Largest changes first",
            14.,
            MUTED,
        );
        if n == 0 {
            return;
        }
        let y = p.y + 85.;
        label(ui, pos2(p.x + 8., y), "Hand", 13., MUTED);
        label(ui, pos2(p.x + 74., y), "Action", 13., MUTED);
        right(ui, pos2(r.right() - 15., y), "Points", 13., MUTED);
        let area = r.with_min_y(y + 17.);
        let visible = (area.height() / 39.).round().max(1.) as usize;
        let step = (area.height() / visible as f32).floor();
        let area = area.with_max_y(area.top() + step * visible as f32);
        let mut rows = ui.new_child(UiBuilder::new().max_rect(area).id_salt("ranked openings"));
        rows.shrink_clip_rect(area);
        rows.spacing_mut().item_spacing.y = 0.;
        let mut scroll = ScrollArea::vertical();
        let old = self.selected;
        let key = |k| rows.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let editing = ui.ctx().text_edit_focused();
        if key(Key::ArrowUp) {
            self.selected = old.saturating_sub(1);
        } else if key(Key::ArrowDown) {
            self.selected = (old + 1).min(n - 1);
        } else if !editing && key(Key::Home) {
            self.selected = 0;
        } else if !editing && key(Key::End) {
            self.selected = n - 1;
        }
        if !self.opened || old != self.selected {
            let top = self
                .selected
                .saturating_sub(visible / 2)
                .min(n.saturating_sub(visible));
            scroll = scroll.vertical_scroll_offset(top as f32 * step);
        }
        scroll.show_rows(&mut rows, step, n, |ui, visible| {
            for i in visible {
                let (_, tile) = ui.allocate_space(vec2(area.width() - 11., step));
                let tile = tile.shrink2(vec2(0., 2.));
                let change = &pair.changes[self.filter.matches[i]];
                let opening = &pair.openings[0];
                let cards = opening.rows.live[change.row].1;
                let c = change.column;
                let (name, color) = study_action(&opening.mix[c].0, c);
                let delta = difference(change.points);
                let selected = self.selected == i;
                let hit = hit(ui, tile, ("select opening", change.row));
                hit.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Button,
                        true,
                        selected,
                        format!(
                            "Hand {} of {n}. {}. {name} {delta} percentage points.",
                            i + 1,
                            card_names(&cards)
                        ),
                    )
                });
                if selected || hit.hovered() {
                    ui.painter().rect_filled(
                        tile,
                        7,
                        if selected { rgb(31, 75, 75) } else { PANEL },
                    );
                }
                if selected || hit.has_focus() {
                    outline(ui, tile, 7, if hit.has_focus() { TEXT } else { MINT });
                }
                if hit.clicked() {
                    self.selected = i;
                    ui.ctx().request_discard("Select a hand");
                }
                let p = tile.left_center();
                combo(
                    ui,
                    Rect::from_center_size(p + vec2(34., 0.), vec2(60., 30.)),
                    cards,
                );
                label(ui, p + vec2(74., 0.), name, 14., color);
                right(ui, tile.right_center() - vec2(7., 0.), delta, 14., TEXT);
            }
        });
    }
}

impl Pair {
    fn detail(&self, ui: &mut Ui, r: Rect, selected: usize, names: [&str; 2], reset: bool) {
        let change = &self.changes[selected];
        let first = &self.openings[0];
        let (index, cards) = first.rows.live[change.row];
        let p = r.min;
        for (i, c) in cards.into_iter().enumerate() {
            card(ui, rect(p.x + i as f32 * 54., p.y + 3., 47., 65.), c);
        }
        let name = cards.map(card_name).join("");
        let title = format!("{name}   ·   {}", class(class_index(cards)));
        heading(ui, p + vec2(124., 19.), title, 21., TEXT);
        let (message, color) = if self.provisional() {
            ("Provisional   ·   Target missed", GOLD)
        } else {
            ("Both methods met the target", MINT)
        };
        label(ui, p + vec2(124., 51.), message, 15., color);
        right(
            ui,
            r.right_top() + vec2(-2., 19.),
            format!("Rank {} of {}", selected + 1, self.changes.len()),
            14.,
            MUTED,
        );
        readout(
            ui,
            r.with_max_y(p.y + 70.).with_max_x(r.right() - 117.),
            "selected holding",
            || format!("Selected {}. {message}.", card_names(&cards)),
        );
        let width = (r.width() - 264.) * 0.5;
        let x = |i: usize| p.x + 138. + width * i as f32;
        let y = p.y + 104.;
        label(ui, pos2(p.x, y), "Action", 15., MUTED);
        for i in 0..2 {
            heading(ui, pos2(x(i), y), names[i], 16., [MINT, BLUE][i]);
        }
        right(ui, pos2(r.right() - 17., y), "Change", 15., MUTED);
        let area = r.with_min_y(y + 18.).with_max_y(r.bottom() - 102.);
        let mut rows = ui.new_child(UiBuilder::new().max_rect(area).id_salt(("actions", index)));
        rows.shrink_clip_rect(area);
        rows.spacing_mut().item_spacing.y = 0.;
        let step = (area.height() / first.mix.len() as f32).clamp(58., 82.);
        let mut scroll = ScrollArea::vertical();
        if reset {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show_rows(&mut rows, step, first.mix.len(), |ui, visible| {
            for j in visible {
                let (_, tile) = ui.allocate_space(vec2(area.width() - 11., step));
                let y = tile.center().y;
                if j == change.column && change.points != 0. {
                    ui.painter()
                        .rect_filled(tile.shrink2(vec2(0., 3.)), 8, WELL);
                }
                let a = &first.mix[j].0;
                opening_label(ui, pos2(p.x + 7., y), a, j, 15.);
                let f = self.openings.each_ref().map(|o| o.rows.frequency(index, j));
                let shown = f.map(results::percent);
                for i in 0..2 {
                    let color = [MINT, BLUE][i];
                    heading(ui, pos2(x(i), y - 9.), &shown[i], 17., TEXT);
                    let bar = rect(x(i), y + 9., width - 29., 7.);
                    ui.painter().rect_filled(bar, 4, LINE);
                    ui.painter().rect_filled(
                        bar.with_max_x(bar.left() + bar.width() * f[i] as f32),
                        4,
                        color,
                    );
                }
                let delta = difference((f[1] - f[0]) * 100.);
                right(
                    ui,
                    pos2(r.right() - 17., y),
                    format!("{delta} pts"),
                    15.,
                    TEXT,
                );
                readout(ui, tile, ("hand difference", j), || {
                    format!(
                        "{}. {} {}. {} {}. Change {delta} percentage points.",
                        action(a, j).0,
                        names[0],
                        shown[0],
                        names[1],
                        shown[1]
                    )
                });
            }
        });
        let note = r.with_min_y(r.bottom() - 91.);
        heading(
            ui,
            note.min + vec2(0., 11.),
            "Reading the difference",
            16.,
            TEXT,
        );
        let meaning = format!(
            "A positive change means {} uses this action more often than {}. We calculate percentage points before rounding. The target measures the whole game, so a single hand can still vary.",
            names[1], names[0]
        );
        paragraph(ui, note.with_min_y(note.top() + 29.), &meaning, MUTED);
        readout(ui, note, "point meaning", || meaning.clone());
    }
}
