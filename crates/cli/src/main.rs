use std::{
    env,
    error::Error,
    io::{self, BufRead, IsTerminal},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime},
};
use yarixamp_core::{
    playback::{Output, OutputMode, Session, Track, add, outputs},
    player::{Event, Queue, Status},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn label(track: &Track) -> String {
    let mut label = track.display_name();
    label.retain(|c| !c.is_control());
    label
}

fn main() -> Result<()> {
    let (mut check, mut shuffle, mut repeat, mut options) = (false, false, false, true);
    let mut tracks = Vec::new();
    let mut stream = None;
    let mut device = None;
    let mut mode = OutputMode::System;
    let (mut crossfade, mut fade_in, mut fade_out) = (0., 0., 0.);
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--" if options => options = false,
            "--version" if options => {
                println!("YarixAmp {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--devices" if options => {
                for (id, name) in outputs()? {
                    if !id.contains(char::is_control) {
                        println!("{id}\t{}", name.escape_debug());
                    }
                }
                return Ok(());
            }
            "--stream" if options => {
                if stream.is_some() {
                    return Err("use one stream per invocation".into());
                }
                stream = Some(args.next().ok_or("missing stream URL")?);
            }
            "--match-rate" | "--bit-perfect" if options => {
                if mode != OutputMode::System {
                    return Err("Choose only one output mode".into());
                }
                mode = if arg == "--bit-perfect" {
                    OutputMode::BitPerfect
                } else {
                    OutputMode::Follow
                };
            }
            "--device" if options => device = Some(args.next().ok_or("missing output device ID")?),
            "--crossfade" | "--fade-in" | "--fade-out" if options => {
                let seconds = args.next().ok_or("missing fade seconds")?.parse::<f64>()?;
                if !(0.0..=60.).contains(&seconds) {
                    return Err("fade must be 0 to 60 seconds".into());
                }
                match arg.as_str() {
                    "--fade-in" => fade_in = seconds,
                    "--fade-out" => fade_out = seconds,
                    _ => crossfade = seconds,
                }
            }
            "--check" if options => check = true,
            "--shuffle" if options => shuffle = true,
            "--repeat" if options => repeat = true,
            "--help" | "-h" if options => {
                tracks.clear();
                stream = None;
                break;
            }
            flag if options && flag.starts_with('-') => {
                return Err(format!("unknown option {flag}").into());
            }
            _ => add(&mut tracks, arg)?,
        }
    }
    if stream.is_some()
        && (!tracks.is_empty()
            || repeat
            || shuffle
            || crossfade != 0.
            || fade_in != 0.
            || fade_out != 0.)
    {
        return Err("streams cannot be combined with files, repeat, shuffle or fades".into());
    }
    if tracks.is_empty() && stream.is_none() {
        println!(
            "yarixamp --version\nyarixamp --devices\nyarixamp [--device ID] [--match-rate | --bit-perfect] [--check] --stream HTTP(S)_URL\nyarixamp [--device ID] [--match-rate | --bit-perfect] [--fade-in SECONDS] [--fade-out SECONDS] [--crossfade SECONDS] [--check] [--shuffle] [--repeat] FILE...\nLocal MP3, MP2, FLAC, WAV, AIFF, AU, M4A, AAC (system decoder), Ogg Vorbis, Opus, MIDI, M3U, PLS, XSPF and CUE.\n--check decodes once without audio output. Bit-perfect uses full volume. Lower DAC volume before playback."
        );
        return Ok(());
    }
    let mut live = stream
        .as_deref()
        .map(yarixamp_core::live::open)
        .transpose()?;
    if check {
        if let Some(source) = live {
            println!("Stream decoded ({} Hz, stereo)", source.sample_rate());
            return Ok(());
        }
        for track in tracks {
            let samples = track.decode()?.count();
            if samples == 0 {
                return Err(format!("no samples in {}", track.path.display()).into());
            }
            println!("{} ({samples} samples)", label(&track));
        }
        return Ok(());
    }
    let follow = mode.follows(device.as_deref());
    if follow && crossfade > 0. {
        return Err("Track-rate output cannot crossfade".into());
    }
    if mode == OutputMode::BitPerfect && (fade_in > 0. || fade_out > 0.) {
        return Err("Bit-perfect output cannot fade".into());
    }
    let mut output: Option<Output> = None;
    let (tx, rx) = mpsc::channel();
    if io::stdin().is_terminal() {
        println!(
            "Enter p to pause/resume, n for next, b for previous, s SECONDS to seek or q to quit.\nMixer: balance -1..1, volume 0..100. Effects: eq BAND DB (1-10), preamp DB, pitch SEMITONES, rate FACTOR, reverb PERCENT, lfe PERCENT."
        );
        thread::spawn(move || {
            for line in io::stdin()
                .lock()
                .lines()
                .map_while(std::result::Result::ok)
            {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    let seed = || {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
    };
    let mut queue = Queue::new(tracks.len().max(1), shuffle, repeat, seed());
    let mut session = Session::default();
    session.set_bit_perfect(mode == OutputMode::BitPerfect);
    let mut pitch = 0.;
    let mut overlap = 0.;
    loop {
        let fade = if queue.has_next() { crossfade } else { 0. };
        session.set_fades(fade_in, if fade > 0. { 0. } else { fade_out });
        let track = tracks.get(queue.current().ok_or("empty queue")?);
        let prepared = if follow && let Some(t) = track {
            Some(session.prepare_track(t.clone())(
                &std::sync::atomic::AtomicBool::new(false),
            )?)
        } else {
            None
        };
        if follow {
            let format = prepared
                .as_ref()
                .map(|t| t.format())
                .or_else(|| live.as_ref().map(|s| (s.channels(), s.sample_rate())))
                .ok_or("No decoded audio")?;
            Output::switch_rate(&session, &mut output, device.as_deref(), mode, format)?;
        } else if output.is_none() {
            output = Some(Output::system(yarixamp_core::playback::open_output(
                device.as_deref(),
            )?));
        }
        let sink = output.as_ref().unwrap();
        session.set_output_channels(sink.channels());
        if let Some(source) = live.take() {
            println!("Playing live stream");
            session.load(sink.mixer(), source, true, 0.)?;
        } else {
            let track = track.ok_or("empty queue")?;
            if let Some(ready) = prepared {
                session.play_prepared(sink.mixer(), ready, overlap)?;
            } else {
                session.load_track(sink.mixer(), track, overlap)?;
            }
            println!("{} ({} Hz output)", label(track), sink.rate());
        }
        overlap = 0.;
        let mut back = false;
        'playing: loop {
            if sink.failed() {
                return Err("Audio device disconnected or reset".into());
            }
            session.tick(fade);
            while let Some(event) = session.player().poll_event() {
                if let Event::Finished {
                    id,
                    overlap: remaining,
                } = event
                    && id == session.player().track().id
                {
                    overlap = remaining;
                    break 'playing;
                }
            }
            if !follow
                && crossfade == 0.
                && fade_in == 0.
                && fade_out == 0.
                && let Some(row) = queue.peek()
                && let Err(error) = session.prepare_next(&tracks[row])
            {
                eprintln!("Could not preload next track: {error}");
            }
            let player = session.player();
            match rx.try_recv().as_deref().map(str::trim) {
                Ok("q") => return Ok(()),
                Ok("n") => break,
                Ok("b") if queue.has_previous() => {
                    back = true;
                    break;
                }
                Ok("p") => {
                    if player.status() == Status::Paused {
                        player.play();
                    } else {
                        player.pause();
                    }
                }
                Ok(command) if command.starts_with("s ") && stream.is_some() => {
                    eprintln!("Live streams cannot seek.")
                }
                Ok(command) if command.starts_with("s ") => {
                    match command[2..].trim().parse::<f64>() {
                        Ok(seconds)
                            if (0.0..yarixamp_core::playlist::MAX_SECONDS).contains(&seconds) =>
                        {
                            if let Err(error) = session.seek(seconds) {
                                eprintln!("Seek failed: {error}");
                            }
                        }
                        _ => eprintln!("Use s followed by a nonnegative time in seconds."),
                    }
                }
                Ok(_) if mode == OutputMode::BitPerfect => {
                    eprintln!("Mixer controls are disabled in bit-perfect mode.")
                }
                Ok(command) => {
                    let args = command.split_whitespace().collect::<Vec<_>>();
                    let Some(value) = args
                        .last()
                        .and_then(|s| s.parse::<f32>().ok())
                        .filter(|v| v.is_finite())
                    else {
                        eprintln!("Expected an effect and a numeric value.");
                        continue;
                    };
                    match args.as_slice() {
                        ["eq", band, _] if value.abs() <= 12. => match band.parse::<usize>() {
                            Ok(i @ 1..=10) => player.set_eq_band(i - 1, value),
                            _ => eprintln!("Choose a band from 1 to 10."),
                        },
                        ["balance", _] if value.abs() <= 1. => player.set_balance(value),
                        ["volume", _] if (0.0..=100.).contains(&value) => {
                            player.set_volume(value / 100.);
                        }
                        ["preamp", _] if value.abs() <= 12. => player.set_preamp(value),
                        ["pitch", _] if value.abs() <= 24. => {
                            pitch = value;
                            player.set_speed(player.rate(), pitch);
                        }
                        ["rate", _] if (0.5..=2.).contains(&value) => {
                            player.set_speed(value, pitch);
                        }
                        ["lfe", _] if (0.0..=100.).contains(&value) => player.set_lfe_mix(value),
                        ["reverb", _] if (0.0..=100.).contains(&value) => {
                            player.set_reverb(value, 0)
                        }
                        _ => eprintln!("Unknown command or value outside the effect range."),
                    }
                }
                _ => thread::sleep(
                    session.poll_interval(Duration::from_millis(if crossfade > 0. {
                        10
                    } else {
                        40
                    })),
                ),
            }
        }
        if queue.advance(back, 1., seed()).is_none() {
            return Ok(());
        }
    }
}
