use super::*;
use wsolver::table::external::board::presets::TURN_BOARDS;
const PAGE: usize = 6;
pub(super) fn grid(
    ui: &Ui,
    b: Rect,
    index: &mut usize,
    names: &[&str; TURN_BOARDS.len()],
    with_turn: bool,
    key: fn(&Ui, Key) -> bool,
) {
    let page = *index / PAGE;
    let pages = TURN_BOARDS.len().div_ceil(PAGE);
    let start = page * PAGE;
    let header = format!("Choose a board    ·    {} of {}", page + 1, pages);
    heading(ui, b.min + vec2(0., 12.), &header, 18., TEXT);
    readout(ui, b.with_max_y(b.top() + 28.), "board gallery", || {
        header.clone()
    });
    let controls = b.with_min_y(b.bottom() - 37.);
    if page > 0
        && (button(ui, controls.with_max_x(b.left() + 125.), "Previous", None)
            || key(ui, Key::ArrowLeft))
    {
        *index = start - PAGE;
        ui.ctx().request_discard("Previous boards");
        return;
    }
    if page + 1 < pages
        && (button(ui, controls.with_min_x(b.right() - 125.), "Next", None)
            || key(ui, Key::ArrowRight))
    {
        *index = start + PAGE;
        ui.ctx().request_discard("Next boards");
        return;
    }
    for i in 0..pages {
        ui.painter().circle_filled(
            controls.center() + vec2(16. * i as f32 - 16., 0.),
            4.,
            if page == i { MINT } else { rgb(65, 81, 96) },
        );
    }
    let dx = (b.width() + 11.) / 2.;
    let dy = (b.height() - 85.) / 3.;
    for (j, &name) in names.iter().enumerate().skip(start).take(PAGE) {
        let pos = b.min + vec2((j % 2) as f32 * dx, 44. + ((j - start) / 2) as f32 * dy);
        let r = Rect::from_min_size(pos, vec2(dx - 11., dy - 11.));
        let response = hit(ui, r, ("board", j));
        let focus = response.has_focus();
        let selected = *index == j;
        let fill = if selected {
            rgb(18, 64, 60)
        } else if focus || response.hovered() {
            rgb(38, 55, 72)
        } else {
            WELL
        };
        ui.painter().rect_filled(r, 10, fill);
        if selected || focus {
            outline(ui, r, 10, if focus { TEXT } else { MINT });
        }
        let h = (r.height() - 48.).min((r.width() - 59.) * 0.34);
        let w = h * 0.715;
        let span = if with_turn {
            4. * w + 32.
        } else {
            3. * w + 12.
        };
        let x = r.center().x - span * 0.5;
        let y = r.center().y + 14. - h * 0.5;
        let (flop, turn) = TURN_BOARDS[j];
        let text = if with_turn {
            format!("{flop}{turn}")
        } else {
            flop.to_owned()
        };
        let cards = chop_solver::cards::parse_board(&text).unwrap();
        ui.painter().text(
            pos2(r.center().x, y - 21.),
            Align2::CENTER_CENTER,
            name,
            bold(15.),
            if selected { MINT } else { TEXT },
        );
        for (i, &c) in cards.iter().enumerate() {
            card(
                ui,
                rect(
                    x + (w + 6.) * i as f32 + if i == 3 { 14. } else { 0. },
                    y,
                    w,
                    h,
                ),
                c,
            );
        }
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("{name}. {}. Selected {selected}", card_names(&cards)),
            )
        });
        if response.clicked() {
            *index = j;
            ui.ctx().request_discard("Choose board");
        }
    }
}
