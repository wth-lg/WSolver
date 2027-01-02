use super::{
    Desk, State,
    model::{COMPACT_MEMORY, Ceiling, Limits, schedule_name},
    paint::*,
};
use eframe::egui::*;

impl Desk {
    pub(super) fn memory_review(&mut self, ui: &Ui, area: Rect) -> bool {
        let State::Failed(problem) = &self.state else {
            return false;
        };
        let body = &problem.message;
        let native =
            body.starts_with("tree exceeds the ") && body.contains("MiB budget or node limit");
        if problem.ceiling.is_none()
            && problem.retry_mib.is_none()
            && !native
            && !body.starts_with(COMPACT_MEMORY)
        {
            return false;
        }
        let retry = problem
            .retry_mib
            .filter(|_| self.live.is_none() && !self.draining(ui));
        let current = self.setup.limits.max_memory_mb;
        let solver = self
            .setup
            .limits
            .compact
            .map_or("Native", |v| schedule_name(v.schedule()));
        let cap = format!("{} GiB", Limits::LOCAL_MIB / 1024);
        let w = (area.width() - 56.).min(484.);
        let h = if retry.is_none() {
            224.
        } else if self.setup.limits.compact.is_none() {
            362.
        } else {
            328.
        };
        let p = area.center() - vec2(w, h) * 0.5;
        let x = p.x;
        let y = p.y;
        heading(ui, pos2(x, y + 8.), "Check your spot", 14., MUTED);
        right(
            ui,
            pos2(x + w, y + 8.),
            if retry.is_some() {
                solver.to_string()
            } else {
                format!("{solver}   ·   {cap} local")
            },
            14.,
            MUTED,
        );
        let (title, tone, tip, row) = if let Some(mib) = retry {
            let r = rect(x, y + 74., w, 84.);
            ui.painter().rect_filled(r, 10, WELL);
            outline(ui, r, 10, LINE);
            for (i, (name, amount, color)) in [
                ("Current limit", format!("{current} MiB"), TEXT),
                ("Needed", format!("{mib} MiB"), MINT),
                ("Local maximum", cap.clone(), TEXT),
            ]
            .into_iter()
            .enumerate()
            {
                let at = x + i as f32 * w / 3.;
                if i != 0 {
                    ui.painter().vline(
                        at,
                        r.top() + 19. ..=r.bottom() - 19.,
                        Stroke::new(1., LINE),
                    );
                }
                label(ui, pos2(at + 17., r.top() + 24.), name, 13., MUTED);
                heading(ui, pos2(at + 17., r.top() + 53.), amount, 20., color);
            }
            (
                "This spot fits locally",
                MINT,
                "Raise the limit and solve with the same cards, ranges and bets. Leave room for the app and macOS.",
                176.,
            )
        } else if matches!(problem.ceiling, Some(Ceiling::Nodes)) {
            (
                "Too many decisions",
                GOLD,
                "The betting tree exceeds the node limit. More memory won’t fix this. Try fewer bet or raise sizes.",
                80.,
            )
        } else if matches!(problem.ceiling, Some(Ceiling::Memory)) {
            (
                "Above the local limit",
                GOLD,
                "Check memory to review your options. Fewer bet sizes or a narrower range can make the game smaller.",
                80.,
            )
        } else if native {
            (
                "Check the size of this tree",
                GOLD,
                "Review the estimate. If the tree has too many decisions, try fewer bet sizes or raises.",
                80.,
            )
        } else {
            (
                "Review the memory limit",
                GOLD,
                "Check memory for other options, or reduce the number of bet sizes. Your spot is unchanged.",
                80.,
            )
        };
        heading(ui, pos2(x, y + 44.), title, 25., tone);
        let detail = body;
        if retry.is_some() {
            paragraph(ui, rect(x, y + row, w, 44.), tip, TEXT);
        } else {
            paragraph(ui, rect(x, y + row, w, 52.), detail, TEXT);
            paragraph(ui, rect(x, y + row + 48., w, 52.), tip, MUTED);
        }
        let open = rect(x, y + h - 40., (w - 12.) / 2., 40.);
        let intro = if retry.is_some() { h - 110. } else { h - 42. };
        if retry.is_some() && self.setup.limits.compact.is_none() {
            paragraph(ui, rect(x, y + 219., w, 40.), detail, MUTED);
        }
        readout(ui, rect(x, y, w, intro), "memory review", || {
            format!("Check your spot. {solver}. {title}. {detail} Local maximum {cap}. {tip}")
        });
        if button(ui, open, "Open solve settings", None) {
            self.limits.open(self.setup.limits);
        }
        if button(
            ui,
            open.translate(vec2(open.width() + 12., 0.)),
            "Check memory",
            retry.is_none().then_some(MINT),
        ) {
            self.limits.check_memory(self.setup.limits);
            ui.ctx()
                .request_discard("Check this spot's memory requirement");
        }
        if let Some(mib) = retry
            && button(
                ui,
                rect(x, y + h - 98., w, 46.),
                &format!("Use {mib} MiB & solve"),
                Some(MINT),
            )
            && !ui.input(|i| {
                i.events.iter().any(|event| {
                    matches!(
                        event,
                        Event::Key {
                            key: Key::Enter | Key::Space,
                            repeat: true,
                            ..
                        }
                    )
                })
            })
        {
            self.setup.limits.max_memory_mb = mib;
            self.solve(ui.ctx(), None);
            ui.ctx()
                .request_discard("Solve within the approved memory limit");
        }

        true
    }
}
