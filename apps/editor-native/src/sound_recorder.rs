//! 소리 넣기 › 녹음: the microphone recorded through Windows' waveIn functions into a 16-bit mono
//! WAV file of 22.05 kHz. The device is opened, read and closed on one thread of its own; dropping
//! the [`Recorder`] stops that thread and waits for it, so no way out of the dialog leaves the
//! microphone in use.

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_COMMAND};

const RATE: u32 = 22_050;
/// One channel of 16-bit samples.
const FRAME: usize = 2;
const BYTES_A_SECOND: usize = RATE as usize * FRAME;
/// A tenth of a second, so the time shown and 중지 follow at once.
const BUFFER: usize = BYTES_A_SECOND / 10;
const BUFFERS: usize = 10;
/// The longest recording: about 26 MB.
pub(crate) const MOST_SECONDS: usize = 600;
/// A device that gives nothing for so long has been taken away.
const SILENT_DEVICE: Duration = Duration::from_secs(3);

const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_MAPPER: u32 = u32::MAX;
const WHDR_DONE: u32 = 1;
const MMSYSERR_BADDEVICEID: u32 = 2;
const MMSYSERR_ALLOCATED: u32 = 4;
const MMSYSERR_NODRIVER: u32 = 6;
const WAVERR_BADFORMAT: u32 = 32;

/// WAVEFORMATEX.
#[repr(C)]
pub(crate) struct WaveFormat {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_a_second: u32,
    frame: u16,
    bits: u16,
    extra: u16,
}

/// WAVEHDR. The driver writes `recorded` and `flags` while it holds the buffer.
#[repr(C)]
pub(crate) struct WaveHeader {
    data: *mut u8,
    length: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut c_void,
    reserved: usize,
}

windows::core::link!("winmm.dll" "system" fn waveInGetNumDevs() -> u32);
windows::core::link!("winmm.dll" "system" fn waveInOpen(
    handle: *mut *mut c_void, device: u32, format: *const WaveFormat, callback: usize, instance: usize, flags: u32
) -> u32);
windows::core::link!("winmm.dll" "system" fn waveInPrepareHeader(handle: *mut c_void, header: *mut WaveHeader, size: u32) -> u32);
windows::core::link!("winmm.dll" "system" fn waveInUnprepareHeader(handle: *mut c_void, header: *mut WaveHeader, size: u32) -> u32);
windows::core::link!("winmm.dll" "system" fn waveInAddBuffer(handle: *mut c_void, header: *mut WaveHeader, size: u32) -> u32);
windows::core::link!("winmm.dll" "system" fn waveInStart(handle: *mut c_void) -> u32);
windows::core::link!("winmm.dll" "system" fn waveInReset(handle: *mut c_void) -> u32);
windows::core::link!("winmm.dll" "system" fn waveInClose(handle: *mut c_void) -> u32);

const HEADER_SIZE: u32 = size_of::<WaveHeader>() as u32;

const NO_MICROPHONE: &str = "마이크가 없습니다. 마이크를 연결한 뒤 다시 녹음하세요.";
const NOT_STARTED: &str = "녹음을 시작할 수 없습니다.";

fn refused(code: u32) -> &'static str {
    match code {
        MMSYSERR_BADDEVICEID | MMSYSERR_NODRIVER => NO_MICROPHONE,
        MMSYSERR_ALLOCATED => "다른 프로그램이 마이크를 쓰고 있어 녹음할 수 없습니다.",
        WAVERR_BADFORMAT => "이 마이크는 Jueony가 녹음하는 형식(22.05kHz, 16비트, 모노)을 쓸 수 없습니다.",
        _ => "마이크를 열 수 없습니다. Windows 설정 › 개인 정보 및 보안 › 마이크에서 데스크톱 앱이 마이크를 쓰도록 켜져 있는지 확인하세요.",
    }
}

/// The open device with its buffers; closed when dropped.
struct Microphone {
    handle: *mut c_void,
    /// Each header and its buffer stay where they are while the driver holds them. Both are
    /// reached through raw pointers only and freed after the device is closed.
    headers: Vec<*mut WaveHeader>,
    /// The buffer that fills next.
    next: usize,
}

impl Microphone {
    fn open() -> Result<Self, u32> {
        let format = WaveFormat {
            tag: WAVE_FORMAT_PCM, channels: 1, rate: RATE, bytes_a_second: BYTES_A_SECOND as u32, frame: FRAME as u16, bits: 16, extra: 0,
        };
        let mut handle = std::ptr::null_mut();
        let opened = unsafe { waveInOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, 0) };
        if opened != 0 {
            return Err(opened);
        }
        let mut microphone = Self { handle, headers: Vec::with_capacity(BUFFERS), next: 0 };
        for _ in 0..BUFFERS {
            let data = Box::into_raw(vec![0_u8; BUFFER].into_boxed_slice()).cast::<u8>();
            let header = Box::into_raw(Box::new(WaveHeader {
                data, length: BUFFER as u32, recorded: 0, user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0,
            }));
            microphone.headers.push(header);
            let prepared = unsafe { waveInPrepareHeader(handle, header, HEADER_SIZE) };
            let added = if prepared == 0 { unsafe { waveInAddBuffer(handle, header, HEADER_SIZE) } } else { prepared };
            if added != 0 {
                return Err(added);
            }
        }
        match unsafe { waveInStart(handle) } {
            0 => Ok(microphone),
            code => Err(code),
        }
    }

    /// Takes the next buffer's sound when the driver has finished with it.
    fn take(&mut self, samples: &mut Vec<u8>) -> bool {
        let header = self.headers[self.next];
        if unsafe { std::ptr::read_volatile(&raw const (*header).flags) } & WHDR_DONE == 0 {
            return false;
        }
        let recorded = unsafe { std::ptr::read_volatile(&raw const (*header).recorded) } as usize;
        samples.extend_from_slice(unsafe { std::slice::from_raw_parts((*header).data, recorded.min(BUFFER)) });
        true
    }

    /// Gives the buffer just taken back to the driver; false when the device is gone.
    fn give_back(&mut self) -> bool {
        let header = self.headers[self.next];
        self.next = (self.next + 1) % self.headers.len();
        unsafe {
            (*header).recorded = 0;
            (*header).flags &= !WHDR_DONE;
            waveInAddBuffer(self.handle, header, HEADER_SIZE) == 0
        }
    }

    /// Stops and takes what the driver still held.
    fn finish(mut self, samples: &mut Vec<u8>) {
        unsafe { waveInReset(self.handle) };
        for _ in 0..self.headers.len() {
            if !self.take(samples) {
                break;
            }
            self.next = (self.next + 1) % self.headers.len();
        }
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        unsafe {
            // Every buffer comes back before it is let go.
            waveInReset(self.handle);
            for header in &self.headers {
                waveInUnprepareHeader(self.handle, *header, HEADER_SIZE);
            }
            let closed = waveInClose(self.handle) == 0;
            for header in self.headers.drain(..) {
                // A driver that would not close may still write there: the memory is left to it.
                if closed {
                    let header = Box::from_raw(header);
                    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(header.data, BUFFER)));
                }
            }
        }
    }
}

/// What the recording thread and the dialog both see.
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    over: AtomicBool,
    bytes: AtomicUsize,
}

pub(crate) struct Recorder {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<Vec<u8>>>,
}

impl Recorder {
    /// Starts recording. `window` gets WM_COMMAND with `tick` each time another second has
    /// passed and when the recording ends by itself.
    pub(crate) fn start(window: HWND, tick: u16) -> Result<Self, &'static str> {
        if unsafe { waveInGetNumDevs() } == 0 {
            return Err(NO_MICROPHONE);
        }
        let shared = Arc::new(Shared::default());
        let seen = Arc::clone(&shared);
        let (opened, answer) = channel();
        let window = window.0 as usize;
        let thread = std::thread::Builder::new().name("jueony-recorder".to_owned()).spawn(move || {
            record(&seen, &opened, || {
                let window = HWND(window as *mut c_void);
                let _ = unsafe { PostMessageW(Some(window), WM_COMMAND, WPARAM(usize::from(tick)), LPARAM(0)) };
            })
        }).map_err(|_| NOT_STARTED)?;
        let recorder = Self { shared, thread: Some(thread) };
        match answer.recv() {
            Ok(0) => Ok(recorder),
            Ok(code) => Err(refused(code)),
            Err(_) => Err(NOT_STARTED),
        }
    }

    pub(crate) fn seconds(&self) -> usize {
        self.shared.bytes.load(Ordering::Relaxed) / BYTES_A_SECOND
    }

    /// Whether it ended by itself: the longest time passed or the microphone was taken away.
    pub(crate) fn over(&self) -> bool {
        self.shared.over.load(Ordering::Acquire)
    }

    /// Stops, closes the microphone and gives the samples.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        self.stop()
    }

    fn stop(&mut self) -> Vec<u8> {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.thread.take().and_then(|thread| thread.join().ok()).unwrap_or_default()
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop();
    }
}

fn record(shared: &Shared, opened: &Sender<u32>, tick: impl Fn()) -> Vec<u8> {
    let mut microphone = match Microphone::open() {
        Ok(microphone) => microphone,
        Err(code) => {
            let _ = opened.send(code);
            return Vec::new();
        }
    };
    let _ = opened.send(0);
    let mut samples = Vec::new();
    let mut heard = Instant::now();
    while !shared.stop.load(Ordering::Relaxed) {
        let mut going = true;
        while going && microphone.take(&mut samples) {
            heard = Instant::now();
            let before = shared.bytes.swap(samples.len(), Ordering::Relaxed);
            if samples.len() / BYTES_A_SECOND != before / BYTES_A_SECOND {
                tick();
            }
            going = microphone.give_back() && samples.len() < MOST_SECONDS * BYTES_A_SECOND;
        }
        if !going || heard.elapsed() > SILENT_DEVICE {
            shared.over.store(true, Ordering::Release);
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    microphone.finish(&mut samples);
    samples.truncate(MOST_SECONDS * BYTES_A_SECOND);
    if shared.over.load(Ordering::Relaxed) {
        tick();
    }
    samples
}

/// The samples as a WAV file.
pub(crate) fn wav(samples: &[u8]) -> Vec<u8> {
    let samples = &samples[..samples.len() / FRAME * FRAME];
    let length = samples.len() as u32;
    let mut file = Vec::with_capacity(samples.len() + 44);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(length + 36).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    file.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&RATE.to_le_bytes());
    file.extend_from_slice(&(BYTES_A_SECOND as u32).to_le_bytes());
    file.extend_from_slice(&(FRAME as u16).to_le_bytes());
    file.extend_from_slice(&16_u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&length.to_le_bytes());
    file.extend_from_slice(samples);
    file
}

/// Whether nothing at all came in: the microphone is off or Windows keeps it from Jueony.
pub(crate) fn is_silent(samples: &[u8]) -> bool {
    samples.iter().all(|byte| *byte == 0)
}

/// The length of a recording in seconds.
pub(crate) fn length(samples: &[u8]) -> usize {
    samples.len() / BYTES_A_SECOND
}

pub(crate) fn clock(seconds: usize) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_become_a_mono_wav_file_of_whole_frames() {
        let file = wav(&[1, 2, 3, 4, 5]);
        assert_eq!(file.len(), 48);
        assert_eq!((&file[..4], &file[8..16], &file[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
        let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        assert_eq!((number(4), number(24), number(28), number(40)), (40, 22_050, 44_100, 4));
        assert_eq!((&file[20..24], &file[32..36], &file[44..]), (&[1_u8, 0, 1, 0][..], &[2_u8, 0, 16, 0][..], &[1_u8, 2, 3, 4][..]));
    }

    #[test]
    fn the_clock_the_messages_and_the_layouts() {
        assert_eq!((clock(0), clock(65), clock(MOST_SECONDS)), ("0:00".to_owned(), "1:05".to_owned(), "10:00".to_owned()));
        assert_eq!(length(&vec![0; BYTES_A_SECOND * 2 + 10]), 2);
        assert!(is_silent(&[0, 0]) && !is_silent(&[0, 1]));
        assert_eq!(refused(MMSYSERR_BADDEVICEID), NO_MICROPHONE);
        assert!(refused(1).contains("개인 정보"));
        // As winmm reads them.
        assert_eq!(size_of::<WaveHeader>(), if cfg!(target_pointer_width = "64") { 48 } else { 32 });
        assert_eq!(std::mem::offset_of!(WaveFormat, extra), 16);
    }
}
