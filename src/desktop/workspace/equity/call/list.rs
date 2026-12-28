use super::*;
use chop_solver::cards::parse_board;

#[derive(Default)]
pub(super) struct List {
    pub(super) query: String,
    pub(super) hits: Option<Vec<usize>>,
    pub(super) reveal: bool,
}

impl List {
    pub(super) fn row(&self, pos: usize) -> usize {
        self.hits.as_ref().map_or(pos, |indices| indices[pos])
    }

    fn search(&mut self, chart: &Chart) {
        self.reveal = true;
        self.hits = if self.query.trim().is_empty() {
            None
        } else {
            let mut hits = Vec::new();
            if self.query.len() <= 80 {
                let text = self.query.replace("10", "T");
                if let Ok(cards) = parse_board(&text)
                    && (1..=4).contains(&cards.len())
                {
                    hits.extend(chart.rows.iter().enumerate().filter_map(|(i, r)| {
                        cards.iter().all(|c| r.hand.cards.contains(c)).then_some(i)
                    }));
                }
            }
            Some(hits)
        };
    }
}

impl Report {
    pub(super) fn hands(&mut self, ui: &mut Ui, r: Rect, p: Price) -> usize {
        panel(ui, r);
        let r = r.shrink(14.);
        let (x, y, w) = (r.left(), r.top(), r.width());
        heading(ui, pos2(x, y + 9.), "Find cards", 16., TEXT);
        right(ui, pos2(r.right(), y + 9.), "e.g. Ac Ad", 13., MUTED);
        let edit = rect(x, y + 27., w - 66., 32.);
        let mut changed = field(ui, edit, "Find cards", &mut self.list.query, false);
        if button(ui, rect(r.right() - 60., y + 27., 60., 32.), "Clear", None) {
            self.list.query.clear();
            changed = true;
        }
        if changed {
            self.list.search(&self.chart);
            self.selected = 0;
        }
        let n = self
            .list
            .hits
            .as_ref()
            .map_or(self.chart.rows.len(), Vec::len);
        let list = r.with_min_y(y + 94.);
        if n == 0 {
            let msg =
                "No matches. Enter one to four different cards in your hands, or clear the search.";
            paragraph(ui, list, msg, MUTED);
            readout(ui, list, "no matches", || msg.into());
            return 0;
        }
        let width = w - 12.;
        let center = width * 0.71;
        label(ui, pos2(x, y + 77.), "Hand", 13., MUTED);
        right(ui, pos2(x + center, y + 77.), "Share", 13., MUTED);
        right(ui, pos2(x + width - 4., y + 77.), "Call gain", 13., MUTED);
        let mut child = ui.new_child(UiBuilder::new().max_rect(list).id_salt("call candidates"));
        child.shrink_clip_rect(list);
        let mut area = ScrollArea::vertical().auto_shrink([false, false]);
        if std::mem::take(&mut self.list.reveal) {
            let center = self.selected as f32 * (34. + child.spacing().item_spacing.y) + 17.;
            area = area.vertical_scroll_offset((center - list.height() / 2.).max(0.));
        }
        area.show_rows(&mut child, 34., n, |ui, visible| {
            for i in visible {
                let row = &self.chart.rows[self.list.row(i)];
                let (_, tile) = ui.allocate_space(vec2(width, 34.));
                let b = hit(ui, tile, ("price row", row.hand.cards));
                if b.clicked() {
                    self.selected = i;
                    ui.ctx().request_discard("Selected Omaha hand");
                }
                let active = self.selected == i;
                if active || b.hovered() || b.has_focus() {
                    ui.painter()
                        .rect_filled(tile, 6, if active { rgb(32, 69, 72) } else { LINE });
                }
                if b.has_focus() {
                    outline(ui, tile.shrink(1.), 6, TEXT);
                }
                let org = tile.left_center();
                for (j, pair) in row.hand.cards.as_chunks::<2>().0.iter().enumerate() {
                    combo(
                        ui,
                        rect(org.x + 3. + j as f32 * 56., org.y - 15., 56., 30.),
                        *pair,
                    );
                }
                let (share, gain, color) = if let Some(o) = row.outcome {
                    let v = call_gain(p, o);
                    let near = v == 0.;
                    let s = if near {
                        "Even".into()
                    } else if v.abs() >= 10000. || v.abs() < 0.005 {
                        format!("{v:+.1e}")
                    } else {
                        format!("{v:+.2}")
                    };
                    (
                        percent(o.equity()),
                        s,
                        if near {
                            GOLD
                        } else if v > 0. {
                            MINT
                        } else {
                            CORAL
                        },
                    )
                } else {
                    (String::new(), "Blocked".into(), MUTED)
                };
                let size = if share.len() > 7 { 11. } else { 13. };
                right(ui, org + vec2(center, 0.), &share, size, TEXT);
                right(ui, org + vec2(width - 4., 0.), &gain, 13., color);
                b.widget_info(|| {
                    WidgetInfo::selected(
                        Role::RadioButton,
                        true,
                        active,
                        format!(
                            "{}. Share {share}. Call gain {gain}.",
                            card_names(&row.hand.cards)
                        ),
                    )
                });
            }
        });
        n
    }
}
