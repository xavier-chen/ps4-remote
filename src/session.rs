//! Thread boundary for libchiaki. The C side joins all workers before Drop
//! releases the callback context. Rendering and SDL stay on the main thread.
use crate::profile::{Credentials, Profile, Quality, address};
use anyhow::{Context, Result, ensure};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    net::Ipv4Addr,
    ptr::NonNull,
    sync::{
        OnceLock,
        mpsc::{self, Receiver, Sender, SyncSender},
    },
};

type Handle = *mut c_void;
unsafe extern "C" {
    fn chiaki_lib_init() -> c_int;
    fn chiaki_quit_reason_string(code: c_int) -> *const c_char;
    fn rp_register(ip: *const c_char, account: *const u8, pin: u32, out: *mut Credentials) -> bool;
    fn rp_wake(ip: *const c_char, id: u64) -> bool;
    fn rp_create(
        fps: u32,
        vaapi: bool,
        user: Handle,
        notify: extern "C" fn(Handle, c_int, c_int, c_int),
        pcm: extern "C" fn(Handle, *const i16, usize, u32, u32),
    ) -> Handle;
    fn rp_destroy(remote: Handle);
    fn rp_connect(
        remote: Handle,
        ip: *const c_char,
        keys: *const Credentials,
        resolution: c_int,
        fps: c_int,
    ) -> bool;
    fn rp_login(remote: Handle, pin: *const u8);
    fn rp_input(remote: Handle, buttons: u32, l2: u8, r2: u8, axes: *const i16);
    fn rp_frame(
        remote: Handle,
        pixels: *mut u8,
        capacity: c_int,
        width: *mut c_int,
        height: *mut c_int,
    ) -> c_int;
    fn rp_sample(remote: Handle, padded: *mut u8, len: usize) -> bool;
}

fn init() -> Result<()> {
    static OK: OnceLock<bool> = OnceLock::new();
    ensure!(
        *OK.get_or_init(|| unsafe { chiaki_lib_init() == 0 }),
        "libchiaki 初始化失败"
    );
    Ok(())
}

pub fn register(ip: Ipv4Addr, account: [u8; 8], pin: u32) -> Result<Profile> {
    init()?;
    let host = CString::new(ip.to_string())?;
    let mut keys = Credentials::default();
    // Synchronous call on a worker. Native code joins before we read keys.
    ensure!(
        unsafe { rp_register(host.as_ptr(), account.as_ptr(), pin, &mut keys) },
        "配对失败，请确认 IP 和账号 ID，并在 PS4 上重新获取配对码"
    );
    Ok(Profile { ip, keys })
}

pub fn wake(profile: &Profile) -> Result<()> {
    init()?;
    let ip = CString::new(address(&profile.ip.to_string())?.to_string())?;
    let id = profile
        .keys
        .registration
        .split(|b| *b == 0)
        .next()
        .unwrap_or_default();
    ensure!(
        id.len() <= 8 && id.iter().all(u8::is_ascii_hexdigit),
        "无效的唤醒信息"
    );
    let id = u64::from_str_radix(std::str::from_utf8(id)?, 16)?;
    ensure!(unsafe { rp_wake(ip.as_ptr(), id) }, "无法发送唤醒请求");
    Ok(())
}

#[derive(Debug)]
pub enum Event {
    Connected,
    Login(bool),
    Rumble(u8, u8),
    Quit(Option<String>),
    Blocked(bool),
}

pub struct Sound {
    pub samples: Vec<i16>,
    pub channels: u8,
    pub rate: i32,
}

struct Callbacks {
    events: Sender<Event>,
    audio: SyncSender<Sound>,
}

extern "C" fn notify(user: Handle, kind: c_int, a: c_int, b: c_int) {
    let event = match kind {
        0 => Event::Connected,
        1 => Event::Login(a != 0),
        2 => Event::Rumble(a as u8, b as u8),
        3 => Event::Quit((b != 0).then(|| {
            // libchiaki returns a static message, independent of network payloads.
            unsafe { CStr::from_ptr(chiaki_quit_reason_string(a)) }
                .to_string_lossy()
                .into_owned()
        })),
        4 => Event::Blocked(a != 0),
        _ => return,
    };
    let cb = unsafe { &*user.cast::<Callbacks>() };
    let _ = cb.events.send(event);
}

extern "C" fn pcm(user: Handle, data: *const i16, len: usize, channels: u32, rate: u32) {
    if data.is_null()
        || !(1..=2).contains(&channels)
        || !(8000..=48000).contains(&rate)
        || !(1..=11520).contains(&len)
    {
        return;
    }
    // The source is owned by the decoder and reused after this callback.
    let cb = unsafe { &*user.cast::<Callbacks>() };
    let samples = unsafe { std::slice::from_raw_parts(data, len) }.to_vec();
    let _ = cb.audio.try_send(Sound {
        samples,
        channels: channels as u8,
        rate: rate as i32,
    });
}

#[derive(Default, PartialEq, Eq, Debug, Clone, Copy)]
pub struct Input {
    pub buttons: u32,
    pub l2: u8,
    pub r2: u8,
    pub axes: [i16; 4],
}

#[derive(PartialEq, Eq, Copy, Clone, Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub nv12: bool,
}

pub struct Session {
    handle: NonNull<c_void>,
    _callbacks: Box<Callbacks>,
    pub events: Receiver<Event>,
    pub audio: Receiver<Sound>,
    quality: Quality,
}

impl Session {
    pub fn new(quality: Quality, hardware: bool) -> Result<Self> {
        init()?;
        let (events_tx, events) = mpsc::channel();
        let (audio_tx, audio) = mpsc::sync_channel(6);
        let cb = Box::new(Callbacks {
            events: events_tx,
            audio: audio_tx,
        });
        let user = std::ptr::from_ref(&*cb).cast_mut().cast();
        let handle = NonNull::new(unsafe {
            rp_create(quality.preset().1 as u32, hardware, user, notify, pcm)
        })
        .context(if hardware {
            "VA-API 初始化失败"
        } else {
            "H.264 解码器初始化失败"
        })?;
        Ok(Self {
            handle,
            _callbacks: cb,
            events,
            audio,
            quality,
        })
    }

    pub fn connect(&mut self, profile: &Profile) -> Result<()> {
        address(&profile.ip.to_string())?;
        let ip = CString::new(profile.ip.to_string())?;
        let (resolution, fps) = self.quality.preset();
        ensure!(
            unsafe {
                rp_connect(
                    self.handle.as_ptr(),
                    ip.as_ptr(),
                    &profile.keys,
                    resolution,
                    fps,
                )
            },
            "无法启动串流会话"
        );
        Ok(())
    }

    pub fn login(&self, pin: [u8; 4]) {
        unsafe { rp_login(self.handle.as_ptr(), pin.as_ptr()) }
    }

    pub fn input(&self, state: Input) {
        unsafe {
            rp_input(
                self.handle.as_ptr(),
                state.buttons,
                state.l2,
                state.r2,
                state.axes.as_ptr(),
            )
        }
    }

    pub fn frame(&self, pixels: &mut [u8]) -> Result<Option<Frame>> {
        let (mut width, mut height) = (0, 0);
        let capacity = pixels.len().try_into()?;
        let format = unsafe {
            rp_frame(
                self.handle.as_ptr(),
                pixels.as_mut_ptr(),
                capacity,
                &mut width,
                &mut height,
            )
        };
        if format == 0 {
            return Ok(None);
        }
        ensure!(
            matches!(format, 1 | 2)
                && (2..=1920).contains(&width)
                && (2..=1080).contains(&height)
                && width % 2 == 0
                && height % 2 == 0
                && width * height * 3 / 2 <= capacity,
            "无法读取视频帧，请尝试软件解码"
        );
        Ok(Some(Frame {
            width: width as u32,
            height: height as u32,
            nv12: format == 2,
        }))
    }

    pub fn sample(&mut self) -> Result<()> {
        let mut data = include_bytes!("../tests/bars.h264").to_vec();
        let len = data.len();
        data.resize(len + 64, 0); // FFmpeg AV_INPUT_BUFFER_PADDING_SIZE
        ensure!(
            unsafe { rp_sample(self.handle.as_ptr(), data.as_mut_ptr(), len) },
            "无法解码测试帧"
        );
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Must precede the release of _callbacks, including on early returns.
        unsafe { rp_destroy(self.handle.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_console_reports_quit_and_joins() {
        use std::{
            io::{ErrorKind, Read, Write},
            net::TcpListener,
            time::{Duration, Instant},
        };
        // libchiaki uses a fixed port. Only use loopback and synthetic credentials.
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 9295)).unwrap();
        server.set_nonblocking(true).unwrap();
        let timeout = Duration::from_secs(3);
        let session = Session::new(Quality::Smooth, false).unwrap();
        let mut keys = Credentials::default();
        keys.registration[..8].copy_from_slice(b"12345678");
        assert!(unsafe {
            rp_connect(session.handle.as_ptr(), c"127.0.0.1".as_ptr(), &keys, 3, 60)
        });
        let start = Instant::now();
        let mut stream = loop {
            match server.accept() {
                Ok((stream, _)) => break stream,
                Err(e) if e.kind() == ErrorKind::WouldBlock && start.elapsed() < timeout => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("{e}"),
            }
        };
        stream.set_read_timeout(Some(timeout)).unwrap();
        let mut buf = [0; 1024];
        let mut n = 0;
        while !buf[..n].ends_with(b"\r\n\r\n") {
            let received = stream.read(&mut buf[n..]).unwrap();
            assert!(received > 0);
            n += received;
        }
        assert!(buf.starts_with(b"GET /sie/ps4/rp/sess/init "));
        stream.write_all(b"HTTP/1.1 503 Busy\r\nRP-Application-Reason: 80108b10\r\nContent-Length: 0\r\n\r\n").unwrap();
        let result = session.events.recv_timeout(timeout).unwrap();
        assert!(
            matches!(result, Event::Quit(Some(ref msg)) if msg.contains("already in use")),
            "{result:?}"
        );
    }

    #[test]
    fn decode_sample_and_opus() {
        let mut session = Session::new(Quality::Smooth, false).unwrap();
        let mut pixels = vec![0; 1280 * 720 * 3 / 2];
        assert!(session.frame(&mut pixels).unwrap().is_none());
        session.sample().unwrap();
        let frame = session.frame(&mut pixels).unwrap().unwrap();
        assert_eq!((frame.width, frame.height, frame.nv12), (1280, 720, false));
        assert!(pixels[0] > pixels[1279]);
        assert!(session.frame(&mut pixels).unwrap().is_none());
        let audio = session.audio.try_recv().unwrap();
        assert_eq!(
            (audio.samples.len(), audio.channels, audio.rate),
            (1920, 2, 48000)
        );
    }
    #[test]
    fn short_buffer_fails_safely() {
        let mut session = Session::new(Quality::Low, false).unwrap();
        session.sample().unwrap();
        assert!(session.frame(&mut [0; 16]).is_err());
    }
}
