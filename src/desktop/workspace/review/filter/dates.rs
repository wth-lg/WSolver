use super::*;
use history::Date;

#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct Span {
    pub start: Date,
    pub end: Date,
}

impl Span {
    pub fn contains(self, day: Date) -> bool {
        (self.start..=self.end).contains(&day)
    }

    pub fn label(self) -> String {
        format!("{} – {}", self.start, self.end)
    }
}

pub(super) struct Editor {
    start: String,
    end: String,
    source: String,
    focus: bool,
}

impl Filter {
    pub(super) fn dates_button(&mut self, ui: &mut Ui, r: Rect, records: &[Record]) -> bool {
        if button(ui, r, "Dates", self.dates.map(|_| MINT)) {
            let days = records
                .iter()
                .filter_map(|r| r.played.as_ref().map(|p| p.day));
            let first = days.clone().min();
            let source = match (first, days.max()) {
                (Some(a), Some(b)) => {
                    format!("List spans {a} to {b}    ·    {} undated", self.undated)
                }
                _ => "No dated records in this list. Choose All dates to include them.".into(),
            };
            self.calendar = Some(Editor {
                start: self
                    .dates
                    .map(|s| s.start)
                    .or(first)
                    .map(|d| d.to_string())
                    .unwrap_or_default(),
                end: self
                    .dates
                    .filter(|s| s.start.week_end() != Some(s.end))
                    .map(|s| s.end.to_string())
                    .unwrap_or_default(),
                source,
                focus: true,
            });
        }
        let Some(editor) = &mut self.calendar else {
            return false;
        };
        let modal = Modal::new(Id::unique("review dates"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ui.ctx(), |ui| editor.show(ui));
        let cancel = modal.should_close();
        if cancel || modal.inner.is_some() {
            self.calendar = None;
            ui.ctx().request_discard("Return to Review");
        }
        if !cancel
            && let Some(span) = modal.inner
            && self.dates != span
        {
            self.dates = span;
            return true;
        }
        false
    }
}

impl Editor {
    fn span(&self) -> Result<Span, &'static str> {
        let invalid = "Enter a real date as YYYY-MM-DD.";
        let start = Date::parse(self.start.trim()).ok_or(invalid)?;
        let end = if self.end.trim().is_empty() {
            start
                .week_end()
                .ok_or("Enter an end date within year 9999.")?
        } else {
            Date::parse(self.end.trim()).ok_or(invalid)?
        };
        if start > end {
            return Err("Choose an end date on or after the first day.");
        }
        Ok(Span { start, end })
    }

    fn show(&mut self, ui: &mut Ui) -> Option<Option<Span>> {
        let (_, r) = ui.allocate_space(vec2(504., 306.));
        let at = |x, y| r.min + vec2(x, y);
        heading(ui, at(0., 14.), "Dates played", 22., TEXT);
        label(ui, at(0., 51.), &self.source, 15., TEXT);
        label(
            ui,
            at(0., 78.),
            "Use the first date printed by the site, with no time zone conversion.",
            14.,
            MUTED,
        );
        let mut enter = false;
        for (x, title, field, hint) in [
            (0., "From", &mut self.start, "YYYY-MM-DD"),
            (260., "Through", &mut self.end, "Blank for one week"),
        ] {
            let id = Id::unique(("review dates", title));
            if self.focus {
                TextEdit::store_state(ui.ctx(), id, Default::default());
            }
            let name = ui
                .put(
                    Rect::from_min_size(at(x, 104.), vec2(244., 20.)),
                    Label::new(RichText::new(title).strong().color(TEXT)).halign(Align::Min),
                )
                .id;
            let edit = Filter::query_field(
                ui,
                Rect::from_min_size(at(x, 130.), vec2(244., 36.)),
                id,
                field,
                hint,
            )
            .labelled_by(name);
            if self.focus && x == 0. {
                edit.request_focus();
            }
            enter |= edit.lost_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter));
        }
        self.focus = false;
        let span = self.span();
        match span {
            Ok(s) => heading(
                ui,
                at(0., 195.),
                format!("{}   ·   Both days included", s.label()),
                16.,
                MINT,
            ),
            Err(msg) => label(ui, at(0., 195.), msg, 15., CORAL),
        }
        label(
            ui,
            at(0., 226.),
            "A date range hides undated records. Other filters stay in place.",
            14.,
            MUTED,
        );
        if button(
            ui,
            Rect::from_min_size(at(0., 268.), vec2(115., 38.)),
            "All dates",
            None,
        ) {
            return Some(None);
        }
        if button(
            ui,
            Rect::from_min_size(at(254., 268.), vec2(100., 38.)),
            "Cancel",
            None,
        ) {
            ui.close();
        }
        if let Ok(span) = span
            && (button(
                ui,
                Rect::from_min_size(at(366., 268.), vec2(138., 38.)),
                "Apply dates",
                Some(MINT),
            ) || enter)
        {
            return Some(Some(span));
        }
        None
    }
}
