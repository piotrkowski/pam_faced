use super::*;

#[test]
#[ignore = "requires pinned OpenCV Zoo models"]
fn load_models() -> Result<()> {
    camera::load(Path::new(&env::var("FACED_MODEL_DIR")?))?;
    Ok(())
}

#[test]
#[ignore = "opens a built-in IR camera without saving frames"]
fn capture() -> Result<()> {
    let engine = camera::load(Path::new(&env::var("FACED_MODEL_DIR")?))?;
    let mut camera = camera::open(&env::var("FACED_TEST_DEVICE")?)?;
    for _ in 0..6 {
        if let Observation::Face(sample) =
            camera::next(&engine, &mut camera, Duration::from_secs(2))?
        {
            assert!(valid(&sample.vector));
        }
    }
    Ok(())
}

fn vector(index: usize) -> Vec<f32> {
    let mut v = vec![0.; 128];
    v[index] = 1.;
    v
}

fn face(index: usize, turn: f32) -> Observation {
    Observation::Face(Sample {
        turn,
        vector: vector(index),
    })
}

fn template(count: usize) -> Template {
    Template {
        user: "test".into(),
        samples: vec![vector(0); count],
    }
}

#[test]
fn permissions() {
    for op in [Op::Auth, Op::Status, Op::Enroll, Op::Replace, Op::Remove] {
        assert!(!authorized(0, 0, op));
        assert!(authorized(0, 1000, op));
        assert!(!authorized(1001, 1000, op));
        assert_eq!(
            authorized(1000, 1000, op),
            matches!(op, Op::Auth | Op::Status)
        );
    }
}

#[test]
fn protocol() -> Result<()> {
    for (op, timeout, expected) in [
        ("auth", 3000, true),
        ("auth", 0, false),
        ("auth", 10001, false),
        ("enroll", 1, false),
        ("enroll_v1", 1, true),
    ] {
        let (mut client, mut server) = UnixStream::pair()?;
        writeln!(
            client,
            "{}",
            serde_json::json!({"op":op,"timeout_ms":timeout,"user":"test"})
        )?;
        assert_eq!(request(&mut server).is_ok(), expected);
    }
    for bad in [vec![b'a'; 513], b"{}\n{}\n".to_vec(), b"{".to_vec()] {
        let (mut client, mut server) = UnixStream::pair()?;
        client.write_all(&bad)?;
        drop(client);
        assert!(request(&mut server).is_err());
    }
    Ok(())
}

#[test]
fn requires_two_consecutive_matches() -> Result<()> {
    for (frames, expected) in [
        (vec![face(0, 0.), face(0, 0.)], true),
        (vec![face(0, 0.), Observation::Multiple], false),
        (
            vec![
                face(0, 0.),
                Observation::Missing,
                face(0, 0.),
                face(1, 0.),
                face(1, 0.),
                face(1, 0.),
            ],
            false,
        ),
    ] {
        let (client, mut server) = UnixStream::pair()?;
        let mut frames = frames.into_iter();
        assert_eq!(
            scan(
                &mut server,
                Op::Auth,
                template(6),
                Path::new(""),
                Instant::now() + Duration::from_secs(2),
                |_| Ok(frames.next().unwrap())
            )?,
            expected
        );
        drop(server);
        assert_eq!(
            std::io::read_to_string(client)?,
            "{\"ev\":\"camera\"}\n{\"ev\":\"face\"}\n"
        );
    }
    Ok(())
}

#[test]
fn rejected_or_interrupted_replacement_preserves_old_template() -> Result<()> {
    let dir = nix::unistd::mkdtemp(&env::temp_dir().join("faced-XXXXXX"))?;
    let path = dir.join("test");
    template(6).save(&path)?;
    let old = fs::read(&path)?;
    for disconnect in [true, false] {
        let (client, mut server) = UnixStream::pair()?;
        let result = scan(
            &mut server,
            Op::Replace,
            template(0),
            &path,
            Instant::now() + Duration::from_secs(2),
            |_| {
                if disconnect {
                    client.shutdown(std::net::Shutdown::Both)?;
                }
                Ok(Observation::Multiple)
            },
        );
        assert_eq!(result.is_err(), disconnect);
        assert_eq!(fs::read(&path)?, old);
    }
    let (_client, mut server) = UnixStream::pair()?;
    assert!(!scan(
        &mut server,
        Op::Replace,
        template(6),
        &path,
        Instant::now() + Duration::from_secs(2),
        |_| Ok(face(1, 0.))
    )?);
    assert_eq!(fs::read(&path)?, old);
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn enrollment_requires_both_sides_and_confirmation() -> Result<()> {
    let dir = nix::unistd::mkdtemp(&env::temp_dir().join("faced-XXXXXX"))?;
    let path = dir.join("test");
    let (client, mut server) = UnixStream::pair()?;
    let mut turns = [0., 0., 0.25, 0.25, 0.25, -0.25, -0.25, 0., 0.].into_iter();
    assert!(scan(
        &mut server,
        Op::Enroll,
        template(0),
        &path,
        Instant::now() + Duration::from_secs(10),
        |_| {
            assert!(!path.exists());
            std::thread::sleep(Duration::from_millis(310));
            Ok(face(0, turns.next().unwrap()))
        }
    )?);
    assert!(turns.next().is_none());
    drop(server);
    let events = std::io::read_to_string(client)?;
    assert_eq!(
        events.lines().collect::<Vec<_>>(),
        ["camera", "center", "turn", "opposite", "verify"].map(|ev| format!("{{\"ev\":\"{ev}\"}}"))
    );
    assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
    assert_eq!(Template::load(&path, "test")?.samples, template(6).samples);
    assert!(Template::load(&path, "other").is_err());
    template(5).save(&path)?;
    assert!(Template::load(&path, "test").is_err());
    assert!(!valid(&[f32::NAN; 128]));
    assert!(!valid(&[0.; 128]));
    assert!(!valid(&[1.]));
    fs::remove_dir_all(dir)?;
    Ok(())
}
