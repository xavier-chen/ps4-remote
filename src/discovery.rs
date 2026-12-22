use std::{
    collections::BTreeMap,
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

const SEARCH: &[u8] = b"SRCH * HTTP/1.1\ndevice-discovery-protocol-version:00020020\n\0";
const PORT: u16 = 987;

#[derive(Debug, PartialEq)]
pub struct Console {
    pub ip: Ipv4Addr,
    pub name: String,
    pub standby: bool,
}

fn parse(ip: Ipv4Addr, buf: &[u8]) -> Option<Console> {
    let text = String::from_utf8_lossy(buf.split(|b| *b == 0).next()?);
    let mut lines = text.lines();
    let mut status = lines.next()?.split_whitespace();
    if status.next()? != "HTTP/1.1" {
        return None;
    }
    let standby = match status.next()? {
        "200" => false,
        "620" => true,
        _ => return None,
    };
    let mut name = String::from("PS4");
    let mut ps4 = false;
    for line in lines {
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match field.to_ascii_lowercase().as_str() {
            "host-type" if !value.eq_ignore_ascii_case("PS4") => return None,
            "device-discovery-protocol-version" if value != "00020020" => return None,
            "host-type" | "device-discovery-protocol-version" => ps4 = true,
            "host-name" if !value.is_empty() => {
                name = value.chars().filter(|c| !c.is_control()).take(32).collect()
            }
            _ => {}
        }
    }
    ps4.then_some(Console { ip, name, standby })
}

fn search(
    socket: &UdpSocket,
    dest: (Ipv4Addr, u16),
    timeout: Duration,
) -> io::Result<Vec<Console>> {
    socket.send_to(SEARCH, dest)?;
    let deadline = Instant::now() + timeout;
    let mut replies = BTreeMap::new();
    let mut buf = [0; 4096];
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        if left.is_zero() {
            break;
        }
        socket.set_read_timeout(Some(left))?;
        match socket.recv_from(&mut buf) {
            Ok((n, SocketAddr::V4(addr))) => {
                if let Some(host) = parse(*addr.ip(), &buf[..n]) {
                    replies.insert(host.ip, host);
                }
            }
            Ok(_) => continue,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(replies.into_values().collect())
}

pub fn discover() -> io::Result<Vec<Console>> {
    let socket = (9303..=9319)
        .find_map(|port| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).ok())
        .map_or_else(|| UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)), Ok)?;
    socket.set_broadcast(true)?;
    search(
        &socket,
        (Ipv4Addr::BROADCAST, PORT),
        Duration::from_millis(1800),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const READY: &[u8] = b"HTTP/1.1 200 Ok\r\nhost-type:PS4\r\nhost-name:Living Room\r\n\0";
    #[test]
    fn filters_non_ps4() {
        for buf in [
            b"HTTP/1.1 200 Ok\nhost-type:PS5".as_slice(),
            b"HTTP/1.1 200 Ok",
            b"bad packet",
            b"HTTP/1.1 200 Ok\nhost-type:PS4\ndevice-discovery-protocol-version:00030010",
        ] {
            assert!(parse(Ipv4Addr::LOCALHOST, buf).is_none());
        }
    }
    #[test]
    fn standby_and_crlf() {
        assert!(
            parse(
                Ipv4Addr::LOCALHOST,
                b"HTTP/1.1 620 Standby\ndevice-discovery-protocol-version:00020020\n"
            )
            .unwrap()
            .standby
        );
        assert_eq!(
            parse(Ipv4Addr::LOCALHOST, READY).unwrap().name,
            "Living Room"
        );
    }
    #[test]
    fn udp_search_deduplicates() {
        let ip = Ipv4Addr::LOCALHOST;
        let server = UdpSocket::bind((ip, 0)).unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let port = server.local_addr().unwrap().port();
        let thread = std::thread::spawn(move || {
            let mut buf = [0; 256];
            let (n, client) = server.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..n], SEARCH);
            for _ in 0..2 {
                server.send_to(READY, client).unwrap();
            }
        });
        let replies = search(
            &UdpSocket::bind((ip, 0)).unwrap(),
            (ip, port),
            Duration::from_millis(150),
        )
        .unwrap();
        thread.join().unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].ip, ip);
    }
}
