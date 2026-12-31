//! Shared table of starting hands. Missing mixes have no frequency bar.
use crate::desktop::{model::class, paint::*};
use eframe::egui::*;
use wsolver::table::Action;

pub(super) fn color(a: Action) -> Color32 {
    match a {
        Action::Fold => rgb(129, 157, 198),
        Action::Call | Action::Check => MINT,
        Action::RaiseTo(_) => GOLD,
    }
}

pub(in super::super) fn action_color(actions: &[Action], a: Action) -> Color32 {
    if let Action::RaiseTo(to) = a
        && actions
            .iter()
            .any(|x| matches!(*x,Action::RaiseTo(n) if n<to))
    {
        CORAL
    } else {
        color(a)
    }
}

pub(super) fn rate(p: f64) -> String {
    if p > 0. && p < 0.001 {
        "<0.1%".into()
    } else if p < 1. && p > 0.999 {
        ">99.9%".into()
    } else {
        format!("{:.1}%", 100. * p)
    }
}

pub(in super::super) struct Grid<'a> {
    pub actions: &'a [Action],
    pub focus: bool,
    pub pool: Option<&'a [bool; 169]>,
}

impl Grid<'_> {
    pub(in super::super) fn draw<'a>(
        &self,
        ui: &Ui,
        r: Rect,
        selected: &mut usize,
        policy: impl Fn(usize) -> Option<&'a [f64]>,
    ) {
        let pool = self.pool;
        let size = (r.size() + vec2(2., 2.)) / 13.;
        let tile = |i: usize| {
            Rect::from_min_size(
                r.min + vec2((i % 13) as f32 * size.x, (i / 13) as f32 * size.y),
                size - vec2(2., 2.),
            )
        };
        let resp = hit(ui, r, "table hands");
        let hot = resp
            .hover_pos()
            .and_then(|p| (0..169).find(|&i| tile(i).contains(p)));
        if self.focus || resp.clicked() {
            resp.request_focus();
        }
        if resp.clicked_by(PointerButton::Primary)
            && let Some(i) = hot
        {
            *selected = i;
        }
        if resp.has_focus() {
            for (k, d) in [
                (Key::ArrowLeft, -1),
                (Key::ArrowRight, 1),
                (Key::ArrowUp, -13),
                (Key::ArrowDown, 13),
            ] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, k)) {
                    ui.memory_mut(|m| m.move_focus(FocusDirection::None));
                    *selected = selected.saturating_add_signed(d).min(168);
                }
            }
            outline(ui, r.expand(3.), 5, TEXT);
        }
        resp.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "Starting hands. {}. Use arrow keys to browse.",
                    class(*selected)
                ),
            )
        });
        for i in 0..169 {
            let b = tile(i);
            let active = i == *selected;
            let eligible = pool.is_some_and(|mask| mask[i]);
            let mix = policy(i).filter(|_| pool.is_none());
            let bg = if active {
                TEXT
            } else if Some(i) == hot {
                rgb(64, 86, 113)
            } else if eligible {
                rgb(24, 72, 72)
            } else if mix.is_none() {
                WELL
            } else {
                rgb(42, 56, 76)
            };
            ui.painter().rect_filled(b, 4, bg);
            let mut t = b;
            if let Some(mix) = mix {
                t.max.y -= b.height() * 0.24;
                let mut x = b.left();
                for (&a, &p) in self.actions.iter().zip(mix) {
                    let width = b.width() * p as f32;
                    if width > 0. {
                        ui.painter().rect_filled(
                            rect(x, t.bottom(), width, b.bottom() - t.bottom()),
                            0,
                            action_color(self.actions, a),
                        );
                    }
                    x += width;
                }
            }
            if eligible {
                let line = rect(
                    b.center().x - b.width() * 0.28,
                    b.bottom() - 4.,
                    b.width() * 0.56,
                    2.,
                );
                ui.painter()
                    .rect_filled(line, 1, if active { INK } else { MINT });
            }
            let fg = if active {
                INK
            } else if eligible {
                TEXT
            } else if mix.is_none() {
                MUTED
            } else {
                TEXT
            };
            ui.painter().text(
                t.center(),
                Align2::CENTER_CENTER,
                class(i),
                bold((size.x * 0.37).clamp(11., 16.)),
                fg,
            );
            if active {
                outline(ui, b, 4, TEXT);
            }
        }
    }
}
