use crate::session::Input;
use sdl2::{
    controller::{Axis, Button, GameController},
    keyboard::{KeyboardState, Scancode as Key},
};

// Index is the bit number in ChiakiControllerButton.
const MAP: [(Button, Key); 16] = [
    (Button::A, Key::J),
    (Button::B, Key::K),
    (Button::X, Key::U),
    (Button::Y, Key::I),
    (Button::DPadLeft, Key::Left),
    (Button::DPadRight, Key::Right),
    (Button::DPadUp, Key::Up),
    (Button::DPadDown, Key::Down),
    (Button::LeftShoulder, Key::Q),
    (Button::RightShoulder, Key::E),
    (Button::LeftStick, Key::C),
    (Button::RightStick, Key::V),
    (Button::Start, Key::Return),
    (Button::Back, Key::Backspace),
    (Button::Touchpad, Key::Space),
    (Button::Guide, Key::Tab),
];

fn buttons(pressed: impl Fn(Button, Key) -> bool) -> u32 {
    MAP.iter()
        .enumerate()
        .fold(0, |acc, (bit, &(button, key))| {
            acc | ((pressed(button, key) as u32) << bit)
        })
}

fn axis(raw: i16, negative: bool, positive: bool) -> i16 {
    match (negative, positive) {
        (true, false) => i16::MIN,
        (false, true) => i16::MAX,
        (true, true) => 0,
        _ if raw.unsigned_abs() < 3000 => 0,
        _ => raw,
    }
}

fn trigger(value: i16, key: bool) -> u8 {
    if key {
        255
    } else {
        (value.max(0) as u16 >> 7) as u8
    }
}

pub fn read(keyboard: KeyboardState<'_>, pad: Option<&GameController>) -> Input {
    let down = |key| keyboard.is_scancode_pressed(key);
    let analog = |axis| pad.map_or(0, |p| p.axis(axis));
    Input {
        buttons: buttons(|button, key| down(key) || pad.is_some_and(|p| p.button(button))),
        axes: [
            axis(analog(Axis::LeftX), down(Key::A), down(Key::D)),
            axis(analog(Axis::LeftY), down(Key::W), down(Key::S)),
            axis(analog(Axis::RightX), down(Key::F), down(Key::H)),
            axis(analog(Axis::RightY), down(Key::T), down(Key::G)),
        ],
        l2: trigger(analog(Axis::TriggerLeft), down(Key::Z)),
        r2: trigger(analog(Axis::TriggerRight), down(Key::X)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn virtual_sdl_controller() {
        use sdl2::sys;
        let sdl = sdl2::init().unwrap();
        let pads = sdl.game_controller().unwrap();
        let pump = sdl.event_pump().unwrap();
        // This device is local to the test process and never sends OS input.
        let index = unsafe {
            sys::SDL_JoystickAttachVirtual(
                sys::SDL_JoystickType::SDL_JOYSTICK_TYPE_GAMECONTROLLER,
                6,
                21,
                0,
            )
        };
        assert!(index >= 0);
        let pad = pads.open(index as u32).unwrap();
        // The controller keeps the joystick alive for these calls.
        unsafe {
            let joystick = sys::SDL_JoystickFromInstanceID(pad.instance_id() as i32);
            assert!(!joystick.is_null());
            assert_eq!(sys::SDL_JoystickSetVirtualAxis(joystick, 0, 16000), 0);
            assert_eq!(sys::SDL_JoystickSetVirtualAxis(joystick, 5, i16::MAX), 0);
            assert_eq!(sys::SDL_JoystickSetVirtualButton(joystick, 0, 1), 0);
        }
        pads.update();
        let state = read(pump.keyboard_state(), Some(&pad));
        drop(pad);
        assert_eq!(unsafe { sys::SDL_JoystickDetachVirtual(index) }, 0);
        assert_eq!(state.axes[0], 16000);
        assert_eq!(state.r2, 255);
        assert_eq!(state.buttons, 1);
    }
    #[test]
    fn maps_chords() {
        assert_eq!(
            buttons(|b, k| b == Button::A || k == Key::Up || b == Button::Start),
            1 | 64 | 4096
        );
        assert_eq!(buttons(|_, _| true), 0xffff);
        assert_eq!(buttons(|_, k| k == Key::Tab), 1 << 15);
    }
    #[test]
    fn axis_and_triggers() {
        assert_eq!(axis(i16::MIN, false, false), i16::MIN);
        assert_eq!(axis(-1300, false, false), 0);
        assert_eq!(axis(0, false, true), i16::MAX);
        assert_eq!(axis(19000, true, true), 0);
        assert_eq!(trigger(-200, false), 0);
        assert_eq!(trigger(i16::MAX, false), 255);
        assert_eq!(trigger(0, true), 255);
    }
}
