//! Decode one local still on a worker. Only the upright, opaque RGB
//! pixels reach the review screen and text recognizer.
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, Limits, RgbImage,
    codecs::{
        jpeg::JpegDecoder,
        png::{PngDecoder, PngEncoder},
    },
};
use std::{
    fs::File,
    io::{Cursor, Read},
    mem::MaybeUninit,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::Path,
};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const SIDE: u32 = 4096;
const PIXELS: u64 = 8_000_000;
const FILE: &str = "Choose a downloaded PNG or JPEG on this Mac, outside linked folders.";
const LENGTH: &str = "Use an image up to 8 MiB. Crop it to include the headings and all rows.";
const SIZE: &str = "Crop the image to 8 million pixels or less, up to 4,096 pixels on each side.";
const FORMAT: &str = "Use a still PNG or JPEG. Try opening it in Preview and exporting a new copy.";

// macOS <sys/resource.h>. TN3150 recommends per-thread opt-out before
// opening the file. This also covers a change after a metadata check.
const MATERIALIZE: libc::c_int = 3;
const THREAD: libc::c_int = 1;
const OFF: libc::c_int = 1;

unsafe extern "C" {
    fn getiopolicy_np(kind: libc::c_int, scope: libc::c_int) -> libc::c_int;
    fn setiopolicy_np(kind: libc::c_int, scope: libc::c_int, policy: libc::c_int) -> libc::c_int;
}
struct Policy(libc::c_int);
impl Drop for Policy {
    fn drop(&mut self) {
        // SAFETY: the saved integer came from the same kind and thread.
        unsafe {
            setiopolicy_np(MATERIALIZE, THREAD, self.0);
        }
    }
}

fn local(path: &Path) -> Result<Vec<u8>, &'static str> {
    // SAFETY: both calls take only integer arguments from sys/resource.h.
    let old = unsafe { getiopolicy_np(MATERIALIZE, THREAD) };
    if old < 0 || unsafe { setiopolicy_np(MATERIALIZE, THREAD, OFF) } != 0 {
        return Err(FILE);
    }
    let _policy = Policy(old);
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| FILE)?;
    let info = file.metadata().map_err(|_| FILE)?;
    if !info.is_file() {
        return Err(FILE);
    }
    let mut fs = MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: the descriptor stays open. Read only after successful fstatfs.
    if unsafe { libc::fstatfs(file.as_raw_fd(), fs.as_mut_ptr()) } != 0
        || unsafe { fs.assume_init() }.f_flags & libc::MNT_LOCAL as u32 == 0
    {
        return Err(FILE);
    }
    if info.len() > MAX_BYTES {
        return Err(LENGTH);
    }
    let mut bytes = Vec::with_capacity(info.len() as usize);
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| FILE)?;
    if bytes.len() as u64 != info.len() {
        return Err("The file changed while reading. Select it again.");
    }
    Ok(bytes)
}

pub struct Picture(RgbImage);

impl Picture {
    /// Call off the UI thread. No link following or remote downloads.
    pub fn open(path: &Path) -> Result<Self, &'static str> {
        Self::decode(&local(path)?)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() as u64 > MAX_BYTES {
            return Err(LENGTH);
        }
        let mut limits = Limits::default();
        limits.max_alloc = Some(96 * 1024 * 1024);
        let data = Cursor::new(bytes);
        match image::guess_format(bytes) {
            Ok(ImageFormat::Png) => {
                let decoder = PngDecoder::with_limits(data, limits.clone()).map_err(|_| FORMAT)?;
                if decoder.is_apng().map_err(|_| FORMAT)? {
                    return Err(FORMAT);
                }
                Self::pixels(decoder, limits)
            }
            Ok(ImageFormat::Jpeg) => {
                Self::pixels(JpegDecoder::new(data).map_err(|_| FORMAT)?, limits)
            }
            _ => Err(FORMAT),
        }
    }
    fn pixels(mut decoder: impl ImageDecoder, mut limits: Limits) -> Result<Self, &'static str> {
        let (w, h) = decoder.dimensions();
        if w == 0 || h == 0 || w > SIDE || h > SIDE || u64::from(w) * u64::from(h) > PIXELS {
            return Err(SIZE);
        }
        limits.max_image_width = Some(SIDE);
        limits.max_image_height = Some(SIDE);
        decoder.set_limits(limits).map_err(|_| SIZE)?;
        let orientation = decoder.orientation().map_err(|_| FORMAT)?;
        let mut image = DynamicImage::from_decoder(decoder).map_err(|_| FORMAT)?;
        image.apply_orientation(orientation);
        if !image.color().has_alpha() {
            return Ok(Self(image.into_rgb8()));
        }
        let mut rgba = image.into_rgba8();
        for p in rgba.pixels_mut() {
            let a = u16::from(p[3]);
            for c in &mut p.0[..3] {
                *c = ((u16::from(*c) * a + 255 * (255 - a) + 127) / 255) as u8;
            }
        }
        Ok(Self(DynamicImage::ImageRgba8(rgba).into_rgb8()))
    }

    pub fn size(&self) -> [usize; 2] {
        [self.0.width() as usize, self.0.height() as usize]
    }
    pub fn rgb(&self) -> &[u8] {
        self.0.as_raw()
    }

    /// Encode only the pixels shown in the review, without source metadata.
    pub fn png(&self) -> Result<Vec<u8>, &'static str> {
        let mut bytes = Vec::new();
        PngEncoder::new(&mut bytes)
            .write_image(
                self.rgb(),
                self.0.width(),
                self.0.height(),
                ExtendedColorType::Rgb8,
            )
            .map_err(|_| FORMAT)?;
        Ok(bytes)
    }
}
