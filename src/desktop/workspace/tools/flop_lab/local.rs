use super::*;
use crate::desktop::store::private::ArchiveFile;
use crate::desktop::workspace::tools::deep::book::{Book, Item};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Record {
    text: String,
    setup: FlopStudy,
}
impl TryFrom<String> for Record {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Ok(Self {
            setup: open::decode(&text)?.setup,
            text,
        })
    }
}
impl From<Record> for String {
    fn from(r: Record) -> Self {
        r.text
    }
}
impl PartialEq for Record {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}
impl Item for Record {
    const FILE: ArchiveFile = ArchiveFile {
        folder: "Flop setups",
        name: "flops.json",
        limit: 2 * 1024 * 1024,
        changed: "Saved flops changed in another window. Reload to see them.",
    };
    fn check_setup(&self) -> Result<(), String> {
        // Every record comes from the same public checks as a pasted flop.
        Ok(())
    }
}

pub(super) struct Save {
    name: String,
    item: Result<Record, String>,
    status: Option<Result<(), String>>,
}
impl Save {
    pub(super) fn new(input: Result<String, String>) -> Self {
        Self {
            name: String::new(),
            item: input.and_then(Record::try_from),
            status: None,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect) -> bool {
        heading(ui, head.left_center(), "Save flop setup", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 159.),
            "Back to setup",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let a = area.with_max_x(area.center().x - 6.);
        let b = area.with_min_x(area.center().x + 6.);
        panel(ui, b);
        let b = b.shrink(24.);
        let item = match &self.item {
            Ok(r) => r,
            Err(e) => {
                paragraph(ui, a, e, CORAL);
                readout(ui, a, "flop save error", || e.clone());
                return false;
            }
        };
        if let Ok(snap) = felt::Snapshot::new(item.setup.clone()) {
            felt::table(ui, a, snap.view(snap.setup.source.example));
        }
        let at = |y| b.min + vec2(0., y);
        let band = |y, h| rect(b.left(), at(y).y, b.width(), h);
        heading(ui, at(10.), "Keep this flop", 20., TEXT);
        let note = "Save the cards, earlier bets and solver settings on this Mac. Find them in Flop lab under Saved flops.";
        paragraph(ui, band(49., 95.), note, TEXT);
        label(ui, at(165.), "Name    ·    Up to 32 characters", 15., MUTED);
        if crate::desktop::fields::named_input(
            ui,
            band(188., 43.),
            "local flop name",
            "Flop setup name",
            &mut self.name,
            false,
        ) {
            self.status = None;
        }
        if button(ui, band(248., 44.), "Save on this Mac", Some(MINT)) {
            self.status =
                Some(Book::load().and_then(|mut book| book.save(&self.name, item.clone())));
            ui.ctx().request_repaint();
        }
        let (msg, ink) = match &self.status {
            None => (
                "Opening this setup builds fresh strategies. Your current solve settings stay in place.",
                MUTED,
            ),
            Some(Ok(())) => (
                "Saved on this Mac. Reopen from Flop lab, then Saved flops.",
                MINT,
            ),
            Some(Err(e)) => (e.as_str(), CORAL),
        };
        paragraph(ui, b.with_min_y(at(323.).y), msg, ink);
        readout(ui, b, "save flop", || format!("{note} {msg}"));
        false
    }
}
