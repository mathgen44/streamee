//! Diagnostic de bout en bout de l'injection dans le micro, sans l'application.
//!
//!   cargo run --example probe -- "Sonar - Microphone"
//!
//! 1. Ouvre le micro dont le nom contient l'argument (comme le ferait Discord) : le filtre s'active.
//! 2. Vérifie que le filtre tourne (signe de vie, position de lecture).
//! 3. Écrit un bip de 1 kHz dans le tampon partagé, puis mesure si ce bip ressort du micro.
//!
//! L'application Streamee doit être fermée (sinon deux programmes écrivent dans le tampon).

use std::fs::OpenOptions;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use memmap2::MmapMut;

const SHM_PATH: &str = r"C:\ProgramData\Streamee\inject.shm";
const HEADER: usize = 4096;
const RING: usize = 65536;
const TONE_HZ: f32 = 1000.0;

fn u32_at(m: &MmapMut, off: usize) -> &AtomicU32 {
    unsafe { &*(m.as_ptr().add(off) as *const AtomicU32) }
}
fn i64_at(m: &MmapMut, off: usize) -> &AtomicI64 {
    unsafe { &*(m.as_ptr().add(off) as *const AtomicI64) }
}
fn tick() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}

/// Mesures du micro par tranche de 100 ms : crête et amplitude du bip (Goertzel).
#[derive(Default)]
struct Meter {
    rate: f32,
    channels: usize,
    block: Vec<f32>,
    results: Vec<(f32, f32)>,
}

impl Meter {
    fn push(&mut self, data: &[f32]) {
        for frame in data.chunks(self.channels) {
            self.block.push(frame[0]); // premier canal
            if self.block.len() >= (self.rate / 10.0) as usize {
                let peak = self.block.iter().fold(0f32, |m, v| m.max(v.abs()));
                let w = 2.0 * std::f32::consts::PI * TONE_HZ / self.rate;
                let (mut s1, mut s2) = (0f32, 0f32);
                for &x in &self.block {
                    let s0 = x + 2.0 * w.cos() * s1 - s2;
                    s2 = s1;
                    s1 = s0;
                }
                let mag = (s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2).sqrt() * 2.0 / self.block.len() as f32;
                self.results.push((peak, mag));
                self.block.clear();
            }
        }
    }
}

fn main() {
    let want = std::env::args().nth(1).unwrap_or_else(|| "Sonar - Microphone".into()).to_lowercase();
    // « listen N » : écoute seulement le micro N secondes (Streamee ouvert), sans écrire dans le tampon.
    let listen: Option<u64> = std::env::args().nth(2).filter(|a| a == "listen").and(std::env::args().nth(3)).and_then(|s| s.parse().ok());
    let host = cpal::default_host();
    let device = host
        .input_devices()
        .expect("micros")
        .find(|d| d.name().map(|n| n.to_lowercase().contains(&want)).unwrap_or(false))
        .unwrap_or_else(|| panic!("aucun micro ne contient « {want} »"));
    let config = device.default_input_config().expect("format du micro");
    println!("Micro : {}  ({} Hz, {} canaux, {:?})", device.name().unwrap(), config.sample_rate().0, config.channels(), config.sample_format());

    let meter = Arc::new(Mutex::new(Meter { rate: config.sample_rate().0 as f32, channels: config.channels() as usize, ..Meter::default() }));
    let m2 = meter.clone();
    let stream = device
        .build_input_stream(&config.clone().into(), move |data: &[f32], _| m2.lock().unwrap().push(data), |e| eprintln!("erreur micro : {e}"), None)
        .expect("ouverture du micro (format non float ?)");
    stream.play().unwrap();

    if let Some(secs) = listen {
        std::thread::sleep(Duration::from_secs(secs));
        drop(stream);
        let res = &meter.lock().unwrap().results;
        let line: Vec<String> = res.chunks(5).map(|c| format!("{:.3}", c.iter().fold(0f32, |m, x| m.max(x.0)))).collect();
        println!("Crête du micro par demi-seconde : {}", line.join(" "));
        return;
    }

    let file = OpenOptions::new().read(true).write(true).open(SHM_PATH).expect("tampon partagé absent");
    let mut map = unsafe { MmapMut::map_mut(&file).expect("projection") };

    // Phase 1 : le filtre tourne-t-il pour ce micro ?
    std::thread::sleep(Duration::from_millis(1500));
    let r0 = i64_at(&map, 24).load(Ordering::Acquire);
    std::thread::sleep(Duration::from_millis(500));
    let r1 = i64_at(&map, 24).load(Ordering::Acquire);
    let hb_age = tick().saturating_sub(i64_at(&map, 16).load(Ordering::Acquire) as u64);
    let apo_rate = u32_at(&map, 8).load(Ordering::Acquire);
    println!(
        "Filtre : signe de vie il y a {hb_age} ms, {apo_rate} Hz, {} canaux, lecture +{} trames en 500 ms",
        u32_at(&map, 12).load(Ordering::Acquire),
        r1 - r0
    );
    let baseline = meter.lock().unwrap().results.len();

    // Phase 2 : bip de 1 kHz pendant 2 s, écrit comme le fait l'application.
    let rate = apo_rate.max(8000) as f32;
    let lead = (rate * 0.03) as i64;
    let mut w = i64_at(&map, 32).load(Ordering::Acquire);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        let r = i64_at(&map, 24).load(Ordering::Acquire);
        if w < r || w > r + (RING / 2) as i64 {
            w = r;
        }
        while w < r + lead {
            let v = 0.3 * (2.0 * std::f32::consts::PI * TONE_HZ * w as f32 / rate).sin();
            let off = HEADER + ((w as usize) & (RING - 1)) * 8;
            map[off..off + 4].copy_from_slice(&v.to_le_bytes());
            map[off + 4..off + 8].copy_from_slice(&v.to_le_bytes());
            w += 1;
            i64_at(&map, 32).store(w, Ordering::Release);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let tone_end = meter.lock().unwrap().results.len();
    std::thread::sleep(Duration::from_millis(500));
    drop(stream);

    let res = &meter.lock().unwrap().results;
    let avg = |s: &[(f32, f32)]| {
        let n = s.len().max(1) as f32;
        (s.iter().map(|x| x.0).sum::<f32>() / n, s.iter().map(|x| x.1).sum::<f32>() / n)
    };
    let (p_a, t_a) = avg(&res[..baseline]);
    let (p_b, t_b) = avg(&res[baseline + 2..tone_end.min(res.len())]); // on saute le démarrage
    println!("Sans bip : crête {p_a:.4}, bip 1 kHz {t_a:.4}");
    println!("Avec bip : crête {p_b:.4}, bip 1 kHz {t_b:.4}  (envoyé : 0,3)");
    println!(
        "{}",
        if t_b > 0.05 && t_b > t_a * 5.0 { "=> Le bip ressort du micro : l'injection fonctionne." } else { "=> Le bip ne ressort PAS du micro." }
    );
}
