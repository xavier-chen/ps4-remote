use crate::{
    discovery,
    profile::{self, Profile},
    session,
};
use anyhow::{Context, Result, bail, ensure};
use slint::{ComponentHandle, SharedString};
use std::{env, net::Ipv4Addr, process::Command, thread};

slint::slint! {
    #[edition = "1.19"]
    export { Lobby } from "ui/main.slint";
}

enum Update {
    Message(String),
    Found(Ipv4Addr, String),
    Saved(Ipv4Addr),
}

fn status(ui: &Lobby, error: bool, msg: impl Into<SharedString>) {
    ui.set_error(error);
    ui.set_message(msg.into());
}

fn set_paired(ui: &Lobby, ip: Ipv4Addr) {
    ui.set_paired(true);
    ui.set_replace(false);
    ui.set_ip(ip.to_string().into());
    ui.set_account("".into());
    ui.set_pin("".into());
}

fn background(ui: &Lobby, working: &str, job: impl FnOnce() -> Result<Update> + Send + 'static) {
    ui.set_busy(true);
    status(ui, false, working);
    let weak = ui.as_weak();
    thread::spawn(move || {
        let result = job();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_busy(false);
            match result {
                Ok(Update::Message(s)) => status(&ui, false, s),
                Ok(Update::Found(ip, msg)) => {
                    ui.set_ip(ip.to_string().into());
                    status(&ui, false, msg);
                }
                Ok(Update::Saved(ip)) => {
                    set_paired(&ui, ip);
                    status(&ui, false, "配对成功，已在本机保存连接信息。");
                }
                Err(e) => status(&ui, true, e.to_string()),
            }
        });
    });
}

fn stored() -> Result<Profile> {
    Profile::load(&Profile::path()?)?.context("未找到配对记录，请重新配对")
}

fn search(previous: &str) -> Result<Update> {
    let hosts = discovery::discover()?;
    ensure!(
        !hosts.is_empty(),
        "未收到 PS4 响应。请检查主机和网络，或手动输入 IP。"
    );
    let index = hosts
        .iter()
        .position(|h| h.ip.to_string() == previous)
        .map_or(0, |i| (i + 1) % hosts.len());
    let host = &hosts[index];
    let state = if host.standby {
        "待机，请先开机"
    } else {
        "在线"
    };
    let note = if hosts.len() > 1 {
        "，再次搜索可切换"
    } else {
        ""
    };
    Ok(Update::Found(
        host.ip,
        format!("{} · {state}{note}", host.name),
    ))
}

fn helper() -> Result<()> {
    let path = env::current_exe()?
        .parent()
        .context("程序路径无效")?
        .join("../../scripts/account-id.sh")
        .canonicalize()
        .context("未找到工具，请参阅 README 中的账号说明")?;
    let mut terminal = if std::path::Path::new("/usr/bin/ptyxis").exists() {
        let mut cmd = Command::new("/usr/bin/ptyxis");
        cmd.args(["--new-window", "--"]);
        cmd
    } else {
        let mut cmd = Command::new("x-terminal-emulator");
        cmd.arg("-e");
        cmd
    };
    let mut child = terminal
        .arg(path)
        .spawn()
        .context("无法打开终端，可手动执行 scripts/account-id.sh")?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn player(test: bool, quality: i32, software: bool) -> Result<Update> {
    // SDL and Slint each own the main thread of their process. Credentials never
    // appear on the command line. The player reads the private profile itself.
    let mut child = Command::new(env::current_exe()?);
    if test {
        child.arg("--check");
    } else {
        child.arg("--play").arg(quality.to_string());
    }
    if software {
        child.arg("--software");
    }
    let output = child.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = stderr
            .lines()
            .rev()
            .find_map(|s| s.strip_prefix("Error: "))
            .unwrap_or("播放进程退出，请查看终端诊断");
        bail!("{}", message.chars().take(54).collect::<String>());
    }
    Ok(Update::Message(if !test {
        "已断开连接。".into()
    } else if software {
        "软件解码及双声道音频测试通过。".into()
    } else {
        "720p 硬件解码、软件解码及双声道音频测试通过。".into()
    }))
}

fn command(ui: &Lobby, action: &str) -> Result<()> {
    if ui.get_busy() {
        return Ok(());
    }
    match action {
        "search" => {
            let previous = ui.get_ip().to_string();
            background(ui, "正在局域网内搜索 PS4…", move || {
                search(&previous)
            });
        }
        "pair" => {
            let ip = profile::address(&ui.get_ip())?;
            let account = profile::account_id(&ui.get_account())?;
            let pin = profile::pair_pin(&ui.get_pin())?;
            ui.set_pin("".into());
            background(ui, "正在与主机配对…", move || {
                session::register(ip, account, pin)?.save(&Profile::path()?)?;
                Ok(Update::Saved(ip))
            });
        }
        "replace" => {
            ui.set_replace(true);
            status(ui, false, "新配对成功后将替换原有记录。");
        }
        "cancel" => {
            set_paired(ui, stored()?.ip);
            status(ui, false, "");
        }
        "wake" => background(ui, "正在发送唤醒请求…", || {
            session::wake(&stored()?)?;
            Ok(Update::Message(
                "已发送唤醒请求，请等主机启动后再连接。".into(),
            ))
        }),
        "helper" => helper()?,
        "play" | "check" => {
            ui.set_page(0);
            let test = action == "check";
            let (quality, software) = (ui.get_quality(), ui.get_software());
            background(
                ui,
                if test {
                    "正在测试播放设备…"
                } else {
                    "串流窗口已启动，按 Esc 断开。"
                },
                move || player(test, quality, software),
            );
        }
        _ => bail!("未知操作"),
    }
    Ok(())
}

pub fn open() -> Result<()> {
    let ui = Lobby::new()?;
    match Profile::load(&Profile::path()?) {
        Ok(Some(p)) => set_paired(&ui, p.ip),
        Ok(None) => {}
        Err(e) => status(&ui, true, e.to_string()),
    }
    let weak = ui.as_weak();
    ui.on_command(move |s| {
        if let Some(ui) = weak.upgrade()
            && let Err(e) = command(&ui, &s)
        {
            ui.set_page(0);
            status(&ui, true, e.to_string());
        }
    });
    ui.run()?;
    Ok(())
}
