//! Utilitas jaringan kecil: IP LAN utama untuk ditampilkan di UI & QR/web.

use std::net::{IpAddr, UdpSocket};

/// IP IPv4 LAN yang dipakai keluar ke internet (tanpa mengirim data —
/// hanya `connect` UDP agar OS memilih interface). Fallback `127.0.0.1`.
pub fn local_ip() -> String {
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                let ip = addr.ip();
                if !ip.is_unspecified() {
                    return ip.to_string();
                }
            }
        }
    }
    IpAddr::V4(std::net::Ipv4Addr::LOCALHOST).to_string()
}
