use super::*;
use std::time::Instant;

#[test]
#[ignore = "opens an alternating IR camera and measures exposure timing"]
fn capture_prewarm() -> Result<()> {
    let path = std::env::var("FACED_TEST_DEVICE")?;
    for delay in [
        None,
        Some(0),
        Some(25),
        Some(65),
        Some(90),
        Some(125),
        Some(200),
        Some(300),
        Some(410),
        Some(475),
    ] {
        let start = Instant::now();
        let mut video = if let Some(ms) = delay {
            let video = prepare(&path)?;
            std::thread::sleep(Duration::from_millis(ms));
            video
        } else {
            open(&path, 2)?
        };
        let scan = if delay.is_some() {
            Instant::now()
        } else {
            start
        };
        video.begin()?;
        let mut lit = 0;
        let mut discarded = 0;
        for _ in 0..20 {
            video.stream.set_timeout(Duration::from_millis(500));
            let (frame, meta) = video.stream.next()?;
            if !advance(video.cutoff.as_mut().unwrap(), meta)? {
                discarded += 1;
                continue;
            }
            if matches!(
                missing(&frame[..meta.bytesused as usize]),
                Observation::Missing
            ) {
                lit += 1;
                if lit == 2 {
                    break;
                }
            }
        }
        let ready = scan.elapsed();
        drop(video);
        eprintln!(
            "delay={delay:?} discarded={discarded} ready={ready:?} close={:?}",
            scan.elapsed() - ready
        );
        ensure!(lit == 2, "need two illuminated frames");
    }
    Ok(())
}
