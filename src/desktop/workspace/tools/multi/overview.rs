use super::*;

pub(super) struct Ranges {
    pub rows: [String; 3],
    pub lesson: Option<String>,
    expanded: [bool; 3],
}

impl Ranges {
    pub fn new(s: &Study) -> Self {
        let board = parse_board(&s.board).unwrap_or_default();
        let n = 52 - board.len();
        let possible = n * (n - 1) / 2;
        let mut lesson = None;
        let mut expanded = [false; 3];
        let rows = std::array::from_fn(|i| {
            let text = &s.ranges[i];
            if text.trim().eq_ignore_ascii_case("all") {
                return format!("All hands   ·   {possible} combinations");
            }
            if text.len() <= 39 {
                return text.split_whitespace().collect::<Vec<_>>().join(" ");
            }
            let Some((live, mass)) = editor::support(text, &board) else {
                return "Check range".into();
            };
            expanded[i] = true;
            let seat = i + 1;
            let noun = if live == 1 { "hand" } else { "hands" };
            if lesson.is_none() && mass < live as f64 {
                let weight = if mass < 0.01 {
                    format!("{mass:.3e}")
                } else if live as f64 - mass < 0.005 {
                    format!("just under {live}")
                } else {
                    format!("{mass:.2}")
                };
                lesson = Some(format!(
                    "Seat {seat} has {live} possible {noun} with a total weight of {weight}. After solving, choose Explore hand → Range map to compare their moves."
                ));
            }
            format!(
                "{live} {noun}   ·   {:.2}% of {possible}",
                live as f64 * 100. / possible as f64
            )
        });
        Self {
            rows,
            lesson,
            expanded,
        }
    }

    pub fn line(&self, ui: &Ui, row: Rect, seat: usize, editable: bool) -> bool {
        let open = editable && self.expanded[seat];
        let rect = rect(
            row.left(),
            row.center().y + 1.,
            row.width() - if open { 94. } else { 0. },
            21.,
        );
        crate::desktop::deal::fit(ui, rect, &self.rows[seat], 14., MUTED);
        if !open {
            return false;
        }
        let b = keyed_button(
            ui,
            Rect::from_center_size(pos2(row.right() - 42., rect.center().y), vec2(84., 23.)),
            "Full text",
            None,
            ("read range", seat),
        );
        b.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, format!("Read Seat {} range", seat + 1))
        });
        b.clicked()
    }
}
