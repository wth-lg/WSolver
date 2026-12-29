use super::*;

pub(super) fn show(
    ui: &Ui,
    study: &Study,
    current: usize,
    dialog: &mut Dialog,
    drill: Option<&Drill>,
) -> ModalResponse<bool> {
    Modal::new(Id::unique("practice drill"))
        .frame(
            Frame::new()
                .inner_margin(26)
                .corner_radius(16)
                .fill(PANEL)
                .stroke(Stroke::new(1., LINE)),
        )
        .backdrop_color(Color32::from_black_alpha(190))
        .show(ui.ctx(), |ui| {
            let size = if drill.is_some() {
                if on_target(study) {
                    vec2(890., 544.)
                } else {
                    vec2(620., 230.)
                }
            } else {
                vec2(552., dialog.presets.height())
            };
            let (_, r) = ui.allocate_space(size);
            let (start, leave) = match drill {
                Some(set) => (set.results(ui, r, study, &mut dialog.browse), "Free play"),
                None => {
                    if dialog.presets.overlay(ui, r, &mut dialog.focus) {
                        return false;
                    }
                    let before = dialog.focus;
                    let ready = dialog.focus.configure(ui, r, study, current);
                    dialog
                        .presets
                        .editor(ui, r, dialog.focus, before != dialog.focus);
                    (ready, "Cancel")
                }
            };
            if button(ui, rect(r.left(), r.bottom() - 38., 120., 38.), leave, None) {
                ui.close();
            }
            start && !repeating(ui)
        })
}

impl Focus {
    fn configure(&mut self, ui: &Ui, r: Rect, study: &Study, current: usize) -> bool {
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(15.), "Practice drill", 25., TEXT);
        label(
            ui,
            at(49.),
            "This decision follows the selected Study line. Whole street uses all reached lines.",
            14.,
            MUTED,
        );
        options(
            ui,
            r,
            78.,
            "Train",
            &mut self.current,
            &[(false, "Whole street"), (true, "This decision")],
        );
        options(
            ui,
            r,
            129.,
            "Your seat",
            &mut self.seat,
            &[
                (None, "Either seat"),
                (Some(0), "Out of position"),
                (Some(1), "In position"),
            ],
        );
        options(
            ui,
            r,
            180.,
            "Action",
            &mut self.facing,
            &[
                (None, "Any action"),
                (Some(true), "Facing a bet"),
                (Some(false), "Free to check"),
            ],
        );
        options(
            ui,
            r,
            231.,
            "Questions",
            &mut self.size,
            &[(5, "5"), (10, "10"), (20, "20")],
        );
        let count = self.lines(study, current).count();
        if count == 0 {
            heading(
                ui,
                at(293.),
                "No eligible hands. Try Whole street, Either seat or Any action.",
                16.,
                GOLD,
            );
        } else {
            let noun = if count == 1 { "decision" } else { "decisions" };
            heading(
                ui,
                at(293.),
                format!("{count} reached {noun}  ·  Only hands with EVs. Draws can repeat."),
                15.,
                MINT,
            );
        }
        label(
            ui,
            at(318.),
            "Draws follow line and hand odds. Retries pause the set. Leaving Practice ends it.",
            14.,
            MUTED,
        );
        count > 0
            && button(
                ui,
                rect(r.right() - 150., r.bottom() - 38., 150., 38.),
                "Start drill",
                Some(MINT),
            )
    }
}

fn options<T: Copy + Eq>(
    ui: &Ui,
    r: Rect,
    y: f32,
    title: &str,
    value: &mut T,
    choices: &[(T, &str)],
) {
    heading(ui, r.min + vec2(0., y + 18.), title, 15., TEXT);
    let width = (r.width() - 110.) / choices.len() as f32;
    for (i, &(v, name)) in choices.iter().enumerate() {
        let b = rect(
            r.left() + 118. + width * i as f32,
            r.top() + y,
            width - 8.,
            36.,
        );
        if button(ui, b, name, (*value == v).then_some(MINT)) {
            *value = v;
        }
    }
}
