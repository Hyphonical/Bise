// SPDX-License-Identifier: AGPL-3.0-only

use std::env;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::ExitStatus;
use std::process::Stdio;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use anyhow::Context;
use anyhow::ensure;
use image::ImageFormat;
use image::RgbImage;
use serde::Deserialize;

// ── Constants ────────────────────────────────────────────────────────────────
const MAX_FRAMES: u32 = 16;
const SIZE: u32 = 224;
const GRID: u32 = 28;
const MAX_OUTPUT: u64 = 3 * 1024 * 1024;
const MAX_DIAGNOSTIC: u64 = 8192;
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const DECODE_TIMEOUT: Duration = Duration::from_secs(300);
const CONTAINERS: &str = "mov,matroska,webm,avi";

// ── Types ────────────────────────────────────────────────────────────────────
pub(crate) struct Tools {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}

#[rustfmt::skip]
pub(crate) struct Clip {
    pub frames:      Vec<RgbImage>,
    pub duration_ms: u64,
}

#[derive(Deserialize)]
struct Probe {
    streams: Vec<Stream>,
    format: Container,
}

#[derive(Deserialize)]
struct Stream {
    index: u32,
    duration: Option<String>,
}

#[derive(Deserialize)]
struct Container {
    duration: Option<String>,
}

struct MediaCommand(Command);

// ── Impls ────────────────────────────────────────────────────────────────────
impl Tools {
    pub(crate) fn detect() -> anyhow::Result<Self> {
        Ok(Self {
            ffmpeg: executable("ffmpeg", "FFmpeg")?,
            ffprobe: executable("ffprobe", "FFprobe")?,
        })
    }

    pub(crate) fn read(&self, path: &Path) -> anyhow::Result<Clip> {
        let output = MediaCommand::new(&self.ffprobe)
            .probe(path)
            .run(PROBE_TIMEOUT)
            .context("probing video")?;
        let probe: Probe = serde_json::from_slice(&output).context("reading FFprobe output")?;
        let stream = probe.streams.first().context("no video track found")?;
        let duration = stream
            .duration
            .as_deref()
            .and_then(seconds)
            .or_else(|| probe.format.duration.as_deref().and_then(seconds))
            .context("video duration unavailable")?;

        let output = MediaCommand::new(&self.ffmpeg)
            .decode(path, stream.index, duration)
            .run(DECODE_TIMEOUT)
            .context("decoding video")?;
        let frames = unpack_frames(&output)?;
        let milliseconds = duration.as_millis().max(1);
        Ok(Clip {
            frames,
            duration_ms: u64::try_from(milliseconds).context("video duration is too large")?,
        })
    }
}

impl MediaCommand {
    fn new(executable: &Path) -> Self {
        let mut command = Command::new(executable);
        command
            .env_remove("FFREPORT")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;

            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        Self(command)
    }

    fn version(mut self) -> Self {
        self.0.arg("-version");
        self
    }

    fn probe(mut self, path: &Path) -> Self {
        self.local_input();
        self.0
            .args(["-select_streams", "V:0"])
            .args(["-show_entries", "stream=index,duration:format=duration"])
            .args(["-of", "json", "-i"])
            .arg(path);
        self
    }

    fn decode(mut self, path: &Path, stream: u32, duration: Duration) -> Self {
        self.local_input();
        let window = duration.as_secs_f64() / f64::from(MAX_FRAMES);
        let width = format!("max({GRID},ceil(round({SIZE}*min(1,dar))/{GRID})*{GRID})");
        let height = format!("max({GRID},ceil(round({SIZE}*min(1,1/dar))/{GRID})*{GRID})");
        let select = format!(
            "select='isnan(prev_selected_t)+gt(floor(t/{window}),floor(prev_selected_t/{window}))'"
        );
        let scale = format!("scale=w='{width}':h='{height}':flags=area");
        let filter = ["setpts=PTS-STARTPTS", &select, &scale, "setsar=1"].join(",");
        self.0
            .args(["-nostdin", "-xerror", "-i"])
            .arg(path)
            .arg("-map")
            .arg(format!("0:{stream}"))
            .arg("-vf")
            .arg(filter)
            .arg("-frames:v")
            .arg(MAX_FRAMES.to_string())
            .args(["-vsync", "0", "-c:v", "bmp", "-pix_fmt", "bgr24"])
            .args(["-threads:v", "1", "-f", "image2pipe", "pipe:1"]);
        self
    }

    fn local_input(&mut self) {
        self.0
            .args(["-v", "error", "-protocol_whitelist", "file,pipe"])
            .args(["-format_whitelist", CONTAINERS]);
    }

    fn run(mut self, timeout: Duration) -> anyhow::Result<Vec<u8>> {
        let mut child = self.0.spawn().context("launching media tool")?;
        let stdout = child.stdout.take().context("opening media output")?;
        let stderr = child.stderr.take().context("opening media diagnostics")?;
        thread::scope(|scope| {
            let output = scope.spawn(|| read_pipe(stdout, MAX_OUTPUT));
            let diagnostic = scope.spawn(|| read_pipe(stderr, MAX_DIAGNOSTIC));
            let status = wait(&mut child, timeout)?;
            let diagnostic = diagnostic
                .join()
                .map_err(|_| anyhow::anyhow!("reading diagnostics"))??;
            let diagnostic = String::from_utf8_lossy(&diagnostic);
            let diagnostic = diagnostic.lines().next().unwrap_or_default();
            ensure!(status.success(), "{status}: {diagnostic}");
            let output = output
                .join()
                .map_err(|_| anyhow::anyhow!("reading media output"))??;
            ensure!(
                u64::try_from(output.len())? <= MAX_OUTPUT,
                "media output exceeds limit"
            );
            Ok(output)
        })
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn executable(name: &str, label: &str) -> anyhow::Result<PathBuf> {
    let filename = format!("{name}{}", env::consts::EXE_SUFFIX);
    let search = env::var_os("PATH").unwrap_or_default();
    let current = env::current_dir()?;
    let path = env::split_paths(&search)
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(|directory| current.join(directory).join(&filename))
        .find(|path| is_executable(path))
        .with_context(|| format!("{label} not found on PATH"))?;
    MediaCommand::new(&path)
        .version()
        .run(PROBE_TIMEOUT)
        .with_context(|| format!("{label} could not run"))?;
    Ok(path)
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        if metadata.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    metadata.is_file()
}

fn seconds(value: &str) -> Option<Duration> {
    let parsed = Duration::try_from_secs_f64(value.parse().ok()?).ok()?;
    (!parsed.is_zero()).then_some(parsed)
}

fn unpack_frames(mut bytes: &[u8]) -> anyhow::Result<Vec<RgbImage>> {
    let mut frames = Vec::new();
    while !bytes.is_empty() {
        let Some([b'B', b'M', size @ ..]) = bytes.get(..6) else {
            anyhow::bail!("invalid video frame header");
        };
        let length = usize::try_from(u32::from_le_bytes(size.try_into()?))?;
        ensure!(
            length >= 54 && length <= bytes.len(),
            "incomplete video frame"
        );
        let (frame, remaining) = bytes.split_at(length);
        let rgb = image::load_from_memory_with_format(frame, ImageFormat::Bmp)?.into_rgb8();
        ensure!(
            rgb.width().max(rgb.height()) <= SIZE,
            "video frame exceeds size limit"
        );
        frames.push(rgb);
        bytes = remaining;
    }
    ensure!(!frames.is_empty(), "no frames decoded");
    ensure!(
        frames.len() <= usize::try_from(MAX_FRAMES)?,
        "too many video frames"
    );
    Ok(frames)
}

fn read_pipe(mut pipe: impl Read, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    (&mut pipe).take(limit + 1).read_to_end(&mut bytes)?;
    std::io::copy(&mut pipe, &mut std::io::sink())?;
    Ok(bytes)
}

fn wait(child: &mut Child, timeout: Duration) -> anyhow::Result<ExitStatus> {
    let started = Instant::now();
    let error = loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(20)),
            Ok(None) => break anyhow::anyhow!("media tool timed out"),
            Err(error) => break error.into(),
        }
    };
    if let Err(kill_error) = child.kill()
        && child.try_wait()?.is_none()
    {
        return Err(kill_error).context(error);
    }
    child
        .wait()
        .context("waiting for media tool after stopping it")?;
    Err(error)
}

#[cfg(test)]
#[path = "../../tests/video/tools.rs"]
mod tests;
