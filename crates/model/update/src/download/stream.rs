/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.383892
+ Revised: 	2026/12/23 21:47:58.434710
*/

//! Steps 2–4 of a download: request the program, stream it into a temporary file while hashing,
//! stop on cancel, size, stall or time, then flush.

use std::io::{Read, Write};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tempfile::NamedTempFile;

use super::{DownloadError, DownloadJob, LOG, Progress, Watch};
use crate::install::DOWNLOAD_PREFIX;
use crate::signature::hashes::{Digests, Hasher};

/// The body in pieces; an empty piece marks its end, so a reader that stops without one (a panic)
/// is told apart from a finished body.
type Chunks = mpsc::Receiver<std::io::Result<Vec<u8>>>;

/// Chunks the reader may get ahead of the writer before it waits: a few, so a slow disk
/// backpressures the network read instead of buffering the whole download in memory.
const READ_AHEAD: usize = 4;

fn disk(error: std::io::Error) -> DownloadError {
    DownloadError::Disk(error.to_string())
}

pub(super) fn stream(
    job: DownloadJob<'_>,
    watch: Watch<'_>,
    progress: &mut dyn FnMut(Progress),
) -> Result<(NamedTempFile, Digests), DownloadError> {
    let (folder, limits) = (job.folder, watch.limits);
    let body = job.http.open(&job.offer.binary.url, "application/octet-stream")?;
    if body.length.is_some_and(|length| length > limits.max_bytes) {
        return Err(DownloadError::TooLarge);
    }
    std::fs::create_dir_all(folder).map_err(disk)?;
    let mut file = tempfile::Builder::new().prefix(DOWNLOAD_PREFIX).tempfile_in(folder).map_err(disk)?;
    let chunks = read_in_background(body.reader, limits.chunk).map_err(|error| {
        tracing::error!(target: LOG, %error, "could not start the download reader");
        DownloadError::Interrupted
    })?;
    let mut meter = Meter::new(body.length, progress);
    let mut hasher = Hasher::new();
    copy(&chunks, &mut meter, watch, |chunk| {
        hasher.update(chunk);
        file.write_all(chunk).map_err(disk)
    })?;
    // Short or long, a body that isn't the size it declared didn't arrive whole.
    if body.length.is_some_and(|length| length != meter.received) {
        return Err(DownloadError::Truncated);
    }
    file.as_file_mut().sync_all().map_err(disk)?;
    Ok((file, hasher.finish()))
}

/// Hands each chunk to `write` until the body ends, checking the limits between chunks.
fn copy(
    chunks: &Chunks,
    meter: &mut Meter,
    watch: Watch<'_>,
    mut write: impl FnMut(&[u8]) -> Result<(), DownloadError>,
) -> Result<(), DownloadError> {
    let Watch { limits, cancel } = watch;
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(DownloadError::Cancelled);
        }
        let left = limits.total.checked_sub(started.elapsed()).ok_or(DownloadError::TookTooLong)?;
        // A short wait keeps Cancel quick; a stall is measured from the last data.
        match chunks.recv_timeout(left.min(Duration::from_millis(250))) {
            Ok(chunk) => {
                // The cause is logged here: the user sees only "didn't arrive whole" (Truncated).
                let chunk = chunk.map_err(|error| {
                    tracing::warn!(target: LOG, %error, "the download's connection broke off");
                    DownloadError::Truncated
                })?;
                if chunk.is_empty() {
                    return Ok(());
                }
                if meter.add(chunk.len() as u64) > limits.max_bytes {
                    return Err(DownloadError::TooLarge);
                }
                write(&chunk)?;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => meter.idle_check(limits.stall)?,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                tracing::error!(target: LOG, "the download's reader stopped before the end");
                return Err(DownloadError::Interrupted);
            }
        }
    }
}

/// Reads on its own thread, so a read that never returns can't stop the stall and cancel checks;
/// an `Err` means that thread couldn't be started.
fn read_in_background(mut reader: Box<dyn Read + Send>, chunk: usize) -> std::io::Result<Chunks> {
    let (sender, receiver) = mpsc::sync_channel(READ_AHEAD);
    std::thread::Builder::new().name("reixa-update-read".to_owned()).spawn(move || {
        let mut buffer = vec![0u8; chunk];
        loop {
            let piece = match reader.read(&mut buffer) {
                // At the end the piece is empty: the end mark.
                Ok(read) => Ok(buffer[..read].to_vec()),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => Err(error),
            };
            let is_last = piece.as_ref().is_ok_and(Vec::is_empty) || piece.is_err();
            if sender.send(piece).is_err() || is_last {
                return;
            }
        }
    })?;
    Ok(receiver)
}

/// Counts bytes, reports progress steps and notices a stall.
struct Meter<'a> {
    length: Option<u64>,
    received: u64,
    last_step: Option<u64>,
    last_data: Instant,
    progress: &'a mut dyn FnMut(Progress),
}

impl<'a> Meter<'a> {
    fn new(length: Option<u64>, progress: &'a mut dyn FnMut(Progress)) -> Self {
        Self { length, received: 0, last_step: None, last_data: Instant::now(), progress }
    }

    fn add(&mut self, bytes: u64) -> u64 {
        self.received += bytes;
        self.last_data = Instant::now();
        let (step, report) = match self.length.filter(|length| *length > 0) {
            Some(length) => {
                let percent = (self.received.min(length) * 100 / length) as u8;
                (u64::from(percent), Progress::Percent(percent))
            }
            None => (self.received / (1024 * 1024), Progress::Bytes(self.received)),
        };
        if self.last_step != Some(step) {
            self.last_step = Some(step);
            (self.progress)(report);
        }
        self.received
    }

    fn idle_check(&self, stall: Duration) -> Result<(), DownloadError> {
        if self.last_data.elapsed() >= stall {
            tracing::warn!(target: LOG, "the download stalled");
            Err(DownloadError::Stalled)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::download::Limits;

    fn copied(pieces: Vec<std::io::Result<Vec<u8>>>) -> Result<Vec<u8>, DownloadError> {
        let (sender, chunks) = mpsc::sync_channel(pieces.len().max(1));
        for piece in pieces {
            sender.send(piece).unwrap();
        }
        drop(sender);
        let (cancel, mut progress) = (AtomicBool::new(false), |_: Progress| {});
        let mut meter = Meter::new(None, &mut progress);
        let mut body = Vec::new();
        copy(&chunks, &mut meter, Watch { limits: Limits::default(), cancel: &cancel }, |chunk| {
            body.extend_from_slice(chunk);
            Ok(())
        })?;
        Ok(body)
    }

    #[test]
    fn a_body_ends_at_its_end_mark() {
        assert_eq!(copied(vec![Ok(b"ab".to_vec()), Ok(b"c".to_vec()), Ok(Vec::new())]), Ok(b"abc".to_vec()));
    }

    #[test]
    fn a_reader_gone_without_the_end_mark_is_an_interrupted_download() {
        assert_eq!(copied(vec![Ok(b"ab".to_vec())]), Err(DownloadError::Interrupted));
    }
}
