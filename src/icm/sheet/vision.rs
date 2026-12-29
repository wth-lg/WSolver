//! Apple Vision on a foreground-selected image. Never give the framework a
//! path or the original byte stream. All Objective-C state stays on the worker.
use super::{
    layout::{self, Reading, Word},
    picture::Picture,
};
use objc2::{AnyThread, rc::autoreleasepool};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};
use std::sync::atomic::{AtomicBool, Ordering};

const READ: &str = "Could not read text on this Mac. Try a sharper crop or paste the table.";
const CROP: &str = "Crop to one table with its headings and up to ten places.";

/// Perform off the UI thread. Cancellation suppresses results, including
/// those from an already running synchronous request. The caller retains
/// the same picture for human review.
pub fn recognize(picture: &Picture, stop: &AtomicBool) -> Result<Option<Reading>, String> {
    let cancelled = || stop.load(Ordering::Relaxed);
    if cancelled() {
        return Ok(None);
    }
    let bytes = picture.png()?;
    if cancelled() {
        return Ok(None);
    }
    let observations = autoreleasepool(|_| read_pixels(bytes));
    if cancelled() {
        return Ok(None);
    }
    layout::read(&observations?).map(Some)
}

fn read_pixels(bytes: Vec<u8>) -> Result<Vec<Word>, &'static str> {
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setUsesLanguageCorrection(false);
    request.setRecognitionLanguages(&NSArray::from_retained_slice(&[NSString::from_str(
        "en-US",
    )]));
    let data = NSData::from_vec(bytes);
    let handler = VNImageRequestHandler::initWithData_options(
        VNImageRequestHandler::alloc(),
        &data,
        &NSDictionary::new(),
    );
    let requests = NSArray::<VNRequest>::from_slice(&[&request]);
    handler.performRequests_error(&requests).map_err(|_| READ)?;
    let results = request.results().ok_or(READ)?;
    if !(2..=48).contains(&results.count()) {
        return Err(CROP);
    }
    let mut words = Vec::with_capacity(results.count());
    for i in 0..results.count() {
        let item = results.objectAtIndex(i);
        let best = item.topCandidates(1).firstObject().ok_or(READ)?;
        let value = best.string();
        if value.length() > 96 {
            return Err(CROP);
        }
        // SAFETY: Each item is a recognized text observation returned by
        // this request. The normalized rectangle is a by-value CGRect.
        let rect = unsafe { item.boundingBox() };
        words.push(Word {
            text: value.to_string(),
            left: rect.origin.x as f32,
            top: (1. - rect.origin.y - rect.size.height) as f32,
            width: rect.size.width as f32,
            height: rect.size.height as f32,
            confidence: best.confidence(),
        });
    }
    Ok(words)
}
