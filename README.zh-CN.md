# PS4 遥控游玩 · Linux

[**下载源码 · v0.1.0**](https://github.com/xavier-chen/ps4-remote/archive/refs/tags/v0.1.0.zip) · [版本说明](https://github.com/xavier-chen/ps4-remote/releases/tag/v0.1.0) · [English](README.md)

[从源码构建](#构建) · [使用说明](#第一次连接) · [参与贡献](CONTRIBUTING.md) · [开源许可](LICENSE)

在同一局域网内，用 Linux 电脑玩 PS4 游戏。主机运行游戏，电脑接收画面和立体声，并把手柄或键盘操作传回主机。客户端用 Rust 和 Slint 构建，底层串流采用 libchiaki。

[![观看 45 秒英文介绍](media/cover.png)](https://xavier-chen.github.io/ps4-remote/)

[在线播放](https://xavier-chen.github.io/ps4-remote/) · [下载 MP4](https://github.com/xavier-chen/ps4-remote/releases/download/v0.1.0/PS4-Remote-Play.mp4) · [英文字幕](media/PS4-Remote-Play.en.srt) · [实际界面](docs/pairing.png)

> **开发预览版 0.1.0** 已通过 Linux 编译、自动化测试和本机音视频自检。尚未用实体 PS4 验证配对、唤醒和持续游玩。应用界面为简体中文，视频中的英文界面与驾驶动画用于演示。

当前面向系统软件 8.00 及以上的 PS4，只保存一台主机的配对记录。请先按下方步骤构建，再运行 `./target/release/ps4-remote`。

## 构建

参考环境为 Ubuntu 26.04 x86-64。请先安装 [Rust 稳定版](https://rustup.rs/)。启动窗口使用 X11，在 Wayland 桌面需要 XWayland。账号查询工具需要终端和 python3-requests。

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

准备脚本会将指定版本的 chiaki-ng 和三个子模块下载到 `.deps/`。使用 `./scripts/check.sh` 检查代码格式、Clippy、单元测试、构建和无显示器环境下的软件解码。可选的 `./scripts/menu.sh` 会在应用菜单中添加「PS4 遥控游玩」。移动项目后需重新执行该脚本。

## 第一次连接

1. 将电脑和 PS4 接到同一局域网。建议主机接网线，电脑用网线或信号稳定的 5 GHz Wi-Fi。
2. 在 PS4「设置 → 遥控操作连接设置」启用遥控操作。在「设置 → 账号管理」中确认这台主机已认证为该账号的常用 PS4。不同系统语言的菜单名称略有差异。参见 [Sony 设置步骤](https://www.playstation.com/en-us/support/games/playstation-remote-play-on-pc-and-mac/)。
3. 打开客户端，点击「搜索主机」。没有响应时，在 PS4「设置 → 网络 → 查看连接状态」查找 IPv4 地址，手动填写。发现使用 UDP 987 广播。访客 Wi-Fi、无线客户端隔离、VPN 和防火墙都可能影响广播。
4. 输入当前 PS4 用户的 PSN Account ID，支持 8 字节数据的 Base64 表示和十进制数字 ID。昵称、邮箱和密码均不能用于此栏。点击「如何获取 ID？」可查看说明并手动打开 [chiaki-ng 上游辅助脚本](https://github.com/chiaki-ng/chiaki-ng/blob/v1.10.1/scripts/psn-account-id.py)，也可以在本目录运行 `./scripts/account-id.sh`。登录在浏览器中的 Sony 页面完成。仅将跳转网址交给本机辅助脚本，在终端末尾复制 AccountID。脚本可能在终端显示账号详情，请勿分享跳转网址、终端输出或截图。
5. 在 PS4「遥控操作连接设置 → 添加设备」获取 8 位配对码，输入后点击「配对主机」。超过有效期请重新获取。成功后选择画质，点击「开始游玩」。
6. 如果主机还要求用户登录码，串流窗口标题会提示输入 4 位数字。用电脑键盘输入，退格可修改，输入 4 位后自动提交。按 Esc 随时断开，主机继续运行。

从待机唤醒需要先在 PS4 省电设置中启用待机联网和允许从网络开机。完全关机时无法唤醒。主机 IP 变化后可以通过「重新配对」更新记录。配对完成前，原记录保持有效。

## 画质与输入

默认 720p、60 fps，优先使用 VA-API。初始化失败时回退到软件解码。遇到黑屏可手动切换「软件解码」。普通 PS4 和 Slim 建议 720p，Pro 可以尝试 1080p。帧率选项指定请求上限。网络不稳定时可降到 540p、30 fps。

支持 SDL2 识别的手柄。用 USB 或蓝牙将手柄连接到运行客户端的电脑。支持摇杆、扳机、常用按钮、触摸板按下和基础振动。尚未实现触摸轨迹、体感及麦克风。

| 操作 | 键盘 |
| --- | --- |
| 左摇杆 / 右摇杆 | W A S D / T F G H |
| 十字键 | 方向键 |
| 叉、圆、方块、三角 | J、K、U、I |
| L1、R1 / L2、R2 / L3、R3 | Q、E / Z、X / C、V |
| OPTIONS / SHARE | Enter / Backspace |
| 触摸板按下 / PS | 空格 / Tab |
| 全屏 / 断开 | F11 / Esc |

## 验证与限制

```bash
./target/release/ps4-remote --check
./target/release/ps4-remote --check --software
./target/release/ps4-remote --discover
./target/release/ps4-remote --play 2
```

自检会在隐藏的 SDL 窗口中解码并渲染一帧 720p H.264 色条，将 Opus 静音帧解为 48 kHz 双声道并送入音频队列。测试样本可用 `scripts/fixture.sh` 和 FFmpeg 重新生成。自检不连接 PS4，也不能衡量真实网络延迟、持续帧率或扬声器音量。

`--play` 使用已保存的记录。预设 0、1、2、3 依次表示 540p30、720p30、720p60、1080p60，可加 `--software`。当前仅支持局域网 IPv4 直连。需要通过 PSN 从外网连接时，可使用 [chiaki-ng](https://chiaki-ng.github.io/chiaki-ng/setup/configuration/)。

配对密钥与 IP 保存在 `$XDG_CONFIG_HOME/ps4-remote/console.json`，默认路径为 `~/.config/ps4-remote/console.json`。目录创建权限为 0700，文件为 0600。密钥以明文保存在本机，请勿分享。客户端不将配对码、登录码或账号 ID 写入配置文件。删除这份配置可以让本机忘记主机。

## 实现与许可

- Rust 负责 Slint 界面、UDP 发现、配对流程、配置文件、会话管理、SDL 视频渲染、音频队列、手柄和键盘。串流窗口以独立进程运行，避免两个界面的事件循环冲突。
- `native/bridge.c` 对接 [chiaki-ng v1.10.1](https://github.com/chiaki-ng/chiaki-ng/releases/tag/v1.10.1) 的 libchiaki，固定提交为 `f30da0aaeb96fc0026cc03683153f682352e7d7c`。配对协议、控制信道、媒体传输和纠错沿用上游实现。FFmpeg 与 Opus 承担解码。Rust 端持有回调上下文，退出时等待上游线程停止并释放解码器。
- 采用上游的 AGPL-3.0 与 OpenSSL 附加许可，详见 [LICENSE](LICENSE)。感谢 Chiaki、chiaki-ng 及其依赖项目的贡献者。

本项目由社区独立开发，与索尼互动娱乐没有隶属或代言关系。
