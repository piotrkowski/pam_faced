use nix::unistd::{User, getuid};
use std::{
    io,
    process::ExitCode,
    time::{Duration, Instant},
};

fn main() -> io::Result<ExitCode> {
    let account = User::from_uid(getuid())?.ok_or(io::ErrorKind::NotFound)?;
    let start = Instant::now();
    let result = pam_faced::verify(&account.name, Duration::from_secs(3), |progress| {
        println!("{progress:?} at {} ms", start.elapsed().as_millis());
    })?;
    let status = if result { "Matched" } else { "Denied" };
    println!("{status} at {} ms", start.elapsed().as_millis());
    Ok(if result {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
