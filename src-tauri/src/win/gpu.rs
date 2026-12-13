//! GPU lewat PDH (spec §10): `\GPU Engine(*)\Utilization Percentage`, dijumlah per PID
//! per engine; angka GPU = engine tersibuk (seperti Task Manager).
//! Nama instance: `pid_1234_luid_0x..._0x..._phys_0_eng_3_engtype_3D`.

use std::collections::HashMap;

use windows::core::w;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
};

/// PDH_FMT_NOCAP100 (0x8000): jangan potong nilai di 100 sebelum dijumlah.
const FMT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);

#[derive(Debug, Default, Clone)]
pub struct GpuSample {
    pub per_pid: HashMap<u32, f64>,
    pub system: f64,
    pub dedicated_mb: Option<f64>,
}

pub struct GpuSampler {
    query: PDH_HQUERY,
    engine: PDH_HCOUNTER,
    memory: Option<PDH_HCOUNTER>,
}

// SAFETY: handle query PDH boleh dipakai dari thread mana pun; sampler hanya punya satu pemilik
// (MetricsLoop) sehingga tidak dipakai bersamaan.
unsafe impl Send for GpuSampler {}

impl GpuSampler {
    /// `None` bila counter GPU tidak tersedia (driver lama / VM) → UI menampilkan "—".
    pub fn new() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: pointer ke query lokal; sumber data null = real-time.
        if unsafe { PdhOpenQueryW(None, 0, &mut query) } != 0 {
            return None;
        }
        let mut engine = PDH_HCOUNTER::default();
        // SAFETY: query valid; path konstan; pointer counter lokal.
        let ok = unsafe {
            PdhAddEnglishCounterW(
                query,
                w!("\\GPU Engine(*)\\Utilization Percentage"),
                0,
                &mut engine,
            )
        } == 0;
        if !ok {
            // SAFETY: query valid dan tidak dipakai lagi.
            unsafe { PdhCloseQuery(query) };
            return None;
        }
        let mut mem = PDH_HCOUNTER::default();
        // SAFETY: sama seperti di atas.
        let memory = (unsafe {
            PdhAddEnglishCounterW(
                query,
                w!("\\GPU Adapter Memory(*)\\Dedicated Usage"),
                0,
                &mut mem,
            )
        } == 0)
            .then_some(mem);
        // Sampel pertama hanya sebagai titik awal counter rate.
        // SAFETY: query valid.
        unsafe { PdhCollectQueryData(query) };
        Some(Self {
            query,
            engine,
            memory,
        })
    }

    pub fn sample(&mut self) -> Option<GpuSample> {
        // SAFETY: query valid selama `self` hidup.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        let items = read_array(self.engine)?;
        let mut out = aggregate(&items);
        out.dedicated_mb = self
            .memory
            .and_then(read_array)
            .map(|v| v.iter().map(|(_, b)| b).sum::<f64>() / (1024.0 * 1024.0));
        Some(out)
    }
}

impl Drop for GpuSampler {
    fn drop(&mut self) {
        // SAFETY: query dimiliki struct ini dan ditutup tepat sekali (counter ikut tertutup).
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Baca semua instance counter wildcard sebagai (nama, nilai).
fn read_array(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    let (mut bytes, mut count) = (0u32, 0u32);
    // SAFETY: panggilan ukuran (buffer None) hanya menulis ke dua u32 lokal.
    let st = unsafe { PdhGetFormattedCounterArrayW(counter, FMT, &mut bytes, &mut count, None) };
    if st != PDH_MORE_DATA || bytes == 0 {
        return (st == 0).then(Vec::new);
    }
    let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // Buffer bertipe item agar alignment benar; nama instance ditaruh PDH di ekor buffer.
    let mut buf = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(item)];
    // SAFETY: buffer berukuran ≥ `bytes` byte dan hidup selama string di dalamnya dibaca.
    let st = unsafe {
        PdhGetFormattedCounterArrayW(counter, FMT, &mut bytes, &mut count, Some(buf.as_mut_ptr()))
    };
    if st != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(count as usize);
    for it in buf.iter().take(count as usize) {
        let status = it.FmtValue.CStatus;
        if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
            continue;
        }
        // SAFETY: szName menunjuk string null-terminated di dalam `buf`.
        let Ok(name) = (unsafe { it.szName.to_string() }) else {
            continue;
        };
        // SAFETY: format yang diminta PDH_FMT_DOUBLE → anggota doubleValue yang terisi.
        let v = unsafe { it.FmtValue.Anonymous.doubleValue };
        if v.is_finite() {
            out.push((name, v));
        }
    }
    Some(out)
}

/// `pid_1234_luid_..._eng_3_engtype_3D` → (1234, "luid_..._eng_3_engtype_3D").
pub fn parse_instance(name: &str) -> Option<(u32, &str)> {
    let rest = name.strip_prefix("pid_")?;
    let (pid, engine) = rest.split_once('_')?;
    Some((pid.parse().ok()?, engine))
}

/// GPU per PID = engine tersibuk milik PID itu; sistem = engine tersibuk secara total.
pub fn aggregate(items: &[(String, f64)]) -> GpuSample {
    let mut per_pid_engine: HashMap<(u32, &str), f64> = HashMap::new();
    let mut per_engine: HashMap<&str, f64> = HashMap::new();
    for (name, v) in items {
        let Some((pid, engine)) = parse_instance(name) else {
            continue;
        };
        *per_pid_engine.entry((pid, engine)).or_default() += v;
        *per_engine.entry(engine).or_default() += v;
    }
    let mut per_pid: HashMap<u32, f64> = HashMap::new();
    for ((pid, _), v) in per_pid_engine {
        let e = per_pid.entry(pid).or_default();
        *e = e.max(v.min(100.0));
    }
    let system = per_engine
        .values()
        .fold(0.0f64, |a, v| a.max(*v))
        .min(100.0);
    GpuSample {
        per_pid,
        system,
        dedicated_mb: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busiest_engine_wins() {
        let items = vec![
            (
                "pid_10_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(),
                30.0,
            ),
            (
                "pid_10_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(),
                5.0,
            ),
            (
                "pid_10_luid_0x0_0x1_phys_0_eng_3_engtype_VideoDecode".to_string(),
                50.0,
            ),
            (
                "pid_20_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(),
                40.0,
            ),
            ("garbage".to_string(), 99.0),
        ];
        let s = aggregate(&items);
        assert_eq!(s.per_pid.get(&10), Some(&50.0));
        assert_eq!(s.per_pid.get(&20), Some(&40.0));
        // engine 3D total 75 > VideoDecode 50.
        assert_eq!(s.system, 75.0);
        assert_eq!(parse_instance("pid_7_x"), Some((7, "x")));
        assert_eq!(parse_instance("pid_x_y"), None);
    }

    #[test]
    fn live_sampler_does_not_fail() {
        if let Some(mut g) = GpuSampler::new() {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let s = g.sample().unwrap_or_default();
            assert!((0.0..=100.0).contains(&s.system));
        }
    }
}
