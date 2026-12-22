use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::ErrorKind,
    net::Ipv4Addr,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct Credentials {
    pub registration: [u8; 16],
    pub morning: [u8; 16],
}

#[derive(Serialize, Deserialize)]
pub struct Profile {
    pub ip: Ipv4Addr,
    pub keys: Credentials,
}

impl Profile {
    pub fn path() -> Result<PathBuf> {
        let base = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .context("未找到用户配置目录")?;
        Ok(base.join("ps4-remote").join("console.json"))
    }

    pub fn load(path: &Path) -> Result<Option<Self>> {
        let file = match fs::File::open(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && meta.mode() & 0o077 == 0,
            "配对文件权限过宽，请设为 600"
        );
        Ok(Some(
            serde_json::from_reader(file).context("无法读取配对信息")?,
        ))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let dir = path.parent().context("无法确定配置目录")?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let mut tmp = NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut tmp, self)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    }
}

pub fn address(text: &str) -> Result<Ipv4Addr> {
    let ip: Ipv4Addr = text
        .trim()
        .parse()
        .context("请填写 PS4 的局域网 IPv4 地址")?;
    ensure!(
        ip.is_private() || ip.is_link_local(),
        "请使用 PS4 的局域网地址"
    );
    Ok(ip)
}

pub fn account_id(text: &str) -> Result<[u8; 8]> {
    let text = text.trim();
    if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
        let id = text.parse::<u64>().context("账号数字超出范围")?;
        ensure!(id != 0, "账号 ID 不能为 0");
        return Ok(id.to_le_bytes());
    }
    let Ok(bytes) = STANDARD.decode(text) else {
        bail!("请使用 Base64 或十进制账号 ID，不能使用 PSN 昵称");
    };
    ensure!(
        bytes.len() == 8 && bytes.iter().any(|b| *b != 0),
        "账号 ID 应为 8 字节的 Base64 编码"
    );
    Ok(bytes.try_into().unwrap())
}

pub fn pair_pin(text: &str) -> Result<u32> {
    let pin = text.trim().replace(' ', "");
    ensure!(
        pin.len() == 8 && pin.bytes().all(|b| b.is_ascii_digit()),
        "请输入 PS4 上显示的 8 位配对码"
    );
    Ok(pin.parse()?)
}

#[derive(Clone, Copy, Debug)]
pub enum Quality {
    Low,
    Standard,
    Smooth,
    Pro,
}

impl Quality {
    pub fn from_index(index: i32) -> Result<Self> {
        Ok(match index {
            0 => Self::Low,
            1 => Self::Standard,
            2 => Self::Smooth,
            3 => Self::Pro,
            _ => bail!("无效的画质选项"),
        })
    }
    // Stable resolution preset numbers in chiaki/session.h.
    pub fn preset(self) -> (i32, i32) {
        match self {
            Self::Low => (2, 30),
            Self::Standard => (3, 30),
            Self::Smooth => (3, 60),
            Self::Pro => (4, 60),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_credentials() {
        assert_eq!(
            account_id("AQIDBAUGBwg=").unwrap(),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert_eq!(account_id("1").unwrap(), [1, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(pair_pin("0012 3456").unwrap(), 123456);
        for s in ["", "0123456", "123456789", "-1234567", "１２３４５６７８"] {
            assert!(pair_pin(s).is_err());
        }
        for s in ["", "PSN name", "AAAA", "0", "AAAAAAAAAAA="] {
            assert!(account_id(s).is_err());
        }
    }
    #[test]
    fn only_lan_addresses() {
        for ip in [
            "8.8.8.8",
            "example.com",
            "127.0.0.1",
            "255.255.255.255",
            "0.0.0.0",
        ] {
            assert!(address(ip).is_err());
        }
        assert!(address(" 192.168.31.40 ").is_ok());
    }
    #[test]
    fn private_atomic_profile() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("app/console.json");
        assert!(Profile::load(&file).unwrap().is_none());
        let mut p = Profile {
            ip: Ipv4Addr::LOCALHOST,
            keys: Credentials::default(),
        };
        p.save(&file).unwrap();
        p.keys.morning[0] = 42;
        p.save(&file).unwrap();
        assert_eq!(Profile::load(&file).unwrap().unwrap().keys.morning[0], 42);
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        assert_eq!(
            fs::metadata(file.parent().unwrap()).unwrap().mode() & 0o777,
            0o700
        );
        let data = fs::read_to_string(&file).unwrap();
        assert!(!data.contains("pin") && !data.contains("account"));
    }
}
