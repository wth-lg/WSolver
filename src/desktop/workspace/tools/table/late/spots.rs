use super::*;
use wsolver::table::streets::{Node, Street};

const SHORT: [&str; 3] = ["BTN", "SB", "BB"];

#[derive(Debug)]
pub(super) struct Spot {
    pub node: usize,
    pub back: Option<usize>,
    pub seat: usize,
    pub line: String,
    pub pot: f64,
    pub moves: Vec<Move>,
}

#[derive(Debug)]
pub(super) struct Move {
    pub text: String,
    pub then: String,
    pub next: Option<usize>,
}

impl Spot {
    pub fn list(policy: &Profile) -> Vec<Self> {
        let mut spots = Vec::new();
        Self::visit(policy.tree().root(), None, String::new(), &mut spots);
        spots
    }
    fn visit(n: Node<'_>, back: Option<usize>, line: String, spots: &mut Vec<Self>) {
        let actor = n.actor().unwrap();
        let pot = n.committed().iter().sum::<u32>() as f64 / 4.;
        let mut moves = Vec::new();
        let mut children = Vec::new();
        for (a, child) in n.choices() {
            let cost = (child.committed()[actor] - n.committed()[actor]) as f64 / 4.;
            let (text, short) = match a {
                Action::Fold => ("Fold".into(), "fold".into()),
                Action::Check => ("Check".into(), "check".into()),
                Action::Call => (format!("Call {cost} bb"), "call".into()),
                Action::RaiseTo(t) => {
                    let total = t as f64 / 4.;
                    let open = n.bets().iter().max() == Some(&4);
                    let verb = if open { "Open" } else { "Raise to" };
                    (format!("{verb} {total} bb"), format!("{total}"))
                }
            };
            let (then, next) = match (child.actor(), child.street()) {
                (None, _) => ("End".into(), None),
                (Some(s), Street::Preflop) => {
                    let prefix = if line.is_empty() {
                        String::new()
                    } else {
                        format!("{line}  ›  ")
                    };
                    children.push((child, format!("{prefix}{} {short}", SHORT[actor - 3])));
                    (SHORT[s - 3].to_string(), Some(child.index()))
                }
                _ => ("Flop".into(), Some(child.index())),
            };
            moves.push(Move { text, then, next });
        }
        let line = if line.is_empty() {
            LINES[0].into()
        } else {
            line
        };
        spots.push(Self {
            node: n.index(),
            back,
            seat: actor - 3,
            line,
            pot,
            moves,
        });
        for (next, path) in children {
            Self::visit(next, Some(n.index()), path, spots);
        }
    }
    pub fn actor(&self) -> &'static str {
        SEATS[self.seat]
    }
}

impl Study {
    pub fn current(&self) -> &Spot {
        self.spots.iter().find(|s| s.node == self.node).unwrap()
    }

    pub fn overview(&self, ui: &Ui, row: Rect, area: Rect, gap: f32, focus: bool) -> Option<usize> {
        heading(ui, row.left_center(), "All 14 spots", 19., TEXT);
        label(
            ui,
            row.left_center() + vec2(145., 0.),
            "BTN button    ·    SB small blind    ·    BB big blind    ·    Numbers show total bets in bb",
            15.,
            MUTED,
        );
        if button(
            ui,
            row.with_min_x(row.right() - 146.),
            "Back to chart",
            None,
        ) {
            return Some(self.node);
        }
        let width = (area.width() - gap) * 0.5;
        let height = (area.height() + 8.) / 7.;
        let mut choice = None;
        for (i, s) in self.spots.iter().enumerate() {
            let b = rect(
                area.left() + (i / 7) as f32 * (width + gap),
                area.top() + (i % 7) as f32 * height,
                width,
                height - 8.,
            );
            let selected = s.node == self.node;
            let resp = hit(ui, b, ("spot", s.node));
            let title = format!("{:02}   {}", i + 1, s.actor());
            let c = self.prices.chart(s.node).unwrap();
            let odds = chart::rate(c.total.weight / f64::from(c.total.dealt));
            let info = format!("Pot {} bb   ·   {odds} of deals", s.pot);
            resp.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    resp.enabled(),
                    selected,
                    format!("{title}. {}. {info}", s.line),
                )
            });
            if resp.clicked() {
                choice = Some(s.node);
            }
            if focus && selected {
                resp.request_focus();
            }
            let hot = resp.hovered() || resp.has_focus();
            let p = ui.painter();
            p.rect_filled(
                b,
                10,
                if selected {
                    rgb(24, 57, 61)
                } else if hot {
                    rgb(43, 57, 77)
                } else {
                    rgb(24, 31, 43)
                },
            );
            outline(
                ui,
                b,
                10,
                if resp.has_focus() {
                    TEXT
                } else if selected {
                    MINT
                } else if hot {
                    MUTED
                } else {
                    LINE
                },
            );
            let left = b.left_center() + vec2(16., -12.);
            heading(ui, left, &title, 16., if selected { MINT } else { TEXT });
            right(ui, b.right_center() - vec2(16., 12.), info, 14., MUTED);
            label(ui, left + vec2(0., 25.), &s.line, 15., TEXT);
        }
        choice
    }
}
