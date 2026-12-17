use super::*;
use std::thread;

const CAMERA: &str = "{\"ev\":\"camera\"}\n";
const FACE: &str = "{\"ev\":\"face\"}\n";
const OK: &str = "{\"ev\":\"result\",\"ok\":true,\"score\":0.8,\"ms\":21}\n";

fn scan(reply: &[u8], chunk: usize) -> bool {
    let (client, mut server) = UnixStream::pair().unwrap();
    let response = reply.to_vec();
    let worker = thread::spawn(move || {
        let mut bytes = [0; 512];
        let count = server.read(&mut bytes).unwrap();
        let request: serde_json::Value = serde_json::from_slice(&bytes[..count]).unwrap();
        assert_eq!(request["user"], "test");
        assert_eq!(request["op"], "auth");
        assert!(request["timeout_ms"].as_u64().unwrap() <= 1000);
        for part in response.chunks(chunk) {
            if server.write_all(part).is_err() {
                break;
            }
        }
    });
    let mut hints = Vec::new();
    let accepted = exchange(
        client,
        "test",
        Instant::now() + Duration::from_secs(1),
        |hint| hints.push(hint),
    )
    .unwrap_or(false);
    worker.join().unwrap();
    if accepted {
        assert_eq!(hints, [Progress::Camera, Progress::Face])
    }
    accepted
}

#[test]
fn accepts_fragmented_and_coalesced_frames() {
    let valid = format!("{CAMERA}{FACE}{OK}");
    for size in 1..=valid.len() {
        assert!(scan(valid.as_bytes(), size))
    }
}

#[test]
fn rejects_every_incomplete_prefix() {
    let valid = format!("{CAMERA}{FACE}{OK}");
    for end in 0..valid.len() {
        assert!(!scan(&valid.as_bytes()[..end], 256))
    }
}

#[test]
fn rejects_unexpected_order_and_trailing_data() {
    for parts in [
        vec![OK],
        vec![FACE, OK],
        vec![CAMERA, OK],
        vec![FACE, CAMERA, OK],
        vec![CAMERA, FACE, FACE, OK],
        vec![CAMERA, FACE, OK, OK],
        vec![CAMERA, FACE, OK, "x"],
        vec![CAMERA, FACE, OK, "\n"],
        vec![CAMERA, FACE, "{}\n", OK],
    ] {
        assert!(!scan(parts.concat().as_bytes(), 1024))
    }
}

#[test]
fn rejects_malformed_and_negative_results() {
    for line in [
        r#"{"ev":"result","ok":false,"ms":5}"#,
        r#"{"ev":"result","ok":true,"reason":"no_face","ms":1}"#,
        r#"{"ev":"result","ok":true,"ok":false,"ms":1}"#,
        r#"{"ev":"result","ok":true,"ms":-1}"#,
        r#"{"ev":"result","ok":true}"#,
        r#"{"ev":"result","ok":true,"ms":0,"other":0}"#,
        r#"{"ev":"result","ok":1,"ms":1}"#,
    ] {
        assert!(!scan(format!("{CAMERA}{FACE}{line}\n").as_bytes(), 1024))
    }
    assert!(!scan(&[0xff; 1025], 1025));
}

#[test]
fn refuses_invalid_identity_before_camera_access() {
    for name in ["", "..", ".", "a/b", "a\n", "root", &"a".repeat(65)] {
        assert!(verify(name, Duration::from_secs(1), |_| panic!()).is_err())
    }
}

#[test]
fn open_connection_never_commits_a_match() {
    let (client, mut server) = UnixStream::pair().unwrap();
    server
        .write_all(format!("{CAMERA}{FACE}{OK}").as_bytes())
        .unwrap();
    let err = exchange(
        client,
        "test",
        Instant::now() + Duration::from_millis(30),
        |_| {},
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn expired_attempt_does_not_send() {
    let (client, mut server) = UnixStream::pair().unwrap();
    assert!(exchange(client, "test", Instant::now(), |_| {}).is_err());
    assert_eq!(server.read(&mut [0]).unwrap(), 0);
}

#[test]
fn match_requires_clean_and_timely_eof() {
    for clean in [true, false] {
        for timely in [true, false] {
            assert_eq!(
                policy::finish(State::Matched, clean, timely) == State::Accepted,
                clean && timely
            );
        }
    }
}

#[test]
fn attempts_do_not_share_progress() {
    assert!(!scan(format!("{CAMERA}{FACE}").as_bytes(), 80));
    assert!(!scan(OK.as_bytes(), 80));
    assert!(scan(format!("{CAMERA}{FACE}{OK}").as_bytes(), 80));
}
