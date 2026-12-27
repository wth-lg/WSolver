use super::*;
use wsolver::Stop;

const SEAT: [&str; 2] = ["OOP", "IP"];
const COLOR: [Color32; 2] = [MINT, GOLD];

fn share(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        rate(p)
    } else {
        format!("{:.2}%", p * 100.)
    }
}

fn rate(p: f64) -> String {
    if p > 0. && p < 0.000001 {
        "<0.0001%".into()
    } else {
        format!("{:.4}%", p * 100.)
    }
}

impl Comparison {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        index: usize,
    ) -> Result<Option<usize>, String> {
        let node = &study.decisions[index];
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 15.), "Compare ranges", 24., TEXT);
        for (i, &c) in study.board.iter().enumerate() {
            card(ui, rect(x + 211. + i as f32 * 32., y - 3., 27., 36.), c);
        }
        let status = if study.stopped == Stop::Target {
            "Target met"
        } else {
            "Provisional"
        };
        let context = format!(
            "{} to act   ·   {}   ·   {status}",
            SEAT[self.actor],
            node.amounts()
        );
        right(
            ui,
            pos2(r.right(), y + 15.),
            context,
            15.,
            if study.stopped == Stop::Target {
                TEXT
            } else {
                GOLD
            },
        );
        let street = ["Flop", "Turn", "River"][study.board.len() - 3];
        let path = std::iter::once(street)
            .chain(node.path.iter().map(|(_, s)| s.as_str()))
            .collect::<Vec<_>>()
            .join("   ›   ");
        ui.painter().text(
            pos2(x, y + 49.),
            Align2::LEFT_CENTER,
            &path,
            fit(ui, &path, 15., 500.),
            MINT,
        );
        right(
            ui,
            pos2(r.right(), y + 49.),
            format!("Chance of this line   {}", rate(node.line_probability)),
            14.,
            MUTED,
        );
        ui.painter()
            .hline(r.x_range(), y + 68., Stroke::new(1., LINE));

        let mut pick = None;
        let group_area = rect(x, y + 78., 448., 0.);
        let step = 29.;
        for (i, (name, dx)) in [("Made hand", 8.), ("OOP share", 167.), ("IP share", 318.)]
            .into_iter()
            .enumerate()
        {
            heading(
                ui,
                group_area.min + vec2(dx, 12.),
                name,
                14.,
                [TEXT, MINT, GOLD][i],
            );
        }
        let top = y + 105.;
        let mut reveal = false;
        for (i, group) in self.groups.iter().enumerate() {
            let area = rect(x, top + i as f32 * step, 448., step - 2.);
            if category(ui, area, i, group, self.group == i) {
                self.group = i;
                reveal = true;
                for seat in [1 - self.actor, self.actor] {
                    if let Some(&id) = group.indices[seat].first() {
                        pick = Some((seat, id));
                        break;
                    }
                }
            }
        }
        let list_y = top + self.groups.len() as f32 * step + 11.;
        let group = &self.groups[self.group];
        for seat in 0..2 {
            let area = rect(x + seat as f32 * 229., list_y, 219., y + 511. - list_y);
            if let Some(id) = self.holdings(ui, area, seat, &group.indices[seat], reveal) {
                pick = Some((seat, id));
            }
        }
        if let Some((seat, id)) = pick {
            let deals = distribution(study, index)?;
            self.focus = Focus::new(&deals, node, &self.hands, seat, id)?;
            ui.ctx().request_discard("Changed holding");
        }

        let panel = rect(x + 465., y + 81., 453., 430.);
        ui.painter().rect_filled(panel, 13, WELL);
        let h = &self.hands[self.focus.seat][self.focus.index];
        self.inspector(ui, panel.shrink(16.), node, h, pick.is_some());
        label(
            ui,
            pos2(x + 124., r.bottom() - 18.),
            "Shares include both ranges, prior actions and card removal.",
            14.,
            MUTED,
        );
        if let Some(grid) = self.focus.grid_index {
            let title = format!("Show {} in Study", h.name);
            if button(
                ui,
                rect(r.right() - 190., r.bottom() - 37., 190., 37.),
                &title,
                Some(MINT),
            ) {
                return Ok(Some(grid));
            }
        } else {
            let tip = if self.focus.seat == self.actor {
                "EVs unavailable for this hand.".into()
            } else {
                format!("Select an {} hand to open it in Study.", SEAT[self.actor])
            };
            right(ui, r.right_bottom() - vec2(0., 18.), tip, 14., TEXT);
        }
        Ok(None)
    }

    fn holdings(
        &self,
        ui: &mut Ui,
        r: Rect,
        seat: usize,
        ids: &[usize],
        reset: bool,
    ) -> Option<usize> {
        let name = format!("{}   ·   {} combos", SEAT[seat], ids.len());
        heading(ui, r.left_top() + vec2(5., 12.), name, 14., COLOR[seat]);
        let body = r.with_min_y(r.top() + 31.);
        ui.painter().rect_filled(body, 9, WELL);
        if ids.is_empty() {
            label(
                ui,
                body.min + vec2(12., 23.),
                "None in this group",
                14.,
                MUTED,
            );
            return None;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(body.shrink(4.))
                .id_salt(("holdings", seat)),
        );
        child.shrink_clip_rect(body);
        let mut scroll = ScrollArea::vertical();
        if reset {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let mut chosen = None;
        scroll.show_rows(&mut child, 32., ids.len(), |ui, visible| {
            for i in visible {
                let id = ids[i];
                let h = &self.hands[seat][id];
                let (_, tile) = ui.allocate_space(vec2(r.width() - 19., 32.));
                let active = self.focus.seat == seat && self.focus.index == id;
                let pick = hit(ui, tile, ("holding", seat, id));
                pick.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Button,
                        true,
                        active,
                        format!("{} {}", SEAT[seat], h.name),
                    )
                });
                if pick.clicked() {
                    chosen = Some(id);
                }
                if active || pick.hovered() || pick.has_focus() {
                    let fill = if active {
                        WELL.lerp_to_gamma(COLOR[seat], 0.2)
                    } else {
                        LINE
                    };
                    ui.painter().rect_filled(tile, 6, fill);
                    outline(ui, tile, 6, if active { COLOR[seat] } else { MUTED });
                }
                let p = tile.left_center();
                combo(ui, rect(p.x + 6., p.y - 12., 56., 24.), h.combo.cards);
                label(ui, p + vec2(71., 0.), &h.name, 14., TEXT);
                right(
                    ui,
                    tile.right_center() - vec2(5., 0.),
                    share(h.share),
                    14.,
                    TEXT,
                );
            }
        });
        chosen
    }

    fn inspector(&self, ui: &mut Ui, r: Rect, node: &Decision, h: &Holding, reset: bool) {
        let p = r.left_top();
        let focus = &self.focus;
        let other = 1 - focus.seat;
        for (i, c) in h.combo.cards.into_iter().enumerate() {
            card(ui, rect(p.x + 49. * i as f32, p.y, 42., 56.), c);
        }
        let title = format!("{} holds {}", SEAT[focus.seat], h.name);
        heading(ui, p + vec2(108., 12.), title, 19., TEXT);
        right(
            ui,
            r.right_top() + vec2(0., 12.),
            share(h.share),
            16.,
            COLOR[focus.seat],
        );
        let made = if h.made.plays_board() {
            format!("{} · Plays the board", h.made.label())
        } else {
            h.made.label().into()
        };
        label(ui, p + vec2(108., 41.), made, 14., MUTED);
        let other_hands = &self.hands[other];
        let summary = format!(
            "Blocks {} of {} live {} hands",
            focus.blocked.len(),
            other_hands.len(),
            SEAT[other]
        );
        heading(ui, p + vec2(0., 83.), summary, 15., TEXT);
        let block = rect(p.x, p.y + 100., r.width(), 64.);
        if focus.blocked.is_empty() {
            label(
                ui,
                block.left_top() + vec2(0., 15.),
                "No opposing hand uses either card.",
                14.,
                MUTED,
            );
        } else {
            let mut child = ui.new_child(UiBuilder::new().max_rect(block).id_salt("blocked hands"));
            child.shrink_clip_rect(block);
            let mut scroll = ScrollArea::vertical();
            if reset {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show_rows(
                &mut child,
                29.,
                focus.blocked.len().div_ceil(2),
                |ui, range| {
                    for i in range {
                        let (_, row) = ui.allocate_space(vec2(block.width() - 12., 29.));
                        for (j, id) in focus.blocked.chunks(2).nth(i).unwrap().iter().enumerate() {
                            let o = &other_hands[*id];
                            let at = row.left_center() + vec2(205. * j as f32, 0.);
                            let shared = h
                                .combo
                                .cards
                                .iter()
                                .copied()
                                .filter(|&c| o.combo.holds(c))
                                .map(card_name)
                                .collect::<Vec<_>>()
                                .join(" ");
                            combo(ui, rect(at.x, at.y - 11., 56., 22.), o.combo.cards);
                            label(ui, at + vec2(61., 0.), &o.name, 14., TEXT);
                            label(
                                ui,
                                at + vec2(109., 0.),
                                format!("shares {shared}"),
                                13.,
                                CORAL,
                            );
                        }
                    }
                },
            );
        }
        ui.painter()
            .hline(r.x_range(), p.y + 172., Stroke::new(1., LINE));
        let fixed_actor = self.actor == focus.seat;
        let actor = SEAT[self.actor];
        if node.mix.is_empty() || focus.mix.is_empty() {
            paragraph(
                ui,
                r.with_min_y(p.y + 193.),
                "Some hands have no available EVs. Deal shares include all live hands. The action comparison is hidden.",
                GOLD,
            );
            return;
        }
        heading(
            ui,
            p + vec2(0., 197.),
            format!("{actor} actions"),
            16.,
            TEXT,
        );
        right(ui, p + vec2(201., 197.), "All deals", 13., MUTED);
        right(
            ui,
            p + vec2(313., 197.),
            format!("Given {}", h.name),
            13.,
            MUTED,
        );
        right(ui, p + vec2(r.width(), 197.), "Change", 13., MUTED);
        for (i, ((a, base), given)) in node
            .actions
            .iter()
            .zip(&node.mix)
            .zip(&focus.mix)
            .enumerate()
        {
            let y = 229. + i as f32 * 34.;
            let (name, color) = action(a, i);
            ui.painter().text(
                p + vec2(0., y),
                Align2::LEFT_CENTER,
                &name,
                fit(ui, &name, 14., 105.),
                color,
            );
            right(ui, p + vec2(201., y), rate(*base), 14., TEXT);
            right(ui, p + vec2(313., y), rate(*given), 14., TEXT);
            let delta = (given - base) * 100.;
            let (text, ink) = if delta.abs() < 0.00005 {
                ("0.0000 pp".into(), MUTED)
            } else {
                (
                    format!("{delta:+.4} pp"),
                    if delta > 0. { MINT } else { CORAL },
                )
            };
            right(ui, p + vec2(r.width(), y), text, 14., ink);
        }
        let hint = if fixed_actor {
            format!(
                "This is {actor}’s own hand strategy. Select a {} holding to see how blockers change the mix. Changes are in percentage points (pp).",
                SEAT[other]
            )
        } else {
            format!(
                "{actor} cannot see {}. Removing incompatible hands changes the mix of deals. Each hand keeps its strategy. Changes are in percentage points (pp).",
                h.name
            )
        };
        paragraph(ui, r.with_min_y(p.y + 325.), hint, MUTED);
    }
}

fn category(ui: &Ui, r: Rect, id: usize, group: &Group, active: bool) -> bool {
    let response = hit(ui, r, ("made", id));
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, active, group.label));
    let fill = if active {
        rgb(37, 61, 76)
    } else if response.hovered() || response.has_focus() {
        LINE
    } else {
        WELL
    };
    ui.painter().rect_filled(r, 6, fill);
    let p = r.left_center();
    heading(ui, p + vec2(8., 0.), group.label, 14., TEXT);
    for (i, &value) in group.share.iter().enumerate() {
        let x = p.x + 145. + 151. * i as f32;
        let track = rect(x, p.y - 3., 61., 6.);
        ui.painter().rect_filled(track, 3, LINE);
        ui.painter()
            .rect_filled(track.with_max_x(x + 61. * value as f32), 3, COLOR[i]);
        right(ui, pos2(x + 140., p.y), share(value), 13., COLOR[i]);
    }
    response.clicked()
}
