use super::*;
use wsolver::table::external::board::Config;

#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub threads: usize,
    pub mb: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            threads: 8,
            mb: 512,
        }
    }
}

impl Preview {
    pub(super) fn trial(
        &self,
        line: &Line,
        live: usize,
        request: Budget,
    ) -> Result<Board, &'static str> {
        let levels = request.sizes.levels(live);
        if let Page::Deal(d) = &self.page {
            let study = self.past.last().unwrap();
            study.fit.advance(
                d.index,
                d.card
                    .ok_or("Choose the new card to see the memory estimate.")?,
                levels,
                20000,
            )
        } else {
            line.flop(self.cards, levels, 20000)
        }
    }
}

impl Budget {
    pub(super) fn settings(self, b: &Board) -> (Config, u32) {
        let live = b.tree().root().live_mask().count_ones() as usize;
        let (batches, price) = self.counts(live);
        let rule = self.current(live, b.cards().len());
        (
            Config {
                batches,
                draws: 16,
                rule,
                threads: self.limits.threads,
                max_memory_mb: self.limits.mb,
            },
            price,
        )
    }

    pub(super) fn machine(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        board: Result<&Board, &'static str>,
    ) {
        heading(ui, head.left_center(), "Mac limits", 19., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 175.),
            "Review options",
            Some(MINT),
        ) || key(ui, Key::Escape)
        {
            self.resources = false;
            ui.ctx().request_discard("Review board limits");
            return;
        }
        panel(ui, area);
        let b = area.shrink(24.);
        let at = |x, y| b.min + vec2(x, y);
        let select = |y, title: &str, sizes: &[usize], current: &mut usize, unit: &str| {
            heading(ui, at(0., y), title, 16., TEXT);
            let w = (b.width() + 8.) / sizes.len() as f32;
            for (j, &v) in sizes.iter().enumerate() {
                let cell = rect(b.left() + j as f32 * w, b.top() + y + 25., w - 8., 43.);
                let name = if v >= 4096 {
                    format!("{} GiB", v / 1024)
                } else {
                    format!("{v}{unit}")
                };
                if button(ui, cell, &name, (*current == v).then_some(BLUE)) {
                    *current = v;
                    ui.ctx().request_discard("Recalculate memory estimate");
                }
            }
        };
        select(
            12.,
            "Maximum workers",
            &[1, 2, 4, 6, 8, 12, 16],
            &mut self.limits.threads,
            "",
        );
        select(
            123.,
            "Working memory limit",
            &[8, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192],
            &mut self.limits.mb,
            " MiB",
        );
        let info = b.with_min_y(b.top() + 224.);
        ui.painter().rect_filled(info, 11, WELL);
        let p = info.shrink(23.);
        let unit = if self.limits.threads == 1 {
            "worker"
        } else {
            "workers"
        };
        let plan = board.and_then(|b| {
            b.plan(self.settings(b).0)
                .map(|s| (s, b.tree().node_count()))
        });
        let (main, detail, color) = match plan {
            Ok((plan, n)) => {
                let bytes = plan.reserved_bytes as f64 / 1048576.;
                let w = plan.workers;
                let desc = format!(
                    "{n} positions    ·    {w} of {} {unit}    ·    {bytes:.1} MiB reserved",
                    self.limits.threads
                );
                let estimate = if board.is_ok_and(Board::exact_river) {
                    "One worker covers both ranges in one pass per batch. Adding workers here would repeat the same work."
                } else if w < self.limits.threads {
                    "The selected limits or available tasks reduce the worker count. The solver will use the same deals."
                } else {
                    "Smaller worker counts leave other apps more room. The same choices use the same deals on every worker count."
                };
                (desc, estimate, MINT)
            }
            Err(e) => ("Estimate unavailable".into(), e, CORAL),
        };
        let note = "This estimate covers training arrays and worker stacks. It excludes the app, earlier results, the betting tree and system overhead. Pricing uses the same limits with a separate estimate.";
        heading(ui, p.min + vec2(0., 11.), &main, 19., color);
        paragraph(ui, p.with_min_y(p.top() + 42.), detail, TEXT);
        paragraph(ui, p.with_min_y(p.top() + 100.), note, MUTED);
        readout(ui, p, "board memory", || {
            format!(
                "Maximum {} {unit}. Limit {} MiB. {main}. {detail} {note}",
                self.limits.threads, self.limits.mb
            )
        });
    }
}
