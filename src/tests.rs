use super::*;
use std::thread;

const CAMERA: &str = "{\"ev\":\"camera\"}\n";
const FACE: &str = "{\"ev\":\"face\"}\n";
const OK: &str = "{\"ev\":\"result\",\"ok\":true,\"score\":0.8,\"ms\":21}\n";

fn scan(mut reply: &[u8], chunk: usize) -> bool {
    let mut hints = Vec::new();
    let accepted = receive(
        Instant::now() + Duration::from_secs(5),
        |hint| hints.push(hint),
        |buf| {
            let n = chunk.min(buf.len());
            reply.read(&mut buf[..n])
        },
    )
    .unwrap();
    if accepted {
        assert_eq!(hints, [Progress::Camera, Progress::Face]);
    }
    accepted
}

#[test]
fn sends_one_bounded_request() {
    use std::io::{BufRead, BufReader};
    let (client, mut server) = UnixStream::pair().unwrap();
    let worker = thread::spawn(move || {
        let mut line = String::new();
        BufReader::new(&server).read_line(&mut line).unwrap();
        let request: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(request["user"], "test");
        assert_eq!(request["op"], "auth");
        assert!((1..=1000).contains(&request["timeout_ms"].as_u64().unwrap()));
        server
            .write_all(format!("{CAMERA}{FACE}{OK}").as_bytes())
            .unwrap();
    });
    assert!(
        exchange(
            client,
            "test",
            Instant::now() + Duration::from_secs(1),
            |_| {}
        )
        .unwrap()
    );
    worker.join().unwrap();
}

#[test]
fn protocol_agrees_with_reference_for_all_short_traces() {
    let alphabet = [
        CAMERA,
        FACE,
        OK,
        "{\"ev\":\"result\",\"ok\":false,\"ms\":1}\n",
        "invalid\n",
    ];
    for len in 0..=5 {
        for mut id in 0..alphabet.len().pow(len) {
            let trace: String = (0..len)
                .map(|_| {
                    let item = alphabet[id % alphabet.len()];
                    id /= alphabet.len();
                    item
                })
                .collect();
            for chunk in [1, 13, 1024] {
                assert_eq!(
                    scan(trace.as_bytes(), chunk),
                    trace == [CAMERA, FACE, OK].concat()
                );
            }
        }
    }
}

#[test]
fn frame_limit_is_independent_of_read_boundaries() {
    for size in [1023, 1024, 1025] {
        let trace = format!(
            "{}{}{}{}",
            " ".repeat(size - CAMERA.len()),
            CAMERA,
            FACE,
            OK
        );
        for chunk in [1, 17, 512, 1024] {
            assert_eq!(scan(trace.as_bytes(), chunk), size <= 1024);
        }
    }
}

#[test]
fn read_errors_are_not_denials() {
    let result = receive(
        Instant::now() + Duration::from_secs(1),
        |_| {},
        |_| Err(io::ErrorKind::ConnectionReset.into()),
    );
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::ConnectionReset);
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
        r#"["result",true,1,null,null]"#,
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
    for name in ["", "..", ".", "a/b", "a\n", &"a".repeat(65)] {
        assert_eq!(
            verify(name, Duration::from_secs(1), |_| panic!())
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        )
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
