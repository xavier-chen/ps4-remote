use crate::{
    input,
    profile::{Profile, Quality},
    session::{Event as Notice, Frame, Input, Session, Sound},
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use sdl2::{
    AudioSubsystem, GameControllerSubsystem,
    audio::{AudioQueue, AudioSpecDesired},
    controller::GameController,
    event::{Event, WindowEvent},
    keyboard::Keycode,
    pixels::{Color, PixelFormatEnum},
    render::{Texture, TextureCreator, WindowCanvas},
    video::{FullscreenType, WindowContext},
};
use std::time::{Duration, Instant};

struct Video<'a> {
    creator: &'a TextureCreator<WindowContext>,
    current: Option<(Frame, Texture<'a>)>,
    pixels: Vec<u8>,
}

impl<'a> Video<'a> {
    fn new(creator: &'a TextureCreator<WindowContext>) -> Self {
        Self {
            creator,
            current: None,
            pixels: vec![0; 1920 * 1080 * 3 / 2],
        }
    }

    fn render(
        &mut self,
        session: &Session,
        canvas: &mut WindowCanvas,
        blocked: bool,
    ) -> Result<Option<Frame>> {
        let Some(frame) = session.frame(&mut self.pixels)? else {
            return Ok(None);
        };
        if blocked {
            return Ok(None);
        }
        if self.current.as_ref().map(|entry| entry.0) != Some(frame) {
            let format = if frame.nv12 {
                PixelFormatEnum::NV12
            } else {
                PixelFormatEnum::IYUV
            };
            let tex = self
                .creator
                .create_texture_streaming(format, frame.width, frame.height)?;
            canvas.set_logical_size(frame.width, frame.height)?;
            self.current = Some((frame, tex));
        }
        let tex = &mut self.current.as_mut().unwrap().1;
        tex.update(None, &self.pixels, frame.width as usize)?;
        canvas.clear();
        canvas.copy(tex, None, None).map_err(|e| anyhow!(e))?;
        canvas.present();
        Ok(Some(frame))
    }
}

#[derive(Default)]
struct Audio {
    queue: Option<AudioQueue<i16>>,
    disabled: bool,
}

impl Audio {
    fn push(&mut self, system: &AudioSubsystem, sound: Sound) -> Result<()> {
        let Sound {
            samples,
            channels,
            rate,
        } = sound;
        if self
            .queue
            .as_ref()
            .is_none_or(|q| q.spec().channels != channels || q.spec().freq != rate)
        {
            let spec = AudioSpecDesired {
                freq: Some(rate),
                channels: Some(channels),
                samples: Some(512),
            };
            let device = system.open_queue(None, &spec).map_err(|e| anyhow!(e))?;
            device.resume();
            self.queue = Some(device);
        }
        let queue = self.queue.as_ref().unwrap();
        // Drop stale audio once the queued PCM exceeds 80 ms.
        if queue.size() > rate as u32 * channels as u32 * 2 * 80 / 1000 {
            queue.clear();
        }
        queue.queue_audio(&samples).map_err(|e| anyhow!(e))
    }
}

fn controller(system: &GameControllerSubsystem) -> Option<GameController> {
    (0..system.num_joysticks().ok()?).find_map(|i| system.open(i).ok())
}

fn digit(key: Keycode) -> Option<u8> {
    const KEYS: [(Keycode, Keycode); 10] = [
        (Keycode::NUM_0, Keycode::KP_0),
        (Keycode::NUM_1, Keycode::KP_1),
        (Keycode::NUM_2, Keycode::KP_2),
        (Keycode::NUM_3, Keycode::KP_3),
        (Keycode::NUM_4, Keycode::KP_4),
        (Keycode::NUM_5, Keycode::KP_5),
        (Keycode::NUM_6, Keycode::KP_6),
        (Keycode::NUM_7, Keycode::KP_7),
        (Keycode::NUM_8, Keycode::KP_8),
        (Keycode::NUM_9, Keycode::KP_9),
    ];
    KEYS.iter()
        .position(|&(a, b)| key == a || key == b)
        .map(|n| b'0' + n as u8)
}

fn check_decoder(
    hardware: bool,
    canvas: &mut WindowCanvas,
    video: &mut Video<'_>,
    audio: &AudioSubsystem,
) -> Result<()> {
    let mut session = Session::new(Quality::Smooth, hardware)?;
    let mut sound = Audio::default();
    session.sample()?;
    let frame = video
        .render(&session, canvas, false)?
        .context("没有解码出测试画面")?;
    ensure!(
        (frame.width, frame.height) == (1280, 720) && video.pixels[0] > video.pixels[1279],
        "测试图像异常"
    );
    let pcm = session.audio.recv_timeout(Duration::from_secs(1))?;
    ensure!(
        pcm.samples.len() == 1920 && pcm.rate == 48000 && pcm.channels == 2,
        "音频格式异常"
    );
    sound.push(audio, pcm)?;
    println!(
        "H.264 1280×720 {} → SDL {}，Opus 48 kHz 双声道通过",
        if hardware && frame.nv12 {
            "VA-API"
        } else {
            "软件解码"
        },
        canvas.info().name
    );
    if hardware {
        ensure!(frame.nv12, "显卡未输出 NV12，已回退到软件解码");
    }
    Ok(())
}

pub fn run(profile: Option<&Profile>, quality: Quality, software: bool) -> Result<()> {
    let sdl = sdl2::init().map_err(|e| anyhow!(e))?;
    let display = sdl.video().map_err(|e| anyhow!(e))?;
    let mut builder = display.window("PS4  ·  正在连接主机…    Esc 断开", 1280, 720);
    builder.position_centered().resizable().allow_highdpi();
    if profile.is_none() {
        builder.hidden();
    }
    let mut canvas = builder.build()?.into_canvas().build()?;
    canvas.set_draw_color(Color::RGB(8, 13, 24));
    canvas.clear();
    canvas.present();
    let creator = canvas.texture_creator();
    let mut video = Video::new(&creator);
    let sound = sdl.audio();
    let pads = sdl.game_controller().ok();
    let mut pad = pads.as_ref().and_then(controller);
    let Some(profile) = profile else {
        let audio = sound.map_err(|e| anyhow!(e))?;
        println!(
            "SDL {}，手柄 {}",
            display.current_video_driver(),
            if pad.is_some() {
                "已连接"
            } else {
                "未检测到"
            }
        );
        check_decoder(false, &mut canvas, &mut video, &audio)?;
        if !software {
            check_decoder(true, &mut canvas, &mut video, &audio)?;
        }
        return Ok(());
    };

    let mut session = if software {
        Session::new(quality, false)?
    } else {
        Session::new(quality, true).or_else(|_| Session::new(quality, false))?
    };
    session.connect(profile)?;
    let mut events = sdl.event_pump().map_err(|e| anyhow!(e))?;
    let mut audio = Audio::default();
    let mut last_input = Input::default();
    let mut login: Option<Vec<u8>> = None;
    let mut blocked = false;
    let mut focused = true;
    let mut frames = 0;
    let mut interval = Instant::now();
    let mut last_video = interval;
    loop {
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::ESCAPE),
                    ..
                } => return Ok(()),
                Event::KeyDown {
                    keycode: Some(Keycode::F11),
                    repeat: false,
                    ..
                } => {
                    let mode = if canvas.window().fullscreen_state() == FullscreenType::Off {
                        FullscreenType::Desktop
                    } else {
                        FullscreenType::Off
                    };
                    canvas
                        .window_mut()
                        .set_fullscreen(mode)
                        .map_err(|e| anyhow!(e))?;
                }
                Event::KeyDown {
                    keycode: Some(key),
                    repeat: false,
                    ..
                } if login.is_some() => {
                    let digits = login.as_mut().unwrap();
                    if key == Keycode::BACKSPACE {
                        digits.pop();
                    }
                    if let Some(d) = digit(key) {
                        digits.push(d);
                    }
                    if digits.len() == 4 {
                        session.login(digits[..].try_into()?);
                        login = None;
                        canvas.window_mut().set_title("PS4  ·  正在登录…")?;
                    } else {
                        canvas.window_mut().set_title(&format!(
                            "PS4  ·  输入 4 位主机登录码    {}",
                            "●".repeat(digits.len())
                        ))?;
                    }
                }
                Event::Window {
                    win_event: WindowEvent::FocusLost,
                    ..
                } => focused = false,
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                } => focused = true,
                Event::ControllerDeviceAdded { .. } | Event::ControllerDeviceRemoved { .. }
                    if pad.as_ref().is_none_or(|p| !p.attached()) =>
                {
                    pad = pads.as_ref().and_then(controller);
                }
                _ => {}
            }
        }
        for event in session.events.try_iter() {
            match event {
                Notice::Quit(None) => return Ok(()),
                Notice::Quit(Some(error)) => bail!("串流中断，{error}"),
                Notice::Connected => {
                    last_video = Instant::now();
                    canvas.window_mut().set_title("PS4  ·  已连接，等待画面…")?;
                }
                Notice::Login(retry) => {
                    login = Some(Vec::with_capacity(4));
                    canvas.window_mut().set_title(if retry {
                        "PS4  ·  登录码错误，请重新输入 4 位数字"
                    } else {
                        "PS4  ·  请用键盘输入 4 位主机登录码"
                    })?;
                }
                Notice::Rumble(left, right) => {
                    if let Some(p) = pad.as_mut() {
                        let _ = p.set_rumble(left as u16 * 257, right as u16 * 257, 180);
                    }
                }
                Notice::Blocked(value) => {
                    blocked = value;
                    last_video = Instant::now();
                    if blocked {
                        canvas.clear();
                        canvas.present();
                        canvas
                            .window_mut()
                            .set_title("PS4  ·  当前内容禁止远程显示")?;
                    }
                }
            }
        }
        let input = if focused && login.is_none() {
            input::read(events.keyboard_state(), pad.as_ref())
        } else {
            Input::default()
        };
        if input != last_input {
            session.input(input);
            last_input = input;
        }
        for packet in session.audio.try_iter() {
            if let Ok(ref system) = sound
                && !audio.disabled
                && let Err(e) = audio.push(system, packet)
            {
                eprintln!("音频输出失败，{e}");
                audio.disabled = true;
            }
        }
        if let Some(frame) = video.render(&session, &mut canvas, blocked)? {
            frames += 1;
            last_video = Instant::now();
            if interval.elapsed() >= Duration::from_secs(1) && login.is_none() {
                canvas.window_mut().set_title(&format!(
                    "PS4    {}p   {:.0} fps    {}{}    ·    F11 全屏    Esc 断开",
                    frame.height,
                    frames as f64 / interval.elapsed().as_secs_f64(),
                    if frame.nv12 { "VA-API" } else { "H.264" },
                    if audio.disabled || sound.is_err() {
                        "    静音"
                    } else {
                        ""
                    }
                ))?;
                interval = Instant::now();
                frames = 0;
            }
        } else {
            if login.is_some() {
                last_video = Instant::now();
            }
            ensure!(
                blocked || last_video.elapsed() < Duration::from_secs(25),
                "25 秒未收到画面，请检查主机状态或尝试软件解码"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
