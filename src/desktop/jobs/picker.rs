//! The chooser filters the view. Each reader still validates the selected file.
use super::{Context, Job};
use std::path::PathBuf;

pub(in crate::desktop) fn open(
    ctx: &Context,
    title: &str,
    prompt: &str,
    message: &str,
    extensions: &[&str],
) -> Result<Job<Option<PathBuf>>, String> {
    Ok(present(
        ctx,
        panel(title, prompt, message, extensions)?.into_super(),
    ))
}

fn panel(
    title: &str,
    prompt: &str,
    message: &str,
    extensions: &[&str],
) -> Result<objc2::rc::Retained<objc2_app_kit::NSOpenPanel>, String> {
    use objc2_foundation::{NSArray, NSString};
    let main = objc2::MainThreadMarker::new().ok_or("Open the file panel on the main thread.")?;
    let p = objc2_app_kit::NSOpenPanel::openPanel(main);
    p.setTitle(Some(&NSString::from_str(title)));
    p.setPrompt(Some(&NSString::from_str(prompt)));
    p.setMessage(Some(&NSString::from_str(message)));
    let types = extensions
        .iter()
        .map(|s| NSString::from_str(s))
        .collect::<Vec<_>>();
    #[expect(
        deprecated,
        reason = "UTType requires an extra binding. The reader checks the file."
    )]
    p.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&types)));
    p.setAllowsOtherFileTypes(false);
    p.setCanChooseFiles(true);
    p.setCanChooseDirectories(false);
    p.setAllowsMultipleSelection(false);
    p.setResolvesAliases(false);
    p.setCanDownloadUbiquitousContents(false);
    Ok(p)
}

pub(in crate::desktop) fn present(
    ctx: &Context,
    picker: objc2::rc::Retained<objc2_app_kit::NSSavePanel>,
) -> Job<Option<PathBuf>> {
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
