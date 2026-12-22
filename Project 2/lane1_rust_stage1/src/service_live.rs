//! Bounded latest-frame MJPEG reader; no scene writes.
//! Transient disconnects retry with bounded backoff until the worker's
//! recovery deadline, or until operator cancellation. Authentication fails closed.
use crate::control::{Api, Result, enc};
use std::{
    io::Read,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const MAX_JPEG: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct Frame {
    pub seq: u64,
    pub generation: u64,
    pub jpeg: Arc<Vec<u8>>,
    pub at: Instant,
}

#[derive(Clone, Default)]
pub struct RetryInfo {
    pub attempt: u64,
    pub delay_seconds: u64,
    pub reason: String,
}

#[derive(Default)]
struct State {
    latest: Option<Frame>,
    terminal: Option<String>,
    sequence: u64,
    retry: RetryInfo,
}

pub struct Stream {
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    qa_disconnect: Arc<AtomicBool>,
}

impl Stream {
    pub fn start(source: String, width: u32) -> Self {
        let state = Arc::new(Mutex::new(State::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let s = state.clone();
        let q = stop.clone();
        let qa_disconnect = Arc::new(AtomicBool::new(false));
        let qa = qa_disconnect.clone();
        let thread = thread::spawn(move || reader(source, width, s, q, qa));
        Self { state, stop, thread: Some(thread), qa_disconnect }
    }
    pub fn request_qa_disconnect(&self) {
        self.qa_disconnect.store(true, Ordering::Release);
    }
    pub fn latest(&self) -> (Option<Frame>, Option<String>, RetryInfo) {
        let s = self.state.lock().unwrap();
        (s.latest.clone(), s.terminal.clone(), s.retry.clone())
    }
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}
impl Drop for Stream { fn drop(&mut self) { self.stop(); } }

fn retry_delay(streak: u32) -> u64 {
    1u64 << streak.saturating_sub(1).min(3)
}

fn denied(message: &str) -> bool {
    message.ends_with("HTTP 401") || message.ends_with("HTTP 403")
}

struct Failure {
    reason: String,
    fatal: bool,
    had_frames: bool,
}

fn reader(source: String, width: u32, state: Arc<Mutex<State>>, stop: Arc<AtomicBool>, qa_disconnect: Arc<AtomicBool>) {
    let mut generation = 0u64;
    let mut streak = 0u32;
    let mut attempts = 0u64;
    while !stop.load(Ordering::Acquire) {
        generation += 1;
        let connected_since = Instant::now();
        let outcome = read_connection(&source, width, generation, &state, &stop, &qa_disconnect);
        if stop.load(Ordering::Acquire) { break; }
        let failure = match outcome {
            Ok(had_frames) => Failure { reason: "MJPEG EOF".into(), fatal: false, had_frames },
            Err(e) => e,
        };
        if failure.fatal {
            let mut s = state.lock().unwrap();
            s.latest = None;
            s.terminal = Some(failure.reason);
            return;
        }
        // A single brief burst must not reset a failing connection's backoff.
        streak = if failure.had_frames && connected_since.elapsed() >= Duration::from_secs(15) {
            1
        } else {
            streak.saturating_add(1)
        };
        attempts = attempts.saturating_add(1);
        let delay = retry_delay(streak);
        {
            let mut s = state.lock().unwrap();
            s.latest = None;
            s.retry = RetryInfo { attempt: attempts, delay_seconds: delay, reason: failure.reason };
        }
        // Worker owns the total deadline; this thread never retries writes.
        for _ in 0..delay * 10 {
            if stop.load(Ordering::Acquire) { return; }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

fn read_connection(
    source: &str, width: u32, generation: u64, state: &Mutex<State>, stop: &AtomicBool, qa_disconnect: &AtomicBool,
) -> std::result::Result<bool, Failure> {
    let api = Api::discover().map_err(|e| Failure { reason: e, fatal: true, had_frames: false })?;
    let path = format!("/mjpeg/{}?full=1&width={width}", enc(source));
    let r = api.request("GET", &path, None).map_err(|e| Failure {
        fatal: denied(&e), reason: e, had_frames: false,
    })?;
    if !r.header("Content-Type").unwrap_or("").to_ascii_lowercase().contains("multipart/") {
        return Err(Failure { reason: "Not a multipart MJPEG source".into(), fatal: false, had_frames: false });
    }
    let mut response = r.into_reader();
    let mut parser = JpegParser::default();
    let mut chunk = [0u8; 16384];
    let mut had = false;
    while !stop.load(Ordering::Acquire) {
        // Returning drops the live HTTP response. Same ordinary retry path.
        if qa_disconnect.swap(false, Ordering::AcqRel) {
            return Err(Failure { reason: "QA one-shot MJPEG connection close".into(), fatal: false, had_frames: had });
        }
        let n = response.read(&mut chunk).map_err(|_| Failure {
            reason: "MJPEG read failed/timed out".into(), fatal: false, had_frames: had,
        })?;
        if n == 0 { return Ok(had); }
        let frames = parser.feed(&chunk[..n]).map_err(|e| Failure {
            reason: e, fatal: false, had_frames: had,
        })?;
        for jpeg in frames {
            if stop.load(Ordering::Acquire) { return Ok(had); }
            let mut s = state.lock().unwrap();
            s.sequence += 1;
            let seq = s.sequence;
            s.latest = Some(Frame { seq, generation, jpeg: Arc::new(jpeg), at: Instant::now() });
            had = true;
        }
    }
    Ok(had)
}

#[derive(Default)]
struct JpegParser { buf: Vec<u8> }
impl JpegParser {
    fn feed(&mut self, data: &[u8]) -> Result<Vec<Vec<u8>>> {
        self.buf.extend_from_slice(data);
        let mut frames = Vec::new();
        loop {
            let Some(start) = self.buf.windows(2).position(|x| x == [0xff,0xd8]) else {
                if self.buf.len() > 1 {
                    let last = *self.buf.last().unwrap();
                    self.buf.clear();
                    self.buf.push(last)
                }
                break
            };
            if start > 0 { self.buf.drain(..start); }
            let Some(end) = self.buf[2..].windows(2).position(|x| x == [0xff,0xd9]).map(|x| x + 4) else {
                if self.buf.len() > MAX_JPEG { return Err("Oversized JPEG".into()); }
                break
            };
            if end > MAX_JPEG { return Err("Oversized JPEG".into()); }
            frames.push(self.buf.drain(..end).collect());
        }
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_markers_and_two_jpegs() {
        let mut p = JpegParser::default();
        assert!(p.feed(&[1,2,0xff]).unwrap().is_empty());
        assert!(p.feed(&[0xd8,1,2,0xff]).unwrap().is_empty());
        let frames = p.feed(&[0xd9,0,0xff,0xd8,3,0xff,0xd9]).unwrap();
        assert_eq!(frames, vec![vec![0xff,0xd8,1,2,0xff,0xd9], vec![0xff,0xd8,3,0xff,0xd9]]);
    }
    #[test]
    fn retry_backoff_caps_without_attempt_exhaustion() {
        assert_eq!((1..=7).map(retry_delay).collect::<Vec<_>>(), vec![1,2,4,8,8,8,8]);
        assert_eq!(retry_delay(u32::MAX), 8);
    }
    #[test]
    fn permission_errors_are_terminal_but_transient_errors_retry() {
        assert!(denied("GET /mjpeg/source: HTTP 401"));
        assert!(denied("GET /mjpeg/source: HTTP 403"));
        assert!(!denied("GET /mjpeg/source: HTTP 429"));
        assert!(!denied("GET /mjpeg/source: HTTP 503"));
        assert!(!denied("MJPEG EOF"));
    }
}
