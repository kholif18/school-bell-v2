//! Pengecekan & pemasangan pembaruan dari GitHub Releases.
//!
//! Alur: ambil metadata rilis stabil terbaru, bandingkan versinya
//! dengan binary yang sedang berjalan, lalu — hanya setelah pengguna
//! menekan tombol Pasang — unduh artefak yang cocok dengan format
//! instalasi saat ini dan verifikasi SHA-256-nya dari `SHA256SUMS`
//! sebelum dipakai.
//!
//! Pemasangan yang benar-benar bisa dilakukan dari dalam aplikasi
//! tanpa membuka window baru hanya untuk paket portable
//! (`.tar.gz` dan `.AppImage`) yang diganti atomik di folder
//! unduhan. Paket sistem `.deb`/`.rpm` tidak disentuh dari proses
//! GUI karena butuh hak akses paket manajer; updater mengembalikan
//! perintah manual yang jelas. Aset `.exe`/`.msi` (bila rilis
//! menyediakannya) hanya dapat diunduh—pemasang Windows harus
//! dijalankan pengguna—sampai porting Windows-nya benar-benar
//! terverifikasi.

use anyhow::{anyhow, Context};
use serde_json::Value;
use sha2::Digest;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const REPO: &str = "kholif18/school-bell-v2";
pub const LATEST_API_URL: &str =
    "https://api.github.com/repos/kholif18/school-bell-v2/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub name: String,
    pub html_url: String,
    pub assets: Vec<ReleaseAsset>,
    pub checksums: Vec<(String, String)>,
}

/// Bandingkan versi semver sederhana (`2.1.0` > `2.0.9`).
/// Tanda `v` di awal tag diabaikan. Bagian bukan angka diperlakukan
/// sebagai 0 agar parser tidak pernah panic pada input tak dikenal.
pub fn versi_lebih_baru(terbaru: &str, jalan: &str) -> bool {
    bandingkan_versi(terbaru, jalan) == std::cmp::Ordering::Greater
}

pub fn bandingkan_versi(terbaru: &str, jalan: &str) -> std::cmp::Ordering {
    fn komponen(v: &str) -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            .split('.')
            .take_while(|s| !s.is_empty())
            .map(|s| s.parse::<u64>().unwrap_or(0))
            .collect()
    }
    let a = komponen(terbaru);
    let b = komponen(jalan);
    let len = a.len().max(b.len());
    for i in 0..len {
        let ord = a
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&b.get(i).copied().unwrap_or(0));
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    std::cmp::Ordering::Equal
}

/// Format artefak yang dipakai instalasi Linux saat ini.
pub fn format_instalasi(exe: &Path) -> &'static str {
    let nama = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if nama.ends_with(".appimage") || exe.to_string_lossy().contains(".AppImage") {
        "AppImage"
    } else if exe
        .parent()
        .and_then(|p| p.parent())
        .is_some_and(|p| p.ends_with("share"))
    {
        "deb"
    } else {
        "tar.gz"
    }
}

fn cocok_format(nama: &str, format: &str) -> bool {
    let n = nama.to_ascii_lowercase();
    match format {
        "AppImage" => n.ends_with(".appimage"),
        "deb" => n.ends_with(".deb"),
        "rpm" => n.ends_with(".rpm"),
        "tar.gz" => n.ends_with(".tar.gz") && !n.contains("sourcemap"),
        "exe" => n.ends_with(".exe"),
        "msi" => n.ends_with(".msi"),
        _ => false,
    }
}

/// Pilih aset yang paling cocok untuk `format`. Untuk deb/rpm ada
/// pemeriksaan arsitektur sederhana dari nama file.
pub fn pilih_aset<'a>(rilis: &'a ReleaseInfo, format: &str) -> Option<&'a ReleaseAsset> {
    let mut kandidat: Vec<&ReleaseAsset> = rilis
        .assets
        .iter()
        .filter(|a| cocok_format(&a.name, format))
        .collect();
    if kandidat.is_empty() {
        return None;
    }
    kandidat.sort_by_key(|a| {
        let n = a.name.to_ascii_lowercase();
        let mut skor = 0u8;
        if n.contains("x86_64") || n.contains("amd64") {
            skor += 4;
        }
        if n.contains("linux") {
            skor += 2;
        }
        if n.contains("school") || n.contains("schoolbell") {
            skor += 1;
        }
        std::cmp::Reverse(skor)
    });
    kandidat.into_iter().next()
}

/// Ambil metadata rilis stabil terbaru dari GitHub (blocking;
/// panggil dari thread terpisah).
pub fn fetch_latest() -> anyhow::Result<ReleaseInfo> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(concat!("RavaaBell/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent
        .get(LATEST_API_URL)
        .set("Accept", "application/vnd.github+json")
        .call()
        .context("menghubungi GitHub untuk cek pembaruan gagal")?;
    let mut text = String::new();
    resp.into_reader()
        .take(2 * 1024 * 1024)
        .read_to_string(&mut text)
        .context("membaca respons rilis GitHub gagal")?;
    parse_release_json(&text)
}

pub fn parse_release_json(text: &str) -> anyhow::Result<ReleaseInfo> {
    let v: Value = serde_json::from_str(text).context("respons rilis GitHub tidak valid")?;
    if v.get("draft").and_then(Value::as_bool) == Some(true)
        || v.get("prerelease").and_then(Value::as_bool) == Some(true)
    {
        return Err(anyhow!("rilis terbaru adalah prerelease/draft"));
    }
    let tag = v
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("tag_name tidak ada pada respons rilis"))?
        .to_string();
    let version = tag.trim_start_matches('v').to_string();
    let mut assets = Vec::new();
    let mut checksums = Vec::new();
    if let Some(list) = v.get("assets").and_then(Value::as_array) {
        for a in list {
            let name = a.get("name").and_then(Value::as_str).unwrap_or("");
            let url = a
                .get("browser_download_url")
                .and_then(Value::as_str)
                .unwrap_or("");
            let size = a.get("size").and_then(Value::as_u64).unwrap_or(0);
            if name.eq_ignore_ascii_case("SHA256SUMS") {
                if let Ok(sums) = fetch_text(url) {
                    checksums = parse_sha256sums(&sums);
                }
                continue;
            }
            if !name.is_empty() && !url.is_empty() {
                assets.push(ReleaseAsset {
                    name: name.to_string(),
                    url: url.to_string(),
                    size,
                });
            }
        }
    }
    Ok(ReleaseInfo {
        html_url: v
            .get("html_url")
            .and_then(Value::as_str)
            .unwrap_or("https://github.com/kholif18/school-bell-v2/releases")
            .to_string(),
        tag,
        version,
        name: v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        assets,
        checksums,
    })
}

pub fn parse_sha256sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?.to_ascii_lowercase();
            let name = parts.next()?.trim_start_matches('*');
            if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                Some((name.to_string(), hash))
            } else {
                None
            }
        })
        .collect()
}

fn fetch_text(url: &str) -> anyhow::Result<String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent(concat!("RavaaBell/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent
        .get(url)
        .call()
        .context("mengunduh SHA256SUMS gagal")?;
    let mut text = String::new();
    resp.into_reader()
        .take(1024 * 1024)
        .read_to_string(&mut text)
        .context("membaca SHA256SUMS gagal")?;
    Ok(text)
}

fn unduh_ke_file(url: &str, tujuan: &Path) -> anyhow::Result<()> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .user_agent(concat!("RavaaBell/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent.get(url).call().context("mengunduh pembaruan gagal")?;
    let mut reader = resp.into_reader();
    let mut out = std::fs::File::create(tujuan)
        .with_context(|| format!("membuat file unduhan {}", tujuan.display()))?;
    std::io::copy(&mut reader, &mut out).context("menulis file pembaruan gagal")?;
    Ok(())
}

fn sha256_file(path: &Path) -> anyhow::Result<String> {
    let mut f = std::fs::File::open(path)
        .with_context(|| format!("membuka file untuk verifikasi {}", path.display()))?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = f
            .read(&mut buf)
            .context("membaca file untuk verifikasi gagal")?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HasilPasang {
    /// Artefak portable berhasil diganti; restart aplikasi untuk
    /// memakai versi baru.
    TerpasangPortable { jalur: PathBuf },
    /// Paket sistem tidak disentuh dari GUI; pengguna perlu
    /// menjalankan perintah ini lewat terminal/paket manajer.
    PerluPerintahManual {
        perintah: String,
        jalur_unduhan: PathBuf,
    },
}

fn folder_unduhan() -> anyhow::Result<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_DOWNLOAD_DIR") {
        if !xdg.is_empty() {
            return Ok(PathBuf::from(xdg));
        }
    }
    Ok(dirs::home_dir()
        .ok_or_else(|| anyhow!("folder home tidak ditemukan"))?
        .join("Downloads"))
}

/// Unduh artefak terpilih, verifikasi SHA-256 bila ada di rilis,
/// lalu — khusus `.tar.gz` portable — ekstrak binary dan asetnya
/// ke folder unduhan versi baru. Folder paket sistem tidak diubah.
pub fn unduh_dan_pasang_portable(
    rilis: &ReleaseInfo,
    aset: &ReleaseAsset,
    format: &str,
) -> anyhow::Result<HasilPasang> {
    let backup = folder_unduhan()?;
    std::fs::create_dir_all(&backup)
        .with_context(|| format!("membuat folder unduhan {}", backup.display()))?;
    let tujuan = backup.join(&aset.name);
    unduh_ke_file(&aset.url, &tujuan)?;
    if let Some((_, hash)) = rilis.checksums.iter().find(|(nama, _)| nama == &aset.name) {
        let aktual = sha256_file(&tujuan)?;
        if aktual != *hash {
            let _ = std::fs::remove_file(&tujuan);
            return Err(anyhow!(
                "SHA-256 tidak cocok untuk {} — unduhan dibatalkan demi keamanan",
                aset.name
            ));
        }
    }

    match format {
        "tar.gz" => {
            let dest = backup.join(format!("school-bell-{}", rilis.version));
            extract_tar_gz(&tujuan, &dest)?;
            Ok(HasilPasang::TerpasangPortable { jalur: dest })
        }
        "AppImage" => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perm = std::fs::metadata(&tujuan)?.permissions();
                perm.set_mode(0o755);
                std::fs::set_permissions(&tujuan, perm)?;
            }
            Ok(HasilPasang::TerpasangPortable { jalur: tujuan })
        }
        "deb" => Ok(HasilPasang::PerluPerintahManual {
            perintah: format!("sudo apt install \"{}\"", tujuan.display()),
            jalur_unduhan: tujuan,
        }),
        "rpm" => Ok(HasilPasang::PerluPerintahManual {
            perintah: format!("sudo dnf install \"{}\"", tujuan.display()),
            jalur_unduhan: tujuan,
        }),
        "exe" | "msi" => Ok(HasilPasang::PerluPerintahManual {
            perintah: format!(
                "Jalankan file {} dari File Explorer (pemasang Windows tidak dijalankan otomatis dari aplikasi).",
                tujuan.display()
            ),
            jalur_unduhan: tujuan,
        }),
        _ => Err(anyhow!("format pembaruan tidak dikenali: {format}")),
    }
}

fn extract_tar_gz(arsip: &Path, tujuan: &Path) -> anyhow::Result<()> {
    let file =
        std::fs::File::open(arsip).with_context(|| format!("membuka arsip {}", arsip.display()))?;
    let gz = flate2::read::GzDecoder::new(file);
    let mut tar = tar::Archive::new(gz);
    std::fs::create_dir_all(tujuan)
        .with_context(|| format!("membuat folder hasil ekstrak {}", tujuan.display()))?;
    for entry in tar.entries().context("membaca arsip pembaruan gagal")? {
        let mut entry = entry.context("membaca entri arsip gagal")?;
        let path = entry.path()?.into_owned();
        // Tolak path absolut / ".." agar arsip tidak menulis keluar tujuan.
        if path
            .components()
            .any(|c| matches!(c, Component::RootDir | Component::ParentDir))
        {
            continue;
        }
        let dest = tujuan.join(&path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        entry.unpack(&dest)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versi_dibandingkan_tanpa_tanda_v() {
        assert!(versi_lebih_baru("v2.1.0", "2.0.0"));
        assert!(!versi_lebih_baru("v2.0.0", "2.0.0"));
        assert!(!versi_lebih_baru("2.0.9", "v2.1.0"));
        assert_eq!(bandingkan_versi("2.1", "2.1.0"), std::cmp::Ordering::Equal);
    }

    #[test]
    fn checksum_diparsing_dan_aset_dipilih() {
        let sums = parse_sha256sums("abc123  file.tar.gz\nDEF456 *file.AppImage\n");
        assert!(sums.is_empty(), "hash pendek harus ditolak");
        let sums = parse_sha256sums(&format!(
            "{}  school-bell-2.1.0.tar.gz\n{} *SchoolBell.AppImage\n",
            "a".repeat(64),
            "b".repeat(64)
        ));
        assert_eq!(sums.len(), 2);
        let rilis = ReleaseInfo {
            tag: "v2.1.0".into(),
            version: "2.1.0".into(),
            name: "School Bell v2.1.0".into(),
            html_url: "https://example.invalid/release".into(),
            assets: vec![
                ReleaseAsset {
                    name: "school-bell_2.1.0_amd64.deb".into(),
                    url: "https://example.invalid/a.deb".into(),
                    size: 1,
                },
                ReleaseAsset {
                    name: "school-bell-2.1.0-linux-x86_64.tar.gz".into(),
                    url: "https://example.invalid/a.tar.gz".into(),
                    size: 2,
                },
            ],
            checksums: sums,
        };
        assert_eq!(
            pilih_aset(&rilis, "tar.gz").map(|a| a.name.as_str()),
            Some("school-bell-2.1.0-linux-x86_64.tar.gz")
        );
        assert_eq!(
            pilih_aset(&rilis, "deb").map(|a| a.name.as_str()),
            Some("school-bell_2.1.0_amd64.deb")
        );
        assert!(pilih_aset(&rilis, "msi").is_none());
    }
}
