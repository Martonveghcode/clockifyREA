use crate::database;
use anyhow::{bail, Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
};
use rusqlite::{params, Connection};
use std::{
    path::Path,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

const MAX_DURATION: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub(crate) enum Action {
    Prepare,
    Start,
    Stop,
    Discard,
}

pub(crate) struct Microphone {
    commands: mpsc::Sender<Request>,
    thread: Option<thread::JoinHandle<()>>,
}

struct Request {
    action: Action,
    scope: String,
    reply: mpsc::SyncSender<Result<bool>>,
}

impl Microphone {
    pub(crate) fn open(db: &Path) -> Result<Self> {
        let mut con = database::open(db)?;
        let (commands, requests) = mpsc::channel::<Request>();
        let thread = thread::Builder::new()
            .name("voice-microphone".into())
            .spawn(move || {
                let mut recorder = None;
                let mut recording: Option<(String, Instant)> = None;
                loop {
                    let request = if let Some((_, until)) = &recording {
                        requests.recv_timeout(until.saturating_duration_since(Instant::now()))
                    } else {
                        requests
                            .recv()
                            .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                    };
                    match request {
                        Ok(request) => {
                            let result = handle(&mut con, &mut recorder, &mut recording, &request);
                            let _ = request.reply.send(result);
                        }
                        Err(reason) => {
                            if let (Some((scope, _)), Some(recorder)) =
                                (recording.take(), recorder.as_mut())
                            {
                                if let Err(error) = save_clip(&mut con, recorder, &scope) {
                                    eprintln!("Could not save voice draft: {error:#}");
                                }
                            }
                            if reason == mpsc::RecvTimeoutError::Disconnected {
                                break;
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            commands,
            thread: Some(thread),
        })
    }

    pub(crate) fn call(&self, action: Action, scope: String) -> Result<bool> {
        let (reply, result) = mpsc::sync_channel(1);
        self.commands.send(Request {
            action,
            scope,
            reply,
        })?;
        result.recv_timeout(Duration::from_secs(3))?
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        let (unused, _) = mpsc::channel();
        drop(std::mem::replace(&mut self.commands, unused));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn handle(
    con: &mut Connection,
    recorder: &mut Option<Recorder>,
    recording: &mut Option<(String, Instant)>,
    request: &Request,
) -> Result<bool> {
    let scope = &request.scope;
    let same = recording.as_ref().is_some_and(|(owner, _)| owner == scope);
    match request.action {
        Action::Prepare if recording.is_none() => {
            // Open the Windows default input while the form appears. WASAPI stays paused.
            *recorder = Some(Recorder::open()?);
        }
        Action::Start if !same => {
            if recording.is_some() {
                bail!("Finish the other voice recording first");
            }
            if recorder.is_none() {
                *recorder = Some(Recorder::open()?);
            }
            if let Err(error) = recorder.as_mut().unwrap().start() {
                *recorder = None;
                return Err(error);
            }
            *recording = Some((scope.clone(), Instant::now() + MAX_DURATION));
            return Ok(true);
        }
        Action::Stop if same => {
            *recording = None;
            save_clip(con, recorder.as_mut().unwrap(), scope)?;
        }
        Action::Discard => {
            if same {
                *recording = None;
                // Dropping the stream stops the mic even if it was disconnected.
                *recorder = None;
            }
            super::discard(con, scope)?;
        }
        _ => return Ok(same),
    }
    Ok(false)
}

fn save_clip(con: &mut Connection, recorder: &mut Recorder, scope: &str) -> Result<()> {
    let audio = recorder.stop()?;
    let tx = con.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    super::validate_draft(&tx, scope)?;
    // Assign a new id so inference already underway cannot update a replacement clip.
    super::discard(&tx, scope)?;
    tx.execute(
        "INSERT INTO voice_jobs(scope,audio) VALUES(?,?)",
        params![scope, audio],
    )?;
    tx.commit()?;
    Ok(())
}

struct Recorder {
    stream: Stream,
    samples: Arc<Mutex<Capture>>,
    sample_rate: u32,
}

#[derive(Default)]
struct Capture {
    samples: Option<Vec<i16>>,
    error: Option<String>,
}

impl Recorder {
    fn open() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .context("Windows has no default microphone")?;
        let supported = device.default_input_config()?;
        let config = supported.config();
        let samples = Arc::new(Mutex::new(Capture::default()));
        let stream = match supported.sample_format() {
            SampleFormat::F32 => input::<f32>(&device, &config, &samples),
            SampleFormat::I16 => input::<i16>(&device, &config, &samples),
            SampleFormat::I32 => input::<i32>(&device, &config, &samples),
            SampleFormat::U16 => input::<u16>(&device, &config, &samples),
            _ => bail!("The default microphone uses an unsupported sample format"),
        }
        .context("Could not open the Windows default microphone")?;
        Ok(Self {
            stream,
            samples,
            sample_rate: config.sample_rate.0,
        })
    }

    fn start(&mut self) -> Result<()> {
        {
            let mut capture = self.samples.lock().unwrap();
            capture.error = None;
            capture.samples = Some(Vec::with_capacity(
                self.sample_rate as usize * MAX_DURATION.as_secs() as usize,
            ));
        }
        self.stream.play().context("Could not start the microphone")
    }

    fn stop(&mut self) -> Result<Vec<u8>> {
        let pause = self.stream.pause();
        let mut capture = self.samples.lock().unwrap();
        let samples = capture.samples.take().unwrap_or_default();
        if samples.is_empty() {
            if let Some(error) = capture.error.take() {
                bail!("{error}");
            }
            pause?;
            bail!("No audio was captured. Check the default microphone and try again.");
        }
        Ok(wav(self.sample_rate, &samples))
    }
}

fn input<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    capture: &Arc<Mutex<Capture>>,
) -> Result<Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    f32: FromSample<T>,
    i16: FromSample<f32>,
{
    let audio = Arc::clone(capture);
    let errors = Arc::clone(capture);
    let channels = usize::from(config.channels);
    let limit = config.sample_rate.0 as usize * MAX_DURATION.as_secs() as usize;
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            if let Some(samples) = &mut audio.lock().unwrap().samples {
                let remaining = limit - samples.len();
                samples.extend(data.chunks_exact(channels).take(remaining).map(|frame| {
                    let mono =
                        frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
                    mono.clamp(-1.0, 1.0).to_sample::<i16>()
                }));
            }
        },
        move |error| errors.lock().unwrap().error = Some(error.to_string()),
        None,
    )
}

fn wav(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(b"\x02\0\x10\0data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    bytes
}
