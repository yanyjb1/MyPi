// Image downscaling and compression for vision payloads: keeps images within 1568px and 800 KiB.

pub(crate) struct Prepared {
    pub(crate) format: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) original: Option<(u32, u32)>,
    pub(crate) resized: Option<(u32, u32)>,
}

impl Prepared {
    // Dimension note for the model when the image was scaled down, so coordinates map back to the source.
    pub(crate) fn note(&self) -> Option<String> {
        let (ow, oh) = self.original?;
        let (rw, rh) = self.resized?;
        if (ow, oh) == (rw, rh) || rw == 0 {
            return None;
        }
        let scale = ow as f64 / rw as f64;
        Some(format!(
            "[image: original {ow}x{oh}, resized to {rw}x{rh}; multiply coordinates by {scale:.2} to map to original]"
        ))
    }
}

#[cfg(feature = "image")]
pub(crate) fn prepare(bytes: Vec<u8>, format: &str) -> Prepared {
    imp::prepare(bytes, format)
}

#[cfg(not(feature = "image"))]
pub(crate) fn prepare(bytes: Vec<u8>, format: &str) -> Prepared {
    Prepared {
        format: format.to_string(),
        bytes,
        original: None,
        resized: None,
    }
}

#[cfg(feature = "image")]
mod imp {
    use std::io::Cursor;

    use image::codecs::jpeg::JpegEncoder;
    use image::imageops::FilterType;
    use image::{DynamicImage, GenericImageView as _, ImageFormat, Rgb, RgbImage};

    use super::Prepared;

    const MAX_SIDE: u32 = 1568;
    const TARGET_BYTES: usize = 800 * 1024;
    const SKIP_BYTES: usize = 200 * 1024;
    const QUALITY_STEPS: &[u8] = &[80, 70, 55, 40];
    const SCALE_STEPS: &[f64] = &[0.75, 0.5, 0.35, 0.25];
    const MIN_SCALE_SIDE: u32 = 100;

    struct Candidate {
        format: &'static str,
        bytes: Vec<u8>,
        size: (u32, u32),
    }

    pub(super) fn prepare(bytes: Vec<u8>, format: &str) -> Prepared {
        let Ok(img) = image::load_from_memory(&bytes) else {
            return Prepared {
                format: format.to_string(),
                bytes,
                original: None,
                resized: None,
            };
        };
        let (ow, oh) = img.dimensions();
        if ow <= MAX_SIDE && oh <= MAX_SIDE && bytes.len() <= SKIP_BYTES {
            return Prepared {
                format: format.to_string(),
                bytes,
                original: Some((ow, oh)),
                resized: Some((ow, oh)),
            };
        }

        let (tw, th) = fit_side(ow, oh, MAX_SIDE);
        let scaled = if (tw, th) == (ow, oh) {
            None
        } else {
            Some(img.resize_exact(tw, th, FilterType::Lanczos3))
        };
        let base = scaled.as_ref().unwrap_or(&img);
        let translucent = has_translucent_pixel(base);

        let mut best: Option<Candidate> = None;
        if let Some(png) = encode_png(base) {
            let cand = Candidate {
                format: "png",
                bytes: png,
                size: (tw, th),
            };
            update_best(&mut best, cand);
        }
        if !translucent && let Some(jpeg) = encode_jpeg(base, QUALITY_STEPS[0], false) {
            let cand = Candidate {
                format: "jpeg",
                bytes: jpeg,
                size: (tw, th),
            };
            update_best(&mut best, cand);
        }
        if (tw, th) == (ow, oh)
            && best.as_ref().is_none_or(|b| bytes.len() < b.bytes.len())
            && bytes.len() <= TARGET_BYTES
        {
            return Prepared {
                format: format.to_string(),
                bytes,
                original: Some((ow, oh)),
                resized: Some((ow, oh)),
            };
        }
        if best.as_ref().is_some_and(|b| b.bytes.len() <= TARGET_BYTES) {
            return finish(best.unwrap(), (ow, oh));
        }

        // Still over budget: step down JPEG quality (flattening transparent pixels onto white if PNG could not fit).
        let qualities = if translucent {
            QUALITY_STEPS
        } else {
            &QUALITY_STEPS[1..]
        };
        for &q in qualities {
            if let Some(jpeg) = encode_jpeg(base, q, translucent) {
                let cand = Candidate {
                    format: "jpeg",
                    bytes: jpeg,
                    size: (tw, th),
                };
                let fits = cand.bytes.len() <= TARGET_BYTES;
                update_best(&mut best, cand);
                if fits {
                    return finish(best.unwrap(), (ow, oh));
                }
            }
        }

        // Still over budget: step down dimensions and re-run JPEG quality ladder.
        for &factor in SCALE_STEPS {
            let sw = ((tw as f64) * factor).round() as u32;
            let sh = ((th as f64) * factor).round() as u32;
            if sw < MIN_SCALE_SIDE || sh < MIN_SCALE_SIDE {
                break;
            }
            let smaller = img.resize_exact(sw, sh, FilterType::Lanczos3);
            for &q in QUALITY_STEPS {
                if let Some(jpeg) = encode_jpeg(&smaller, q, translucent) {
                    let cand = Candidate {
                        format: "jpeg",
                        bytes: jpeg,
                        size: (sw, sh),
                    };
                    let fits = cand.bytes.len() <= TARGET_BYTES;
                    update_best(&mut best, cand);
                    if fits {
                        return finish(best.unwrap(), (ow, oh));
                    }
                }
            }
        }

        match best {
            Some(cand) => finish(cand, (ow, oh)),
            None => Prepared {
                format: format.to_string(),
                bytes,
                original: Some((ow, oh)),
                resized: Some((ow, oh)),
            },
        }
    }

    fn finish(cand: Candidate, original: (u32, u32)) -> Prepared {
        Prepared {
            format: cand.format.to_string(),
            bytes: cand.bytes,
            original: Some(original),
            resized: Some(cand.size),
        }
    }

    fn update_best(best: &mut Option<Candidate>, cand: Candidate) {
        if best
            .as_ref()
            .is_none_or(|cur| cand.bytes.len() < cur.bytes.len())
        {
            *best = Some(cand);
        }
    }

    fn fit_side(w: u32, h: u32, max_side: u32) -> (u32, u32) {
        if w <= max_side && h <= max_side {
            return (w, h);
        }
        let (mut tw, mut th) = (w as f64, h as f64);
        let limit = max_side as f64;
        if tw > limit {
            th = (th * limit / tw).round();
            tw = limit;
        }
        if th > limit {
            tw = (tw * limit / th).round();
            th = limit;
        }
        ((tw as u32).max(1), (th as u32).max(1))
    }

    fn has_translucent_pixel(img: &DynamicImage) -> bool {
        if !img.color().has_alpha() {
            return false;
        }
        img.to_rgba8().pixels().any(|p| p[3] < 255)
    }

    fn encode_png(img: &DynamicImage) -> Option<Vec<u8>> {
        let mut buf = Vec::new();
        img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
            .ok()?;
        Some(buf)
    }

    fn encode_jpeg(img: &DynamicImage, quality: u8, flatten_white: bool) -> Option<Vec<u8>> {
        let rgb = if flatten_white {
            flatten_on_white(img)
        } else {
            img.to_rgb8()
        };
        let mut buf = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality);
        encoder.encode_image(&rgb).ok()?;
        Some(buf)
    }

    fn flatten_on_white(img: &DynamicImage) -> RgbImage {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let mut out = RgbImage::new(w, h);
        for (x, y, p) in rgba.enumerate_pixels() {
            let a = p[3] as u16;
            let inv = 255 - a;
            let r = ((p[0] as u16 * a + 255 * inv + 127) / 255) as u8;
            let g = ((p[1] as u16 * a + 255 * inv + 127) / 255) as u8;
            let b = ((p[2] as u16 * a + 255 * inv + 127) / 255) as u8;
            out.put_pixel(x, y, Rgb([r, g, b]));
        }
        out
    }
}
