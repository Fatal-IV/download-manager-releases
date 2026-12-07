//! Küçük bir DNS A kaydı sorgulayıcı. Sistem çözümleyicisi bir CDN adı için tek IP verirken, başka genel
//! çözümleyiciler farklı uç sunucular (IP) döndürür; bunlar bağlantıları paylaştırmak için kullanılır.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::net::UdpSocket;

/// Sistem DNS'i yeterli adres vermediğinde sorulan genel çözümleyiciler.
pub const PUBLIC_RESOLVERS: [&str; 3] = ["1.1.1.1:53", "9.9.9.9:53", "8.8.8.8:53"];

fn query(host: &str) -> Option<Vec<u8>> {
    let mut q = vec![0x4a, 0x4d, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.extend_from_slice(&[0, 0, 1, 0, 1]); // kök, tür A, sınıf IN
    Some(q)
}

/// Bir ad alanını (etiketler ya da sıkıştırma işaretçisi) atlayıp sonrasının konumunu verir.
fn skip_name(buf: &[u8], mut i: usize) -> Option<usize> {
    loop {
        let len = *buf.get(i)?;
        if len & 0xC0 == 0xC0 {
            return Some(i + 2);
        }
        if len == 0 {
            return Some(i + 1);
        }
        i += 1 + len as usize;
    }
}

fn parse_a(buf: &[u8]) -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    if buf.len() < 12 || buf[3] & 0x0F != 0 {
        return out;
    }
    let (qd, an) = (u16::from_be_bytes([buf[4], buf[5]]), u16::from_be_bytes([buf[6], buf[7]]));
    let mut i = 12;
    for _ in 0..qd {
        let Some(n) = skip_name(buf, i) else { return out };
        i = n + 4;
    }
    for _ in 0..an {
        let Some(n) = skip_name(buf, i) else { return out };
        let Some(h) = buf.get(n..n + 10) else { return out };
        let (kind, len) = (u16::from_be_bytes([h[0], h[1]]), u16::from_be_bytes([h[8], h[9]]) as usize);
        let Some(data) = buf.get(n + 10..n + 10 + len) else { return out };
        if kind == 1 && len == 4 {
            out.push(Ipv4Addr::new(data[0], data[1], data[2], data[3]));
        }
        i = n + 10 + len;
    }
    out
}

/// `server` çözümleyicisinden `host` için IPv4 adreslerini ister; hata ya da zaman aşımında boş döner.
pub async fn resolve_a(host: &str, server: &str) -> Vec<IpAddr> {
    let (Some(q), Ok(server)) = (query(host), server.parse::<SocketAddr>()) else { return Vec::new() };
    let work = async {
        let sock = UdpSocket::bind("0.0.0.0:0").await.ok()?;
        sock.send_to(&q, server).await.ok()?;
        let mut buf = [0u8; 1500];
        let (n, _) = sock.recv_from(&mut buf).await.ok()?;
        Some(parse_a(&buf[..n]))
    };
    match tokio::time::timeout(Duration::from_secs(2), work).await {
        Ok(Some(v)) => v.into_iter().map(IpAddr::V4).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_records_after_a_cname() {
        let mut r = vec![0x4a, 0x4d, 0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0];
        r.extend_from_slice(&[3, b'f', b't', b'p', 0, 0, 1, 0, 1]);
        // CNAME (tür 5) ve ardından A kaydı; ad sıkıştırma işaretçisiyle.
        r.extend_from_slice(&[0xC0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 2, 0xC0, 12]);
        r.extend_from_slice(&[0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 23, 35, 208, 48]);
        assert_eq!(parse_a(&r), vec![Ipv4Addr::new(23, 35, 208, 48)]);
    }

    #[test]
    fn rejects_bad_labels() {
        assert!(query("a..b").is_none());
    }
}
