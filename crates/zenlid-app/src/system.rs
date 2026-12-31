//! Reads CPU, memory, GPU and disk once per second while someone is looking.

use std::{
    collections::BTreeMap,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};
use windows::{
    Wdk::Graphics::Direct3D::{
        D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID,
        D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid,
        D3DKMTQueryAdapterInfo, KMTQAITYPE_ADAPTERPERFDATA,
    },
    Win32::{
        Foundation::{CloseHandle, FILETIME, LUID},
        Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1},
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
        System::{
            Memory::{
                FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MapViewOfFile, OpenFileMappingW,
                UnmapViewOfFile, VirtualQuery,
            },
            Performance::{
                PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W,
                PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW,
                PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
            },
            SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount, GetSystemTimes},
            WindowsProgramming::DRIVE_FIXED,
        },
    },
    core::{HSTRING, PCWSTR, w},
};
use zenlid_core::{
    heat,
    system::{Drive, Gpu, Sample, adapter, busiest},
};

/// Loads need two readings. The first pair is closer together so the page fills quickly.
const FIRST: Duration = Duration::from_millis(250);
const EVERY: Duration = Duration::from_secs(1);

/// Reports until the returned handle is dropped. Nothing stays open after that.
pub fn watch(report: impl Fn(Sample) + Send + 'static) -> Sender<()> {
    let (handle, stopped) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("zenlid-system".into())
        .spawn(move || {
            let mut times = processor_times();
            let adapters = adapters();
            let drives = drives();
            let counters = Counters::open();
            let mut wait = FIRST;
            while stopped.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
                wait = EVERY;
                let now = processor_times();
                let cpu = times.zip(now).and_then(|(then, now)| load(then, now));
                times = now;
                if let Some(counters) = &counters {
                    counters.collect();
                }
                // Task Manager counts turbo speeds too. Older systems only know busy time.
                let utility = counters
                    .as_ref()
                    .and_then(|c| c.read(c.processor)?.first().map(|(_, value)| *value as f32));
                report(Sample {
                    cpu: utility.or(cpu),
                    cpu_heat: counters
                        .as_ref()
                        .and_then(Counters::zone)
                        .or_else(shared_heat),
                    // SAFETY: This only reads a processor count.
                    threads: unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) },
                    memory: memory(),
                    gpus: gpus(&adapters, counters.as_ref()),
                    drives: space(&drives, counters.as_ref()),
                    network: counters.as_ref().and_then(Counters::network),
                    // SAFETY: This only reads a counter.
                    uptime: unsafe { GetTickCount64() } / 1000,
                });
            }
        });
    handle
}

/// Idle time, and all time including idle.
fn processor_times() -> Option<(u64, u64)> {
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    // SAFETY: The call fills three local structures.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    // Windows counts idle time as kernel time.
    Some((ticks(idle), ticks(kernel) + ticks(user)))
}

fn load(then: (u64, u64), now: (u64, u64)) -> Option<f32> {
    let all = now.1.checked_sub(then.1).filter(|all| *all > 0)?;
    let idle = now.0.saturating_sub(then.0).min(all);
    Some((all - idle) as f32 / all as f32 * 100.0)
}

fn memory() -> Option<(u64, u64)> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: The structure carries its own size.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    let total = status.ullTotalPhys;
    Some((total.saturating_sub(status.ullAvailPhys), total))
}

/// Hardware adapters with their dedicated memory, in the order Windows lists them.
fn adapters() -> Vec<(u64, u64)> {
    // SAFETY: DXGI needs no COM apartment. Every interface lives only in this function.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return Vec::new();
        };
        (0..)
            .map_while(|index| factory.EnumAdapters1(index).ok())
            .filter_map(|adapter| adapter.GetDesc1().ok())
            .filter(|about| about.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
            .map(|about| {
                let id = about.AdapterLuid;
                let id = u64::from(id.HighPart as u32) << 32 | u64::from(id.LowPart);
                (id, about.DedicatedVideoMemory as u64)
            })
            .collect()
    }
}

/// What the graphics driver tells Windows, also without an administrator.
fn gpu_heat(id: u64) -> Option<f32> {
    let mut open = D3DKMT_OPENADAPTERFROMLUID {
        AdapterLuid: LUID {
            LowPart: id as u32,
            HighPart: (id >> 32) as i32,
        },
        ..Default::default()
    };
    let mut data = D3DKMT_ADAPTER_PERFDATA::default();
    // SAFETY: Every structure is local and passed with its own size. The adapter is closed
    // once after the only question.
    unsafe {
        if D3DKMTOpenAdapterFromLuid(&mut open).is_err() {
            return None;
        }
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: open.hAdapter,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&raw mut data).cast(),
            PrivateDriverDataSize: size_of_val(&data) as u32,
        };
        let answered = D3DKMTQueryAdapterInfo(&mut query).is_ok();
        let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
            hAdapter: open.hAdapter,
        });
        // Tenths of a degree, and zero where the driver does not know.
        (answered && data.Temperature > 0).then_some(data.Temperature as f32 / 10.0)
    }
}

/// The processor, if HWiNFO runs and shares its readings.
fn shared_heat() -> Option<f32> {
    const HEADER: usize = 44;
    // SAFETY: The view is mapped read-only and unmapped below. Only bytes inside it are
    // copied, and another process may change them at any time, which a copy survives.
    unsafe {
        let name = w!(r"Global\HWiNFO_SENS_SM2");
        let file = OpenFileMappingW(FILE_MAP_READ.0, false, name).ok()?;
        let view = MapViewOfFile(file, FILE_MAP_READ, 0, 0, 0);
        let _ = CloseHandle(file);
        if view.Value.is_null() {
            return None;
        }
        let mut about = MEMORY_BASIC_INFORMATION::default();
        VirtualQuery(Some(view.Value), &mut about, size_of_val(&about));
        let copy = |bytes: usize| {
            let mut copy = vec![0u8; bytes];
            std::ptr::copy_nonoverlapping(view.Value.cast(), copy.as_mut_ptr(), bytes);
            copy
        };
        let size = (about.RegionSize >= HEADER).then(|| heat::size(&copy(HEADER)));
        let size = size.flatten().filter(|size| *size <= about.RegionSize);
        let degrees = size.and_then(|size| heat::processor(&copy(size)));
        let _ = UnmapViewOfFile(view);
        degrees
    }
}

fn gpus(adapters: &[(u64, u64)], counters: Option<&Counters>) -> Vec<Gpu> {
    let Some(engines) = counters.and_then(|c| c.read(c.engines)) else {
        return Vec::new();
    };
    // A driver without counters has no instances at all. That is not an idle GPU.
    if engines.is_empty() {
        return Vec::new();
    }
    let loads = busiest(engines.iter().map(|(name, value)| (name.as_str(), *value)));
    let mut used = BTreeMap::<u64, f64>::new();
    for (name, value) in counters.and_then(|c| c.read(c.video)).unwrap_or_default() {
        if let Some((id, _)) = adapter(&name) {
            *used.entry(id).or_default() += value;
        }
    }
    adapters
        .iter()
        .map(|&(id, total)| Gpu {
            id,
            load: loads.get(&id).copied().unwrap_or(0.0),
            heat: gpu_heat(id),
            used: used.get(&id).copied().unwrap_or(0.0) as u64,
            total,
        })
        .collect()
}

/// Letters of the built-in drives, with the Windows drive first.
fn drives() -> Vec<char> {
    // SAFETY: These calls only read the list of drives and take terminated paths.
    let mut letters: Vec<_> = unsafe {
        let mask = GetLogicalDrives();
        ('A'..='Z')
            .enumerate()
            .filter(|(bit, _)| mask >> bit & 1 == 1)
            .map(|(_, letter)| letter)
            .filter(|letter| GetDriveTypeW(&root(*letter)) == DRIVE_FIXED)
            .collect()
    };
    let system = std::env::var("SystemDrive").unwrap_or_default();
    letters.sort_by_key(|letter| !system.to_uppercase().starts_with(*letter));
    letters
}

fn root(letter: char) -> HSTRING {
    HSTRING::from(format!("{letter}:\\"))
}

fn space(letters: &[char], counters: Option<&Counters>) -> Vec<Drive> {
    let reads = counters.and_then(|c| c.read(c.reads)).unwrap_or_default();
    let writes = counters.and_then(|c| c.read(c.writes)).unwrap_or_default();
    // A physical disk lists its letters, such as `0 C: D:`.
    let on = |rates: &[(String, f64)], letter: char| {
        let volume = format!("{letter}:");
        let mut rates = rates.iter();
        rates
            .find(|(name, _)| name.split(' ').any(|part| part == volume))
            .map(|(_, rate)| *rate)
    };
    letters
        .iter()
        .filter_map(|&letter| {
            let (mut total, mut free) = (0, 0);
            // SAFETY: The path is terminated and both results are local.
            unsafe {
                GetDiskFreeSpaceExW(&root(letter), None, Some(&mut total), Some(&mut free)).ok()?;
            }
            Some(Drive {
                letter,
                used: total.saturating_sub(free),
                total,
                rate: on(&reads, letter).zip(on(&writes, letter)),
            })
        })
        .collect()
}

/// Windows performance counters. English names work in every display language.
struct Counters {
    query: PDH_HQUERY,
    processor: Option<PDH_HCOUNTER>,
    engines: Option<PDH_HCOUNTER>,
    video: Option<PDH_HCOUNTER>,
    reads: Option<PDH_HCOUNTER>,
    writes: Option<PDH_HCOUNTER>,
    received: Option<PDH_HCOUNTER>,
    sent: Option<PDH_HCOUNTER>,
    zones: Option<PDH_HCOUNTER>,
}

impl Counters {
    fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: The query handle is local and closed on drop.
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: PCWSTR| {
            let mut counter = PDH_HCOUNTER::default();
            // SAFETY: The query is open and the path is a static terminated string.
            let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) };
            (status == 0).then_some(counter)
        };
        let counters = Self {
            query,
            processor: add(w!(r"\Processor Information(_Total)\% Processor Utility")),
            engines: add(w!(r"\GPU Engine(*)\Utilization Percentage")),
            video: add(w!(r"\GPU Adapter Memory(*)\Dedicated Usage")),
            reads: add(w!(r"\PhysicalDisk(*)\Disk Read Bytes/sec")),
            writes: add(w!(r"\PhysicalDisk(*)\Disk Write Bytes/sec")),
            received: add(w!(r"\Network Interface(*)\Bytes Received/sec")),
            sent: add(w!(r"\Network Interface(*)\Bytes Sent/sec")),
            zones: add(w!(
                r"\Thermal Zone Information(*)\High Precision Temperature"
            )),
        };
        counters.collect();
        Some(counters)
    }

    fn collect(&self) {
        // SAFETY: The query stays open until drop. A failure shows up as invalid values.
        unsafe {
            PdhCollectQueryData(self.query);
        }
    }

    /// The hottest zone of the mainboard. Many boards report none, or a constant nonsense.
    fn zone(&self) -> Option<f32> {
        let zones = self.read(self.zones)?.into_iter();
        let degrees = zones.map(|(_, tenths)| tenths as f32 / 10.0 - 273.15);
        degrees
            .filter(|degrees| (20.0..120.0).contains(degrees))
            .reduce(f32::max)
    }

    /// The busiest adapter. A virtual one repeats what the real one carries, so a sum would
    /// count the same bytes twice.
    fn network(&self) -> Option<(f64, f64)> {
        let top = |counter| {
            let rates = self.read(counter)?;
            rates.into_iter().map(|(_, rate)| rate).reduce(f64::max)
        };
        Some((top(self.received)?, top(self.sent)?))
    }

    /// Every instance with its value, or nothing when the counter does not work.
    fn read(&self, counter: Option<PDH_HCOUNTER>) -> Option<Vec<(String, f64)>> {
        const ITEM: usize = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let counter = counter?;
        let (mut bytes, mut count) = (0, 0);
        let mut items = Vec::<PDH_FMT_COUNTERVALUE_ITEM_W>::new();
        // SAFETY: The first call only reports a size. The aligned buffer has at least that
        // many bytes, and it also owns the names that the items point to.
        unsafe {
            let format = PDH_FMT_DOUBLE;
            let status =
                PdhGetFormattedCounterArrayW(counter, format, &mut bytes, &mut count, None);
            if status != PDH_MORE_DATA {
                return None;
            }
            items.reserve_exact((bytes as usize).div_ceil(ITEM));
            let target = Some(items.as_mut_ptr());
            if PdhGetFormattedCounterArrayW(counter, format, &mut bytes, &mut count, target) != 0 {
                return None;
            }
            items.set_len(count as usize);
            let valid = |item: &&PDH_FMT_COUNTERVALUE_ITEM_W| {
                matches!(
                    item.FmtValue.CStatus,
                    PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA
                )
            };
            let entries = items.iter().filter(valid).filter_map(|item| {
                let name = item.szName.to_string().ok()?;
                Some((name, item.FmtValue.Anonymous.doubleValue))
            });
            Some(entries.collect())
        }
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: The query is closed exactly once, and its counters go with it.
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::load;

    #[test]
    fn processor_load_excludes_idle_time_and_survives_odd_clocks() {
        assert_eq!(load((100, 200), (150, 400)), Some(75.0));
        assert_eq!(load((100, 200), (400, 400)), Some(0.0));
        assert_eq!(load((100, 200), (100, 200)), None);
        assert_eq!(load((100, 200), (100, 150)), None);
    }
}
