mod pam;
mod policy;

use nix::{
    poll::{PollFd, PollFlags, PollTimeout, poll},
    sys::socket::{self, AddressFamily, SockFlag, SockType, UnixAddr, sockopt::PeerCredentials},
    unistd::User,
};
use policy::{Event, State, step};
use serde::Deserialize;
use std::{
    fs,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::{
            fs::{FileTypeExt, MetadataExt},
            net::UnixStream,
        },
    },
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message<'a> {
    ev: &'a str,
    ok: Option<bool>,
    ms: Option<u64>,
    reason: Option<&'a str>,
    #[serde(rename = "score")]
    _score: Option<f64>,
}

fn event(line: &[u8]) -> Event {
    if line.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') {
        return Event::Error;
    }
    let Ok(message) = serde_json::from_slice::<Message>(line) else {
        return Event::Error;
    };
    match (message.ev, message.ok, message.ms, message.reason) {
        ("camera", None, None, None) => Event::Opened,
        ("face", None, None, None) => Event::Seen,
        ("result", Some(true), Some(_), None) => Event::MatchOk,
        _ => Event::Error,
    }
}

pub fn connect() -> io::Result<UnixStream> {
    let uid = User::from_name("faced")?
        .ok_or(io::ErrorKind::NotFound)?
        .uid
        .as_raw();
    let dir = fs::symlink_metadata("/run/faced")?;
    let path = "/run/faced/faced.sock";
    let socket = fs::symlink_metadata(path)?;
    if uid == 0
        || !dir.is_dir()
        || dir.uid() != uid
        || dir.mode() & 0o022 != 0
        || !socket.file_type().is_socket()
        || socket.uid() != uid
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let fd = socket::socket(
        AddressFamily::Unix,
        SockType::Stream,
        SockFlag::SOCK_CLOEXEC | SockFlag::SOCK_NONBLOCK,
        None,
    )?;
    socket::connect(fd.as_raw_fd(), &UnixAddr::new(path)?)?;
    if socket::getsockopt(&fd, PeerCredentials)?.uid() != uid {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(fd.into())
}

fn wait(stream: &UnixStream, flags: PollFlags, deadline: Instant) -> io::Result<()> {
    let mut fds = [PollFd::new(stream.as_fd(), flags)];
    let remaining = deadline.saturating_duration_since(Instant::now());
    let timeout = PollTimeout::try_from(remaining).map_err(|_| io::ErrorKind::InvalidInput)?;
    if poll(&mut fds, timeout)? == 0 || Instant::now() >= deadline {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress {
    Camera,
    Face,
}

#[derive(serde::Serialize)]
struct Request<'a> {
    op: &'static str,
    user: &'a str,
    timeout_ms: u128,
}

fn exchange(
    mut stream: UnixStream,
    user: &str,
    deadline: Instant,
    update: impl FnMut(Progress),
) -> io::Result<bool> {
    wait(&stream, PollFlags::POLLOUT, deadline)?;
    let mut request = serde_json::to_vec(&Request {
        op: "auth",
        user,
        timeout_ms: deadline
            .saturating_duration_since(Instant::now())
            .as_millis(),
    })?;
    request.push(b'\n');
    stream.write_all(&request)?;
    receive(deadline, update, |buf| {
        wait(&stream, PollFlags::POLLIN, deadline)?;
        stream.read(buf)
    })
}

fn receive(
    deadline: Instant,
    mut update: impl FnMut(Progress),
    mut read: impl FnMut(&mut [u8]) -> io::Result<usize>,
) -> io::Result<bool> {
    let mut state = State::Start;
    let mut frame = [0; 1024];
    let mut used = 0;
    loop {
        let count = read(&mut frame[used..])?;
        if count == 0 {
            return Ok(
                policy::finish(state, used == 0, Instant::now() < deadline) == State::Accepted
            );
        }
        let mut start = used;
        used += count;
        while let Some(offset) = frame[start..used].iter().position(|&b| b == b'\n') {
            let end = start + offset;
            start = 0;
            state = step(state, event(&frame[..end]));
            match state {
                State::Camera => update(Progress::Camera),
                State::Face => update(Progress::Face),
                State::Matched => (),
                _ => return Ok(false),
            }
            frame.copy_within(end + 1..used, 0);
            used -= end + 1;
        }
        if used == frame.len() {
            return Ok(false);
        }
    }
}

pub fn verify(user: &str, timeout: Duration, update: impl FnMut(Progress)) -> io::Result<bool> {
    if user.is_empty()
        || user.len() > 64
        || !user
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
        || matches!(user, "." | "..")
        || timeout.is_zero()
        || timeout > Duration::from_secs(10)
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let deadline = Instant::now() + timeout;
    let account = User::from_name(user)?.ok_or(io::ErrorKind::NotFound)?;
    if account.uid.is_root() || account.name != user {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    exchange(connect()?, user, deadline, update)
}

#[cfg(test)]
mod tests;
