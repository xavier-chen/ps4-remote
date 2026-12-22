mod discovery;
mod input;
mod lobby;
mod player;
mod profile;
mod session;
use anyhow::{Context, Result, bail};
use profile::{Profile, Quality};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let software = args.iter().any(|s| s == "--software");
    match args.first().map(String::as_str) {
        Some("--check") => player::run(None, Quality::Smooth, software),
        Some("--discover") => {
            let found = discovery::discover()?;
            if found.is_empty() {
                println!("没有收到 PS4 响应，可在界面中手动填写 IP。");
            }
            for h in found {
                println!(
                    "{}   {}   {}",
                    h.ip,
                    h.name,
                    if h.standby { "待机" } else { "在线" }
                );
            }
            Ok(())
        }
        Some("--play") => {
            let p = Profile::load(&Profile::path()?)?.context("请先在客户端配对 PS4")?;
            let index = args
                .get(1)
                .filter(|s| *s != "--software")
                .map(|s| s.parse())
                .transpose()?
                .unwrap_or(2);
            player::run(Some(&p), Quality::from_index(index)?, software)
        }
        None => lobby::open(),
        _ => bail!("ps4-remote [--discover | --check | --play [0-3]] [--software]"),
    }
}
