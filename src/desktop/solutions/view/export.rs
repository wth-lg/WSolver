//! Review one validated save. Only the destination path leaves the AppKit callback.
use super::*;
use std::path::PathBuf;

type Destination = Option<PathBuf>;

pub(super) struct Review {
    pub file: files::Prepared,
    pub name: String,
    focus: bool,
    picker: Option<Job<Destination>>,
}

impl Review {
    pub fn new(file: files::Prepared) -> Self {
        Self {
            file,
            name: "Poker study".into(),
            focus: true,
            picker: None,
        }
    }

    pub fn show(&mut self, ctx: &Context) -> Option<Result<Destination, String>> {
        let modal = Modal::new(Id::unique("export study"))
            .frame(Frame::new().inner_margin(24).corner_radius(16).fill(PANEL))
            .show(ctx, |ui| self.contents(ui));
        let back = self.picker.is_none() && modal.should_close();
        modal.inner.or_else(|| back.then_some(Ok(None)))
    }

    fn contents(&mut self, ui: &mut Ui) -> Option<Result<Destination, String>> {
        let ctx = ui.ctx().clone();
        ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
            node.set_modal();
            node.set_label("Export saved solution");
        });
        ui.set_width(540.);
        ui.spacing_mut().item_spacing.y = 10.;
        ui.label(
            RichText::new("Export saved solution")
                .font(bold(23.))
                .color(TEXT),
        );
        let source = self.file.preview();
        ui.add(Label::new(RichText::new(&source.name).font(bold(17.)).color(MINT)).truncate());
        let cards = source
            .cards
            .iter()
            .copied()
            .map(chop_solver::cards::card_name)
            .collect::<Vec<_>>()
            .join(" ");
        ui.label(
            RichText::new(format!(
                "{}  ·  {cards}  ·  {}",
                source.street,
                solver(source.method)
            ))
            .color(TEXT),
        );
        ui.label(&source.decision);
        ui.label(&self.file.summary);
        ui.separator();
        ui.label("The .wsol file includes the board, both player ranges, bet sizes, solve settings, saved decision and strategy. Anyone with the file can read it.");
        ui.label(
            RichText::new("The original name, save date, history, notes and scores stay here.")
                .color(MUTED),
        );
        if let Some(picker) = &self.picker {
            ui.label("Choose a new filename or cancel in the Mac save panel.");
            return picker.poll(&ctx);
        }
        let title = ui.label(RichText::new("Study name inside the copy").color(TEXT));
        let id = ui.make_persistent_id("export name");
        if self.focus {
            TextEdit::store_state(&ctx, id, Default::default());
        }
        let edit = ui
            .add(
                TextEdit::singleline(&mut self.name)
                    .id(id)
                    .char_limit(64)
                    .desired_width(f32::INFINITY)
                    .margin(8),
            )
            .labelled_by(title.id);
        if std::mem::take(&mut self.focus) {
            edit.request_focus();
        }
        let valid = files::valid_export_name(&self.name);
        if valid {
            ui.label(
                RichText::new("Choose a new .wsol filename. Existing files cannot be replaced.")
                    .color(MUTED),
            );
        } else {
            ui.label(
                RichText::new(
                    "Use plain ASCII without outer spaces, a leading dot, slashes or colons.",
                )
                .color(CORAL),
            );
        }
        let (_, row) = ui.allocate_space(vec2(540., 40.));
        if button(ui, row.with_max_x(row.left() + 96.), "Back", None) {
            return Some(Ok(None));
        }
        if valid
            && button(
                ui,
                row.with_min_x(row.right() - 184.),
                "Choose location…",
                Some(MINT),
            )
            && !repeating(ui)
        {
            match choose(&ctx, &self.name) {
                Ok(job) => self.picker = Some(job),
                Err(e) => return Some(Err(e)),
            }
        }
        None
    }
}

#[cfg(target_os = "macos")]
fn panel(name: &str) -> Result<objc2::rc::Retained<objc2_app_kit::NSSavePanel>, String> {
    use objc2_foundation::NSString;
    let main = objc2::MainThreadMarker::new().ok_or("Open the Mac save panel from Library.")?;
    let panel = objc2_app_kit::NSSavePanel::savePanel(main);
    panel.setTitle(Some(&NSString::from_str("Export saved solution")));
    panel.setPrompt(Some(&NSString::from_str("Export")));
    panel.setMessage(Some(&NSString::from_str(
        "Choose a new .wsol file. WSolver cannot replace an existing file.",
    )));
    panel.setNameFieldStringValue(&NSString::from_str(&format!("{name}.wsol")));
    panel.setExtensionHidden(false);
    panel.setCanSelectHiddenExtension(false);
    panel.setShowsTagField(false);
    Ok(panel)
}

#[cfg(target_os = "macos")]
fn choose(ctx: &Context, name: &str) -> Result<Job<Destination>, String> {
    Ok(present(ctx, panel(name)?))
}

#[cfg(target_os = "macos")]
pub(super) fn present(
    ctx: &Context,
    picker: objc2::rc::Retained<objc2_app_kit::NSSavePanel>,
) -> Job<Destination> {
    use objc2_app_kit::{NSModalResponseCancel, NSModalResponseOK};
    let source = picker.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    picker.beginWithCompletionHandler(&block2::RcBlock::new(move |reply| {
        let result = if reply == NSModalResponseCancel {
            Ok(None)
        } else if reply == NSModalResponseOK {
            source
                .URL()
                .filter(|url| url.isFileURL())
                .and_then(|url| url.to_file_path())
                .map(Some)
                .ok_or_else(|| "Choose a local file on this Mac.".into())
        } else {
            Err("The Mac file panel could not open. Try again.".into())
        };
        let _ = tx.send(result);
        ctx.request_repaint();
    }));
    Job(rx)
}

#[cfg(not(target_os = "macos"))]
fn choose(_: &Context, _: &str) -> Result<Job<Destination>, String> {
    Err("Export is available on macOS.".into())
}
