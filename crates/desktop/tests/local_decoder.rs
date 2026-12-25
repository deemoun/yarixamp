use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    time::Duration,
};
use yarixamp_core::playback::{Track, isolated};

#[test]
fn isolated_pcm_matches_local_cue_and_seek() {
    let track = Track {
        path: concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../scripts/fixtures/tone.flac"
        )
        .into(),
        title: String::new(),
        artist: String::new(),
        start: 0.1,
        end: Some(0.9),
    };
    let mut reference = track.decode().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_yarixamp-desktop"))
        .arg(isolated::ARG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = child.stdout.take().unwrap();
    let request = (track.path.as_os_str(), track.start, track.end, None::<f64>);
    writeln!(input, "{}", serde_json::to_string(&request).unwrap()).unwrap();
    let mut header = [0; 14];
    output.read_exact(&mut header).unwrap();
    assert_eq!(header[..2], reference.channels().get().to_le_bytes());
    assert_eq!(header[2..6], reference.sample_rate().get().to_le_bytes());
    let mut block = || {
        let mut size = [0; 4];
        output.read_exact(&mut size).unwrap();
        let len = u32::from_le_bytes(size) as usize;
        assert!(len <= 16384);
        let mut data = vec![0; len];
        output.read_exact(&mut data).unwrap();
        data
    };
    let mut pcm = Vec::new();
    loop {
        let data = block();
        if data.is_empty() {
            break;
        }
        pcm.extend(data);
        input.write_all(&u64::MAX.to_le_bytes()).unwrap();
    }
    assert_eq!(
        pcm,
        reference
            .by_ref()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>()
    );
    let seek = Duration::from_millis(500);
    reference.try_seek(seek).unwrap();
    input
        .write_all(&(seek.as_nanos() as u64).to_le_bytes())
        .unwrap();
    assert_eq!(
        block(),
        reference.flat_map(f32::to_le_bytes).collect::<Vec<_>>()
    );
    drop(input);
    assert!(child.wait().unwrap().success());
}
