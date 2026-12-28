use super::*;

pub(super) const ROWS: usize = 5;
pub(super) fn last_page(n: usize) -> usize {
    n.saturating_sub(1) / ROWS * ROWS
}

pub(super) fn pager(ui: &Ui, r: Rect, offset: &mut usize, n: usize) {
    *offset = (*offset).min(last_page(n));
    if n <= ROWS {
        return;
    }
    let p = r.left_bottom() - vec2(0., 37.);
    if *offset > 0 && button(ui, rect(p.x, p.y, 74., 36.), "Previous", None) {
        *offset -= ROWS;
    }
    if *offset + ROWS < n && button(ui, rect(p.x + 154., p.y, 70., 36.), "More", None) {
        *offset += ROWS;
    }
    text(
        ui,
        p + vec2(88., 18.),
        format!("{} / {}", *offset / ROWS + 1, n.div_ceil(ROWS)),
        14.,
        TEXT,
    );
}

pub(super) fn confirm(
    ui: &Ui,
    r: Rect,
    title: &str,
    what: &str,
    label: &str,
    action: Intent,
) -> Option<Intent> {
    text(ui, r.min + vec2(0., 18.), title, 24., TEXT);
    text(ui, r.min + vec2(0., 90.), what, 18., TEXT);
    control(
        ui,
        rect(r.left(), r.top() + 145., 184., 42.),
        label,
        false,
        false,
    )
    .clicked()
    .then_some(action)
}

impl Panel {
    pub(super) fn list(&mut self, ui: &mut Ui, r: Rect, first: bool) -> Option<Intent> {
        let p = r.min;
        text(ui, p + vec2(0., 18.), "Personal drills", 26., TEXT);
        if !self.draft.is_empty()
            && control(
                ui,
                rect(r.right() - 264., p.y, 142., 36.),
                &format!("Edit draft ({})", self.draft.len()),
                false,
                false,
            )
            .clicked()
        {
            return Some(Intent::Open(Page::Draft));
        }
        let book = self.book.as_ref()?;
        let n = book.entries().count();
        if n == 0 {
            text(
                ui,
                p + vec2(0., 118.),
                "Keep a river decision to play again",
                23.,
                TEXT,
            );
            text(
                ui,
                p + vec2(0., 165.),
                "Open Study, choose a hand and select Keep hand. Name your drill and save it here on this Mac.",
                16.,
                MUTED,
            );
            return None;
        }
        text(
            ui,
            p + vec2(0., 67.),
            "Replay the saved hands and choices. Scores use the strategy you saved.",
            16.,
            MUTED,
        );
        pager(ui, r, &mut self.offset, n);
        for (i, (ticket, set)) in book.entries().enumerate().skip(self.offset).take(ROWS) {
            let row = rect(
                p.x,
                p.y + 98. + (i - self.offset) as f32 * 72.,
                r.width(),
                64.,
            );
            ui.painter().rect_filled(row, 10, WELL);
            let (done, total) = set.progress();
            let view = set.resume();
            let (status, start) = match view {
                View::Ready => (
                    format!(
                        "{} {}",
                        set.count(),
                        if set.count() == 1 {
                            "question"
                        } else {
                            "questions"
                        }
                    ),
                    "Start",
                ),
                View::Question(_) => (format!("Question {} of {total}", done + 1), "Resume"),
                View::Feedback { .. } => (format!("Answer {done} of {total}"), "Resume"),
                View::Complete { .. } => (format!("Completed {total} of {total}"), "Summary"),
            };
            let prefix = if set.missed_only() {
                "Misses   ·   "
            } else {
                ""
            };
            text(ui, row.min + vec2(16., 20.), set.name(), 18., TEXT);
            text(
                ui,
                row.min + vec2(16., 45.),
                format!("{prefix}{status}"),
                14.,
                MUTED,
            );
            for (j, (title, page)) in [(start, Page::Run(i)), ("Delete", Page::Delete(i))]
                .into_iter()
                .enumerate()
            {
                let b = keyed_button(
                    ui,
                    rect(
                        r.right() - 260. + 128. * j as f32,
                        row.top() + 13.,
                        116.,
                        38.,
                    ),
                    title,
                    (j == 0).then_some(MINT),
                    (i, j),
                );
                b.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("{title} {}", set.name()))
                });
                if first && i == self.offset && j == 0 {
                    b.request_focus();
                }
                if b.clicked() {
                    return Some(if j == 0 && matches!(view, View::Ready) {
                        Intent::Edit(i, ticket, Action::Start)
                    } else {
                        Intent::Open(page)
                    });
                }
            }
        }
        None
    }
}
