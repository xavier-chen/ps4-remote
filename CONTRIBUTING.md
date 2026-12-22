# Contributing to PS4 Remote

Start with the [build instructions](README.md#build-from-source). The project accepts issue reports and patches in English or Chinese.

## Reproduce the local checks

Install the Rust formatting and lint components if needed. From the root of a fresh checkout, run the following commands.

```bash
rustup component add rustfmt clippy
./scripts/prepare.sh
./scripts/check.sh
```

The script checks formatting, treats Clippy warnings as errors, runs the release tests and builds the desktop client. It then uses SDL dummy video and audio drivers to check software playback without a console. The tests cover discovery over loopback, profile permissions, input mapping, decoder buffers, audio and session shutdown. Allow local sockets when running the suite.

For VA-API, run `./target/release/ps4-remote --check` from your desktop session. The test uses a synthetic H.264 frame and silent Opus audio. Regenerate the frame with `./scripts/fixture.sh` only when working on the fixture. This requires FFmpeg with the libx264 encoder.

## Report a result

When reporting a bug, include the commit, Linux distribution, desktop session, GPU, decoder mode, console model, requested preset and steps to reproduce. Describe the expected and observed behavior. For actual hardware tests, identify which stages worked, from discovery and pairing through video, stereo sound, input and disconnect.

**Keep account data private.** Remove console names, IP addresses, account IDs, authorization URLs, pairing codes and login codes. Never attach `console.json` or raw account-helper output.

## Submit a change

Keep each pull request focused. Describe the affected workflow and include the checks you ran. Add a regression test for a behavior change where practical. For UI changes, use screenshots with blank fields or synthetic data. For changes to the C bridge, document ownership, callback lifetime and the order in which native threads stop.
