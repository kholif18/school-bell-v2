//! Pemutaran audio di thread khusus (rodio + ALSA/PipeWire).
//!
//! Thread audio memiliki `OutputStream` — GUI/scheduler/web hanya mengirim
//! perintah lewat channel, tidak menyentuh perangkat audio langsung.
//! Format didukung: MP3, WAV, OGG (symphonia via rodio).

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Debug)]
pub enum AudioCommand {
    Play { file: PathBuf, volume: f32 },
    Stop,
    SetVolume(f32),
}

#[derive(Clone)]
pub struct AudioHandle {
    tx: Sender<AudioCommand>,
}

impl AudioHandle {
    pub fn play(&self, file: PathBuf, volume_0_100: u8) {
        let _ = self.tx.send(AudioCommand::Play {
            file,
            volume: volume_0_100 as f32 / 100.0,
        });
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCommand::Stop);
    }

    pub fn set_volume(&self, volume_0_100: u8) {
        let _ = self
            .tx
            .send(AudioCommand::SetVolume(volume_0_100 as f32 / 100.0));
    }

    #[cfg(test)]
    pub fn noop() -> Self {
        let (tx, _rx) = channel::<AudioCommand>();
        Self { tx }
    }
}

pub fn spawn_audio_thread() -> AudioHandle {
    let (tx, rx) = channel::<AudioCommand>();
    std::thread::Builder::new()
        .name("school-bell-audio".to_string())
        .spawn(move || audio_loop(rx))
        .expect("gagal membuat thread audio");
    AudioHandle { tx }
}

#[allow(unused_assignments)] // volume awal 0.8 ditimpa perintah Play/SetVolume pertama
fn audio_loop(rx: Receiver<AudioCommand>) {
    use rodio::{Decoder, OutputStream, Sink};

    let (stream, handle) = match OutputStream::try_default() {
        Ok(pair) => pair,
        Err(e) => {
            tracing::error!("audio: tidak ada perangkat output ({e}); bel tidak akan berbunyi");
            // Tetap konsumsi perintah agar pengirim tidak error; GUI menandai FAILED di riwayat.
            while rx.recv().is_ok() {}
            return;
        }
    };
    let _keep_alive = &stream; // OutputStream harus hidup selama thread berjalan.
    let mut sink: Option<Sink> = None;
    let mut volume: f32 = 0.8;

    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(AudioCommand::Play { file, volume: vol }) => {
                volume = vol.clamp(0.0, 1.0);
                if let Some(old) = sink.take() {
                    old.stop();
                }
                match File::open(&file) {
                    Ok(f) => match Decoder::new(BufReader::new(f)) {
                        Ok(source) => match Sink::try_new(&handle) {
                            Ok(new_sink) => {
                                new_sink.set_volume(volume);
                                new_sink.append(source);
                                sink = Some(new_sink);
                                tracing::info!("audio: memutar {}", file.display());
                            }
                            Err(e) => tracing::error!("audio: gagal membuat sink: {e}"),
                        },
                        Err(e) => tracing::error!("audio: gagal membaca {}: {e}", file.display()),
                    },
                    Err(e) => {
                        tracing::error!("audio: file tidak ditemukan {}: {e}", file.display())
                    }
                }
            }
            Ok(AudioCommand::Stop) => {
                if let Some(old) = sink.take() {
                    old.stop();
                }
            }
            Ok(AudioCommand::SetVolume(vol)) => {
                volume = vol.clamp(0.0, 1.0);
                if let Some(s) = &sink {
                    s.set_volume(volume);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if let Some(s) = &sink {
                    if s.empty() {
                        sink = None;
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// Apakah file audio ada & bisa dibuka? Dipakai scheduler sebelum mencatat
/// `SUCCESS` — file hilang dicatat `FAILED` di riwayat, bukan diam-diam.
pub fn audio_file_readable(file: &std::path::Path) -> bool {
    File::open(file).is_ok()
}
