#![forbid(unsafe_code)]
mod camera;

use anyhow::{Result, bail, ensure};
use nix::{
    poll::{PollFd, PollFlags, PollTimeout, poll},
    sys::socket::{MsgFlags, getsockopt, recv, sockopt::PeerCredentials},
    sys::{
        signal::{SigSet, Signal},
        signalfd::{SfdFlags, SignalFd},
    },
    unistd::{Uid, User},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::{
            fs::{OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::Path,
    time::{Duration, Instant},
};

const SOCKET: &str = "/run/faced/faced.sock";
const STATE: &str = "/var/lib/pam-faced";
const THRESHOLD: f64 = 0.55;

#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Op {
    Auth,
    #[serde(rename = "enroll_v1")]
    Enroll,
    #[serde(rename = "replace_v1")]
    Replace,
    #[serde(rename = "status_v1")]
    Status,
    #[serde(rename = "remove_v1")]
    Remove,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    op: Op,
    user: String,
    timeout_ms: u64,
}

fn request(stream: &mut UnixStream) -> Result<Request> {
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut bytes = [0; 512];
    let mut used = 0;
    loop {
        stream.set_read_timeout(Some(deadline.saturating_duration_since(Instant::now())))?;
        let n = stream.read(&mut bytes[used..])?;
        ensure!(n > 0, "missing request");
        used += n;
        if bytes[..used].contains(&b'\n') {
            let frame = &bytes[..used];
            let complete = frame.ends_with(b"\n") && frame[0] == b'{';
            ensure!(complete, "invalid request");
            let r: Request = serde_json::from_slice(frame)?;
            ensure!((1..=10_000).contains(&r.timeout_ms), "invalid timeout");
            return Ok(r);
        }
    }
}

fn send(stream: &mut UnixStream, event: &str) -> Result<()> {
    writeln!(stream, "{{\"ev\":\"{event}\"}}")?;
    Ok(())
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Template {
    user: String,
    samples: Vec<Vec<f32>>,
}

impl Template {
    fn load(path: &Path, user: &str) -> Result<Self> {
        let file = File::open(path)?;
        ensure!(file.metadata()?.len() <= 32768, "oversized template");
        let data: Self = serde_json::from_reader(file.take(32769))?;
        ensure!(
            data.user == user && data.samples.len() == 6 && data.samples.iter().all(|v| valid(v)),
            "invalid template"
        );
        Ok(data)
    }

    fn save(&self, path: &Path) -> Result<()> {
        let pending = path.with_extension("pending");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&pending)?;
        serde_json::to_writer(&mut file, self)?;
        file.sync_all()?;
        fs::rename(&pending, path)?;
        File::open(path.parent().unwrap())?.sync_all()?;
        Ok(())
    }

    fn matches(&self, sample: &Sample) -> bool {
        self.samples
            .iter()
            .filter(|v| similar(v, &sample.vector))
            .count()
            > self.samples.len() / 2
    }
}

fn valid(v: &[f32]) -> bool {
    v.len() == 128 && (0.99..=1.01).contains(&v.iter().map(|x| x * x).sum::<f32>())
}

fn similar(a: &[f32], b: &[f32]) -> bool {
    facecore::cosine_similarity(a, b).is_some_and(|score| score >= THRESHOLD)
}

struct Sample {
    turn: f32,
    vector: Vec<f32>,
}
enum Observation {
    Unlit,
    Missing,
    Multiple,
    Face(Sample),
}

fn connected(stream: &UnixStream) -> bool {
    let flags = MsgFlags::MSG_PEEK | MsgFlags::MSG_DONTWAIT;
    recv(stream.as_raw_fd(), &mut [0], flags) == Err(nix::errno::Errno::EAGAIN)
}

fn scan(
    stream: &mut UnixStream,
    op: Op,
    mut template: Template,
    path: &Path,
    deadline: Instant,
    mut next: impl FnMut(Duration) -> Result<Observation>,
) -> Result<bool> {
    let enrolling = matches!(op, Op::Enroll | Op::Replace);
    let mut previous = None;
    let mut skipped = false;
    let mut attempts = 0;
    let mut last = None;
    let mut side = 0.;
    send(stream, "camera")?;
    if enrolling {
        send(stream, "center")?;
    }
    while connected(stream) && Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let observation = next(remaining.min(Duration::from_secs(2)))?;
        ensure!(Instant::now() < deadline && connected(stream), "cancelled");
        let sample = match observation {
            Observation::Multiple => {
                if enrolling {
                    send(stream, "multiple")?;
                }
                return Ok(false);
            }
            Observation::Unlit if !skipped => {
                skipped = true;
                continue;
            }
            Observation::Missing | Observation::Unlit => {
                previous = None;
                continue;
            }
            Observation::Face(sample) => sample,
        };
        let usable = valid(&sample.vector) && sample.turn.is_finite();
        ensure!(usable, "invalid sample");
        if enrolling {
            let count = template.samples.len();
            if last.is_some_and(|t: Instant| t.elapsed() < Duration::from_millis(300)) {
                continue;
            }
            let pose = match count {
                0 | 1 | 6 => sample.turn.abs() <= 0.10,
                2 => sample.turn.abs() >= 0.18,
                3 => sample.turn * side >= 0.18,
                _ => sample.turn * side <= -0.18,
            };
            if !pose {
                continue;
            }
            if count == 2 {
                side = sample.turn.signum();
            }
            if count < 6 {
                if !template.samples.iter().all(|v| similar(v, &sample.vector)) {
                    return Ok(false);
                }
                template.samples.push(sample.vector);
                last = Some(Instant::now());
                match count + 1 {
                    2 => send(stream, "turn")?,
                    4 => send(stream, "opposite")?,
                    6 => send(stream, "verify")?,
                    _ => (),
                }
                continue;
            }
        }
        if attempts == 0 && !enrolling {
            send(stream, "face")?;
        }
        attempts += 1;
        skipped = false;
        let matched = template.matches(&sample);
        if matched && previous.is_some_and(|t: Instant| t.elapsed() < Duration::from_millis(250)) {
            ensure!(connected(stream) && Instant::now() < deadline, "cancelled");
            if enrolling {
                template.save(path)?;
            }
            return Ok(true);
        }
        previous = matched.then(Instant::now);
        if attempts >= 5 {
            return Ok(false);
        }
    }
    Ok(false)
}

fn authorized(peer: u32, uid: u32, op: Op) -> bool {
    uid != 0 && (peer == 0 || (peer == uid && matches!(op, Op::Auth | Op::Status)))
}

fn serve(
    stream: &mut UnixStream,
    engine: &facecore::FaceEngine,
    device: &str,
    limits: &mut HashMap<u32, Vec<Instant>>,
    camera: &mut Option<camera::Video>,
) -> Result<bool> {
    let peer = getsockopt(stream, PeerCredentials)?.uid();
    let r = request(stream)?;
    let account = User::from_name(&r.user)?.ok_or_else(|| anyhow::anyhow!("unknown user"))?;
    let uid = account.uid.as_raw();
    ensure!(r.user == account.name, "invalid account");
    ensure!(authorized(peer, uid, r.op), "permission denied");
    let path = Path::new(STATE).join(format!("{uid}.sface-v1"));
    if r.op == Op::Remove {
        fs::remove_file(path)?;
        return Ok(true);
    }
    let (template, timeout) = if matches!(r.op, Op::Enroll | Op::Replace) {
        let exists = path.try_exists()?;
        if exists != (r.op == Op::Replace) {
            send(stream, if exists { "exists" } else { "absent" })?;
            return Ok(false);
        }
        let empty = Template {
            user: r.user,
            samples: vec![],
        };
        (empty, Duration::from_secs(45))
    } else {
        let data = Template::load(&path, &r.user)?;
        if r.op == Op::Status {
            return Ok(true);
        }
        let recent = limits.entry(uid).or_default();
        recent.retain(|t| t.elapsed() < Duration::from_secs(30));
        ensure!(recent.len() < 5, "rate limited");
        recent.push(Instant::now());
        (data, Duration::from_millis(r.timeout_ms))
    };
    let deadline = Instant::now() + timeout;
    let video = match camera {
        Some(video) if r.op == Op::Auth => video.begin()?,
        _ => {
            *camera = None;
            camera.insert(camera::open(device, 2)?)
        }
    };
    let ok = scan(stream, r.op, template, &path, deadline, |left| {
        video.next(engine, left)
    })?;
    if ok {
        limits.remove(&uid);
    }
    Ok(ok)
}

fn main() -> Result<()> {
    ensure!(!Uid::effective().is_root(), "run as the faced user");
    let args: Vec<_> = env::args().skip(1).collect();
    let [device, models] = args.as_slice() else {
        bail!("usage: faced DEVICE MODEL_DIR")
    };
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGUSR1);
    mask.thread_block()?;
    let wake = SignalFd::with_flags(&mask, SfdFlags::SFD_CLOEXEC | SfdFlags::SFD_NONBLOCK)?;
    let engine = camera::load(Path::new(models))?;
    let listener = UnixListener::bind(SOCKET)?;
    fs::set_permissions(SOCKET, fs::Permissions::from_mode(0o666))?;
    let mut limits = HashMap::new();
    let input = PollFd::new(listener.as_fd(), PollFlags::POLLIN);
    let mut fds = [input, PollFd::new(wake.as_fd(), PollFlags::POLLIN)];
    loop {
        poll(&mut fds, PollTimeout::NONE)?;
        let resume = wake.read_signal()?.is_some();
        let mut camera = None;
        if !fds[0].any().unwrap_or(false) {
            if !resume || env::var("FACED_PREWARM").as_deref() != Ok("1") {
                continue;
            }
            let Ok(prepared) = camera::prepare(device) else {
                continue;
            };
            if poll(&mut fds[..1], 500u16)? == 0 {
                continue;
            }
            camera = Some(prepared);
        }
        let (mut stream, _) = listener.accept()?;
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        let start = Instant::now();
        let ok = serve(&mut stream, &engine, device, &mut limits, &mut camera).unwrap_or(false);
        let ms = start.elapsed().as_millis();
        let _ = writeln!(stream, r#"{{"ev":"result","ok":{ok},"ms":{ms}}}"#);
        drop(stream);
        drop(camera);
        wake.read_signal()?;
    }
}

#[cfg(test)]
mod tests;
