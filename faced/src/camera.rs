use crate::{Observation, Sample};
use anyhow::{Result, ensure};
use facecore::{BgrImage, FaceEngine, Settings};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::MetadataExt, path::Path, time::Duration};
use v4l::{
    Device, Format, FourCC,
    buffer::Type,
    io::{mmap::Stream, traits::CaptureStream},
    video::Capture,
};

fn model(root: &Path, file: &str) -> Result<Vec<u8>> {
    let pins: serde_json::Value = serde_json::from_str(include_str!("../models.json"))?;
    let digest = &pins[file]["sha256"];
    let bytes = fs::read(root.join(file))?;
    ensure!(
        Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            == digest.as_str().unwrap(),
        "unexpected model digest"
    );
    Ok(bytes)
}

pub fn load(root: &Path) -> Result<FaceEngine> {
    let detector = model(root, "yunet.onnx")?;
    let recognizer = model(root, "sface.onnx")?;
    let settings = Settings {
        min_face_px: 70.,
        reject_blurry: true,
        threads: 2,
        ..Settings::default()
    };
    let engine = FaceEngine::from_bytes(settings, &detector, &recognizer)?;
    engine.detect_raw(&BgrImage::new(640, 360))?;
    engine.embed_aligned(&BgrImage::new(112, 112))?;
    Ok(engine)
}

pub fn open(path: &str) -> Result<Stream<'static>> {
    let dev = Device::with_path(path)?;
    let id = fs::metadata(format!("/proc/self/fd/{}", dev.handle().fd()))?.rdev();
    let node = format!(
        "/sys/dev/char/{}:{}",
        nix::sys::stat::major(id),
        nix::sys::stat::minor(id)
    );
    ensure!(
        fs::read_to_string(format!("{node}/device/../removable"))?.trim() == "fixed",
        "expected a built-in camera"
    );
    let grey = FourCC::new(b"GREY");
    let f = dev.set_format(&Format::new(640, 360, grey))?;
    ensure!(
        (f.width, f.height, f.stride, f.fourcc) == (640, 360, 640, grey),
        "expected 640x360 GREY"
    );
    Ok(Stream::with_buffers(&dev, Type::VideoCapture, 2)?)
}

pub fn next(
    engine: &FaceEngine,
    stream: &mut Stream<'_>,
    timeout: Duration,
) -> Result<Observation> {
    stream.set_timeout(timeout);
    let (frame, meta) = stream.next()?;
    ensure!(
        meta.bytesused == 640 * 360 && frame.len() >= 640 * 360,
        "incomplete camera frame"
    );
    let frame = &frame[..meta.bytesused as usize];
    let mut image = BgrImage::new(640, 360);
    for (out, &pixel) in image.data.as_chunks_mut::<3>().0.iter_mut().zip(frame) {
        out.fill(pixel);
    }
    let face = match engine.analyze(&image) {
        Ok(face) => face,
        Err(e) if e.code == "MULTIPLE_FACES" => return Ok(Observation::Multiple),
        Err(e) if matches!(e.code, "NO_FACE" | "FACE_TOO_SMALL" | "FACE_BLURRY") => {
            return Ok(missing(frame));
        }
        Err(e) => return Err(e.into()),
    };
    let [a, b, nose, _, _] = face.face.landmarks();
    let distance = b[0] - a[0];
    ensure!(distance > 10., "invalid landmarks");
    let turn = (nose[0] - (a[0] + b[0]) / 2.) / distance;
    let grey = face.aligned.to_gray();
    let mean = grey.iter().map(|&x| x as usize).sum::<usize>() / grey.len();
    if !(25..=230).contains(&mean) {
        return Ok(missing(frame));
    }
    Ok(Observation::Face(Sample {
        turn,
        vector: engine.embed(&face)?,
    }))
}

pub fn missing(frame: &[u8]) -> Observation {
    let sum = frame.iter().map(|&v| u64::from(v)).sum::<u64>();
    if sum < 12 * frame.len() as u64 {
        Observation::Unlit
    } else {
        Observation::Missing
    }
}
