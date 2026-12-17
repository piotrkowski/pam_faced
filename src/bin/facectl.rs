#![forbid(unsafe_code)]
use nix::unistd::getuid;
use std::{
    env,
    io::{self, BufRead, BufReader, Read, Write},
    process::ExitCode,
    time::Duration,
};

fn main() -> io::Result<ExitCode> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [op, user] = args.as_slice() else {
        return Err(io::Error::other(
            "usage: facectl enroll|replace|remove|status USER",
        ));
    };
    if !matches!(op.as_str(), "enroll" | "replace" | "remove" | "status") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if op != "status" && !getuid().is_root() {
        return Err(io::Error::other("Enrollment changes require run0 or sudo"));
    }
    let mut socket = pam_faced::connect()?;
    socket.set_nonblocking(false)?;
    socket.set_read_timeout(Some(Duration::from_secs(50)))?;
    socket.set_write_timeout(Some(Duration::from_secs(1)))?;
    let request = serde_json::json!({"op":format!("{op}_v1"),"user":user,"timeout_ms":3000});
    writeln!(socket, "{request}")?;
    for line in BufReader::new(socket.take(4096)).lines() {
        let event: serde_json::Value = serde_json::from_str(&line?)?;
        let message = match event["ev"].as_str() {
            Some("camera") => "Camera ready",
            Some("center") => "Look straight ahead",
            Some("turn") => "Turn slightly to one side",
            Some("opposite") => "Turn slightly to the other side",
            Some("verify") => "Look straight ahead again to verify",
            Some("multiple") => "Only one face can be in view",
            Some("exists") => "Already enrolled. Use replace to update the template.",
            Some("absent") => "No template. Use enroll first.",
            Some("result") if event["ok"] == true => {
                let status = if op == "remove" {
                    "Removed"
                } else {
                    "Enrolled"
                };
                println!("{status}");
                return Ok(ExitCode::SUCCESS);
            }
            Some("result") => {
                return Err(io::Error::other("Operation failed or no valid template"));
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        println!("{message}");
    }
    Err(io::ErrorKind::UnexpectedEof.into())
}
