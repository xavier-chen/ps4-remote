# PS4 Remote for Linux

**An open-source Rust client for playing PS4 games on your Linux desktop over a local network.**

[**Download source · v0.1.0**](https://github.com/xavier-chen/ps4-remote/archive/refs/tags/v0.1.0.zip) · [Release notes](https://github.com/xavier-chen/ps4-remote/releases/tag/v0.1.0) · [简体中文](README.zh-CN.md)

[Build from source](#build-from-source) · [Pair your PS4](docs/guide.md) · [Contribute](CONTRIBUTING.md) · [License](LICENSE)

[![PS4 Remote for Linux. Watch the 45-second product tour.](media/cover.png)](https://xavier-chen.github.io/ps4-remote/)

**[Watch the 45-second tour](https://xavier-chen.github.io/ps4-remote/)** · [Download MP4](https://github.com/xavier-chen/ps4-remote/releases/download/v0.1.0/PS4-Remote-Play.mp4) · [English captions](media/PS4-Remote-Play.en.srt) · [Cover](media/cover.png)

Your PS4 runs the game. The client displays the video, plays stereo audio and sends your input back to the console. You can keep playing on a laptop while someone else uses the TV.

> **Developer preview · 0.1.0**
> The Linux build, local decoding and automated tests have passed. Pairing, wake-up and sustained gameplay on a physical PS4 still need verification. The desktop UI is in Simplified Chinese. The English tour uses illustrative screens and original animation.

## What you can try

| Feature | Implementation |
| --- | --- |
| Connect | Discover a PS4 over local IPv4, enter its address manually, pair one console and request wake from rest mode. |
| Video | H.264 with VA-API or software decoding. Choose 540p30, 720p30, 720p60 or 1080p60 for PS4 Pro. |
| Sound | Decode Opus to stereo audio and play it through SDL2. |
| Input | Use an SDL2 controller over USB or Bluetooth, or use the keyboard. Press F11 for full screen and Esc to disconnect. |

Stream presets are requests. Actual frame rate and picture quality depend on the console, network and PC. Internet relay, PS5, motion controls, touch gestures and microphone input are outside this preview.

## Build from source

The reference environment is Ubuntu 26.04 on x86-64 with stable Rust. The Slint window uses X11 or XWayland. Install a [Rust toolchain](https://rustup.rs/) and the native dependencies.

```bash
sudo apt install build-essential git pkg-config libfontconfig1-dev libxkbcommon-dev \
    python3 python3-protobuf python3-requests protobuf-compiler libssl-dev \
    libcurl4-openssl-dev libjson-c-dev libminiupnpc-dev libevent-dev \
    libavcodec-dev libavutil-dev libopus-dev libsdl2-dev fonts-noto-cjk
git clone https://github.com/xavier-chen/ps4-remote.git
cd ps4-remote
./scripts/prepare.sh
cargo build --release --locked
./target/release/ps4-remote --check --software
./target/release/ps4-remote
```

The preparation script fetches [chiaki-ng v1.10.1](https://github.com/chiaki-ng/chiaki-ng/tree/f30da0aaeb96fc0026cc03683153f682352e7d7c) and three pinned submodules into `.deps/`. Cargo builds the native code alongside the Rust client. No PS4 is needed for the self-test.

[Set up Remote Play and pair your console →](docs/guide.md) · [View the actual pairing window](docs/pairing.png)

## How it works

| Component | Responsibility |
| --- | --- |
| [Slint UI](ui/main.slint) and [launcher](src/lobby.rs) | Set up the console, select quality and launch playback in a separate process. |
| [Discovery](src/discovery.rs) and [profile](src/profile.rs) | Find local consoles, validate pairing input and store one local profile. |
| [Session](src/session.rs) and [C bridge](native/bridge.c) | Manage native callbacks and connect Rust to libchiaki for registration, transport and error correction. |
| [Player](src/player.rs) and [input](src/input.rs) | Render video, queue audio and map gamepad or keyboard events. |

The profile contains pairing keys in plaintext. Keep `console.json` private. See the [storage notes](docs/guide.md#local-data) before sharing diagnostics.

## Development

Run `./scripts/check.sh` for formatting, Clippy, tests, a release build and a headless audio/video check. The [contribution guide](CONTRIBUTING.md) describes how to test a change or report a hardware result.

## Credits and license

This project builds on [Chiaki and chiaki-ng](https://github.com/chiaki-ng/chiaki-ng), Slint, SDL2, FFmpeg and Opus. The client is distributed under the [GNU AGPL v3 with the OpenSSL additional permission](LICENSE).

Independent project. No affiliation with or endorsement by Sony Interactive Entertainment.
