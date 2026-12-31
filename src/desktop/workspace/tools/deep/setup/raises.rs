use super::super::{Menu, Position, amount};
use super::{Edit, Spot, chips, felt, key};
use crate::desktop::{fields::named_input, paint::*};
use eframe::egui::*;
use wsolver::table::{MAX_RAISES, MAX_SIZES};

const NAMES: [&str; MAX_RAISES] = [
    "Open", "3-bet", "4-bet", "5-bet", "6-bet", "7-bet", "8-bet", "9-bet",
];
pub(super) struct Draft {
    rows: Vec<(String, bool)>,
}
impl Draft {
    pub(super) fn new(spot: &Spot) -> Self {
        Self::from_menus(&spot.game.raises)
    }
    fn from_menus(menus: &[Menu]) -> Self {
        let mut rows: Vec<_> = menus
            .iter()
            .map(|m| {
                (
                    m.to.iter()
                        .copied()
                        .map(amount)
                        .collect::<Vec<_>>()
                        .join(", "),
                    m.all_in,
                )
            })
            .collect();
        rows.resize_with(MAX_RAISES, Default::default);
        Self { rows }
    }
    fn read(&self, spot: &Spot, start: Option<usize>) -> Result<Spot, String> {
        let mut game = spot.game.clone();
        game.raises.clear();
        for (i, (s, all_in)) in self.rows.iter().enumerate() {
            if s.trim().is_empty() && !all_in {
                continue;
            }
            let name = NAMES[i];
            if i != game.raises.len() {
                return Err(format!(
                    "Add a size or all-in at {} before using {name}.",
                    NAMES[game.raises.len()]
                ));
            }
            let mut to = Vec::new();
            if !s.trim().is_empty() {
                for part in s.split(',') {
                    if to.len() >= MAX_SIZES {
                        return Err(format!("{name} allows up to four sizes plus all-in."));
                    }
                    let Some(v) = chips(part) else {
                        return Err(format!(
                            "{name} needs sizes in steps of 0.5 bb, separated by commas. Use up to 9999.5 bb."
                        ));
                    };
                    if v <= to.last().copied().unwrap_or(game.big_blind) {
                        return Err(format!(
                            "{name} sizes must increase from left to right and exceed 1 bb."
                        ));
                    }
                    to.push(v);
                }
            }
            game.raises.push(Menu {
                to,
                all_in: *all_in,
            });
        }
        Position::new(&game)?;
        let same = game.raises.iter().map(|m| (&m.to, m.all_in)).eq(spot
            .game
            .raises
            .iter()
            .map(|m| (&m.to, m.all_in)));
        let line = if same {
            spot.line.clone()
        } else {
            Spot::shortcut(&game, start.unwrap_or_default()).unwrap_or_default()
        };
        Ok(Spot { game, line })
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
        gap: f32,
        spot: &Spot,
        start: Option<usize>,
    ) -> Option<Edit> {
        heading(ui, head.left_center(), "Raise sizes", 20., TEXT);
        if button(
            ui,
            rect(head.right() - 306., head.top(), 134., 36.),
            "Cancel",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(Edit::Cancel);
        }
        for (i, name) in ["Standard", "Two sizes", "Shove only", "Clear sizes"]
            .into_iter()
            .enumerate()
        {
            if button(
                ui,
                rect(head.right() - 794. + i as f32 * 121., head.top(), 112., 36.),
                name,
                None,
            ) {
                match i {
                    0 => *self = Self::from_menus(&Spot::standard(spot.game.stacks.len()).raises),
                    1 => {
                        *self = Self::from_menus(&[[4, 5], [16, 20], [40, 48], [90, 110]].map(
                            |values| Menu {
                                to: values.to_vec(),
                                all_in: false,
                            },
                        ))
                    }
                    _ => {
                        *self = Self::from_menus(&[]);
                        self.rows[0].1 = i == 2;
                    }
                }
            }
        }
        let x = area.left() + area.width() * 0.54;
        let left = area.with_max_x(x - gap / 2.);
        let right = area.with_min_x(x + gap / 2.);
        panel(ui, right);
        let r = right.shrink(18.);
        let h = ((r.height() - 93.) / MAX_RAISES as f32).min(54.);
        heading(
            ui,
            r.min + vec2(0., 9.),
            "Raise to a total in big blinds",
            17.,
            TEXT,
        );
        for (i, (s, jam)) in self.rows.iter_mut().enumerate() {
            let name = NAMES[i];
            let y = r.top() + 31. + h * (i as f32 + 0.5);
            label(ui, pos2(r.left(), y), name, 15., TEXT);
            let line =
                Rect::from_center_size(pos2(r.center().x, y), vec2(r.width(), (h - 7.).min(40.)));
            named_input(
                ui,
                line.with_min_x(r.left() + 57.).with_max_x(r.right() - 100.),
                &format!("totals {i}"),
                &format!("{name} totals in bb"),
                s,
                false,
            );
            let response = keyed_button(
                ui,
                line.with_min_x(r.right() - 92.),
                if *jam { "All-in on" } else { "All-in off" },
                jam.then_some(GOLD),
                ("all-in", i),
            );
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("{name} all-in {}", if *jam { "on" } else { "off" }),
                )
            });
            if response.clicked() {
                *jam = !*jam;
            }
        }
        let value = self.read(spot, start);
        let tip=value.as_ref().err().map_or("Separate up to four totals with commas. Blinds count toward the total. Antes do not. The table offers only legal choices.",String::as_str);
        let b = r.with_min_y(r.top() + 36. + h * MAX_RAISES as f32);
        paragraph(ui, b, tip, if value.is_ok() { MUTED } else { CORAL });
        readout(ui, b, "raise help", || tip.into());
        let preview = value.as_ref().unwrap_or(spot);
        felt::show(ui, left, preview, preview.pos());
        if let Ok(next) = value
            && (button(
                ui,
                head.with_min_x(head.right() - 162.),
                "Keep sizes",
                Some(MINT),
            ) || key(ui, Key::Enter))
        {
            return Some(Edit::Use(next));
        }
        None
    }
}
