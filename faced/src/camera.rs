use crate::{Observation, Sample};
use anyhow::{Result, ensure};
use facecore::{BgrImage, FaceEngine, Settings};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::MetadataExt, path::Path, time::Duration};
use v4l::{
    Device, Format, FourCC,
    buffer::{Flags, Metadata, Type},
    io::{mmap::Stream, traits::CaptureStream},
    video::Capture,
};

fn model(root: &Path, file: &str) -> Result<Vec<u8>> {
    let pins: serde_json::Value = serde_json::from_str(include_str!("../models.json"))?;
    let bytes = fs::read(root.join(file))?;
    let hash = Sha256::digest(&bytes);
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    ensure!(pins[file]["sha256"] == hex, "unexpected model digest");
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

pub struct Video {
    stream: Stream<'static>,
    cutoff: Option<i128>,
}

fn now() -> Result<i128> {
    use nix::{sys::time::TimeValLike, time::ClockId};
    Ok(ClockId::CLOCK_MONOTONIC.now()?.num_microseconds().into())
}

pub fn prepare(path: &str) -> Result<Video> {
    let mut video = open(path, 10)?;
    video.stream.set_timeout(Duration::from_millis(350));
    let (_, meta) = video.stream.next()?;
    video.cutoff = Some(timestamp(meta)?);
    Ok(video)
}

fn timestamp(meta: &Metadata) -> Result<i128> {
    ensure!(!meta.flags.contains(Flags::ERROR), "camera error");
    let mask = Flags::TIMESTAMP_MASK | Flags::TSTAMP_SRC_MASK;
    let required = Flags::TIMESTAMP_MONOTONIC | Flags::TSTAMP_SRC_SOE;
    ensure!(meta.flags & mask == required, "unsupported timestamp");
    let t = meta.timestamp;
    ensure!((0..1_000_000).contains(&t.usec), "invalid microseconds");
    let stamp = i128::from(t.sec) * 1_000_000 + i128::from(t.usec);
    ensure!((1..=now()?).contains(&stamp), "invalid capture time");
    Ok(stamp)
}

pub(super) fn advance(cutoff: &mut i128, meta: &Metadata) -> Result<bool> {
    let stamp = timestamp(meta)?;
    let fresh = stamp > *cutoff;
    *cutoff = stamp.max(*cutoff);
    Ok(fresh)
}

pub fn open(path: &str, buffers: u32) -> Result<Video> {
    let dev = Device::with_path(path)?;
    let id = fs::metadata(format!("/proc/self/fd/{}", dev.handle().fd()))?.rdev();
    let (major, minor) = (nix::sys::stat::major(id), nix::sys::stat::minor(id));
    let removable = format!("/sys/dev/char/{major}:{minor}/device/../removable");
    let fixed = fs::read_to_string(removable)?.trim() == "fixed";
    ensure!(fixed, "expected a built-in camera");
    let grey = FourCC::new(b"GREY");
    let f = dev.set_format(&Format::new(640, 360, grey))?;
    let format = (f.width, f.height, f.stride, f.fourcc);
    ensure!(format == (640, 360, 640, grey), "expected 640x360 GREY");
    Ok(Video {
        stream: Stream::with_buffers(&dev, Type::VideoCapture, buffers)?,
        cutoff: None,
    })
}

impl Video {
    pub fn begin(&mut self) -> Result<&mut Self> {
        self.cutoff = Some(now()?);
        Ok(self)
    }

    pub fn next(&mut self, engine: &FaceEngine, timeout: Duration) -> Result<Observation> {
        self.stream.set_timeout(timeout);
        let (frame, meta) = self.stream.next()?;
        if let Some(cutoff) = &mut self.cutoff {
            if !advance(cutoff, meta)? {
                return Ok(Observation::Missing);
            }
        } else {
            ensure!(!meta.flags.contains(Flags::ERROR), "camera error");
        }
        let complete = meta.bytesused == 640 * 360 && frame.len() >= 640 * 360;
        ensure!(complete, "incomplete camera frame");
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
}

pub fn missing(frame: &[u8]) -> Observation {
    let sum = frame.iter().map(|&v| u64::from(v)).sum::<u64>();
    if sum < 12 * frame.len() as u64 {
        Observation::Unlit
    } else {
        Observation::Missing
    }
}

#[cfg(test)]
#[path = "exposure_tests.rs"]
mod tests;
