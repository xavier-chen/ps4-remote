# Pair and play

[Project home](../README.md) · [简体中文](../README.zh-CN.md) · [Build instructions](../README.md#build-from-source)

This preview targets a PS4 running system software 8.00 or later and a Linux PC on the same IPv4 network. A wired console and a wired or stable 5 GHz PC connection are a good starting point.

## First connection

![The Simplified Chinese pairing screen with fields for console IP, PSN account ID and pairing code](pairing.png)

1. On the PS4, enable Remote Play under **Settings → Remote Play Connection Settings**. Check that the console is activated as your primary PS4 in Account Management.
2. Run `./target/release/ps4-remote`. Select **搜索主机** to find the console. If discovery fails, use the IPv4 address from **Settings → Network → View Connection Status**. Guest networks, VPNs and client isolation may block discovery on UDP port 987.
3. Enter your PSN **account ID** in decimal or Base64 form. The field accepts an eight-byte ID. Keep your PSN password out of the application. If you need help, select **如何获取 ID？** or run `./scripts/account-id.sh` from the checkout. This optional [upstream helper](https://github.com/chiaki-ng/chiaki-ng/blob/v1.10.1/scripts/psn-account-id.py) opens a browser-based sign-in flow. Keep the redirect URL and all terminal output private.
4. On the PS4, open **Remote Play Connection Settings → Add Device**. Enter the eight digits before the code expires, then select **配对主机**. The client keeps one profile. A successful new pairing replaces it.
5. Try 720p60 first. Click **开始游玩** to start. If prompted in the player title, enter your four-digit console login passcode on the keyboard. Backspace corrects an entry.
6. **F11** toggles full screen. **Esc** disconnects while the PS4 keeps running.

To wake the console, enable network access and network wake in the PS4 rest mode settings, then click **唤醒主机**. A fully powered-off console cannot receive the request. If its address changes, use **重新配对**.

## Playback and controls

Choose **优先硬解** to try VA-API. If video stays black, try **软件解码** for software decoding. Reduce the preset to 540p30 on a weak connection. The 1080p preset is intended for PS4 Pro.

Connect a USB or Bluetooth controller recognized by SDL2. The client supports sticks, triggers, common buttons, touchpad click and basic vibration. You can also play with the keyboard.

| Action | Keyboard |
| --- | --- |
| Left stick / right stick | W A S D / T F G H |
| Directional pad | Arrow keys |
| Cross / circle / square / triangle | J / K / U / I |
| L1 / R1 / L2 / R2 | Q / E / Z / X |
| L3 / R3 | C / V |
| Options / Share | Enter / Backspace |
| Touchpad click / PS | Space / Tab |

## Command line

Run these commands from the project root after building. The launcher and optional account helper expect the standard checkout layout. Run `./scripts/menu.sh` to install a per-user desktop shortcut. Run it again if you move the checkout.

| Command after `./target/release/ps4-remote` | What it does |
| --- | --- |
| No arguments | Open the desktop app. |
| `--check --software` | Decode H.264 color bars, render a frame and queue stereo audio locally. |
| `--check` | Check both software decoding and VA-API on the desktop. |
| `--discover` | Search the local network for a PS4. |
| `--play 2` | Use a saved pairing at 720p60. Add `--software` to force software decoding. |

Preset numbers 0, 1, 2 and 3 request 540p30, 720p30, 720p60 and 1080p60 respectively. A passing local check does not measure streaming latency or a sustained frame rate.

## Local data

The app saves the console IP address and pairing keys in plaintext at `$XDG_CONFIG_HOME/ps4-remote/console.json`, normally `~/.config/ps4-remote/console.json`. It creates the directory with mode 0700 and the profile with mode 0600. It does not store the pairing code, login passcode or account ID in that file.

Keep the profile private. To forget the console, close the app and remove that one profile. Exclude local addresses, console names, account details, codes and redirect URLs from bug reports.
