//! Readings of the PC, their last minute, and the cards that show them.

use std::collections::{BTreeMap, VecDeque};

/// Readings that a graph covers, one per second.
pub const SPAN: usize = 60;
const GIB: f64 = 1_073_741_824.0;
const MIB: f64 = 1_048_576.0;

/// One moment. A missing reading stays missing instead of showing zero.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    /// Percent of all processors.
    pub cpu: Option<f32>,
    /// Degrees Celsius, on the few PCs that tell without a driver.
    pub cpu_heat: Option<f32>,
    pub threads: u32,
    /// Bytes in use and in total.
    pub memory: Option<(u64, u64)>,
    pub gpus: Vec<Gpu>,
    /// The Windows drive comes first.
    pub drives: Vec<Drive>,
    /// Bytes received and sent per second.
    pub network: Option<(f64, f64)>,
    /// Seconds since Windows started.
    pub uptime: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gpu {
    pub id: u64,
    pub load: f32,
    /// Degrees Celsius.
    pub heat: Option<f32>,
    /// Dedicated memory in bytes.
    pub used: u64,
    pub total: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub letter: char,
    pub used: u64,
    pub total: u64,
    /// Bytes read and written per second.
    pub rate: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Cpu,
    Memory,
    Gpu,
    Disk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Normal,
    High,
    Critical,
}

/// What a card shows. The line holds fractions, oldest first.
#[derive(Debug, PartialEq)]
pub struct Card {
    pub title: String,
    pub percent: u32,
    pub detail: String,
    /// Degrees Celsius with their own level, since a cool part can be busy.
    pub heat: Option<(i32, Level)>,
    pub level: Level,
    pub line: Vec<f32>,
}

/// What the network does. The lines hold fractions, oldest first.
#[derive(Debug, PartialEq)]
pub struct Traffic {
    pub down: String,
    pub up: String,
    pub lines: [Vec<f32>; 2],
}

/// The last minute, and which GPU and drive the user looks at.
#[derive(Default)]
pub struct System {
    samples: VecDeque<Sample>,
    gpu: Option<u64>,
    drive: Option<char>,
}

fn percent(used: u64, total: u64) -> f32 {
    if total == 0 {
        return 0.0;
    }
    (used as f64 / total as f64 * 100.0) as f32
}

/// One decimal, but none for whole numbers.
fn short(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map_or(text.clone(), String::from)
}

fn capacity(used: u64, total: u64) -> String {
    let (used, total) = (used as f64 / GIB, total as f64 / GIB);
    format!("{} of {} GB", short(used), short(total))
}

fn speed(rate: f64) -> String {
    let rate = rate / MIB;
    if rate < 10.0 {
        short(rate)
    } else {
        format!("{rate:.0}")
    }
}

fn transfer(rate: f64) -> String {
    if rate >= MIB {
        format!("{} MB/s", speed(rate))
    } else {
        format!("{:.0} KB/s", rate / 1024.0)
    }
}

/// Days and hours, or hours and minutes.
#[must_use]
pub fn uptime(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else {
        format!("{hours}h {minutes}m")
    }
}

impl System {
    /// Starts over, so a graph never joins readings across a pause.
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn push(&mut self, sample: Sample) {
        if self.samples.len() == SPAN {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    /// The cards that have a reading, in order.
    pub fn parts(&self) -> impl Iterator<Item = Part> + '_ {
        let last = self.samples.back();
        [Part::Cpu, Part::Memory, Part::Gpu, Part::Disk]
            .into_iter()
            .filter(move |part| {
                last.is_some_and(|s| match part {
                    Part::Cpu => s.cpu.is_some(),
                    Part::Memory => s.memory.is_some(),
                    Part::Gpu => !s.gpus.is_empty(),
                    Part::Disk => !s.drives.is_empty(),
                })
            })
    }

    #[must_use]
    pub fn uptime(&self) -> Option<String> {
        self.samples.back().map(|s| uptime(s.uptime))
    }

    #[must_use]
    pub fn traffic(&self) -> Option<Traffic> {
        let (down, up) = self.samples.back()?.network?;
        let rates: Vec<_> = self.samples.iter().filter_map(|s| s.network).collect();
        // A quiet network keeps a flat line instead of magnified noise.
        let quiet = 128.0 * 1024.0;
        let top = |of: fn(&(f64, f64)) -> f64| {
            let top = rates.iter().map(of).fold(quiet, f64::max);
            rates.iter().map(|rate| (of(rate) / top) as f32).collect()
        };
        Some(Traffic {
            down: transfer(down),
            up: transfer(up),
            lines: [top(|rate| rate.0), top(|rate| rate.1)],
        })
    }

    /// Load of a part in the reading before the last one, as a fraction.
    #[must_use]
    pub fn before(&self, part: Part) -> Option<f32> {
        let sample = self.samples.iter().nth_back(1)?;
        let value = match part {
            Part::Cpu => sample.cpu?,
            Part::Memory => sample.memory.map(|(used, total)| percent(used, total))?,
            Part::Gpu => self.gpu(sample)?.load,
            Part::Disk => self.drive(sample).map(|d| percent(d.used, d.total))?,
        };
        Some((value / 100.0).clamp(0.0, 1.0))
    }

    /// The chosen GPU, or the busiest one.
    fn gpu(&self, sample: &Sample) -> Option<Gpu> {
        let gpus = &sample.gpus;
        gpus.iter()
            .find(|gpu| Some(gpu.id) == self.gpu)
            .or_else(|| gpus.iter().max_by(|a, b| a.load.total_cmp(&b.load)))
            .copied()
    }

    fn drive(&self, sample: &Sample) -> Option<Drive> {
        let drives = &sample.drives;
        drives
            .iter()
            .find(|drive| Some(drive.letter) == self.drive)
            .or(drives.first())
            .copied()
    }

    /// Whether a click on the card has something else to show.
    #[must_use]
    pub fn switchable(&self, part: Part) -> bool {
        self.samples.back().is_some_and(|s| match part {
            Part::Gpu => s.gpus.len() > 1,
            Part::Disk => s.drives.len() > 1,
            _ => false,
        })
    }

    /// Goes to the next drive, or through the busiest GPU and then each one.
    pub fn switch(&mut self, part: Part) {
        let Some(last) = self.samples.back() else {
            return;
        };
        match part {
            Part::Gpu => {
                let index = last.gpus.iter().position(|gpu| Some(gpu.id) == self.gpu);
                let next = index.map_or(0, |index| index + 1);
                self.gpu = last.gpus.get(next).map(|gpu| gpu.id);
            }
            Part::Disk => {
                let shown = self.drive(last).map(|drive| drive.letter);
                let index = last.drives.iter().position(|d| Some(d.letter) == shown);
                let next = index.map_or(0, |index| index + 1) % last.drives.len().max(1);
                self.drive = last.drives.get(next).map(|drive| drive.letter);
            }
            _ => {}
        }
    }

    #[must_use]
    pub fn card(&self, part: Part) -> Option<Card> {
        let last = self.samples.back()?;
        let (title, value, detail) = match part {
            Part::Cpu => ("CPU".into(), last.cpu?, format!("{} threads", last.threads)),
            Part::Memory => {
                let (used, total) = last.memory?;
                let detail = capacity(used, total);
                ("Memory".into(), percent(used, total), detail)
            }
            Part::Gpu => {
                let gpu = self.gpu(last)?;
                let number = last.gpus.iter().position(|g| Some(g.id) == self.gpu);
                let title = number.map_or("GPU".into(), |index| format!("GPU {}", index + 1));
                let detail = if gpu.total == 0 {
                    String::new()
                } else {
                    capacity(gpu.used, gpu.total)
                };
                (title, gpu.load, detail)
            }
            Part::Disk => {
                let drive = self.drive(last)?;
                let detail = drive.rate.map_or_else(String::new, |(read, write)| {
                    format!("R {}  ·  W {} MB/s", speed(read), speed(write))
                });
                let title = format!("Disk {}", drive.letter);
                (title, percent(drive.used, drive.total), detail)
            }
        };
        let percent = value.clamp(0.0, 100.0).round() as u32;
        let (high, critical) = if part == Part::Disk {
            (90, 97)
        } else {
            (80, 95)
        };
        Some(Card {
            title,
            percent,
            detail,
            level: if percent >= critical {
                Level::Critical
            } else if percent >= high {
                Level::High
            } else {
                Level::Normal
            },
            heat: self.heat(part, last),
            line: self.line(part),
        })
    }

    fn heat(&self, part: Part, last: &Sample) -> Option<(i32, Level)> {
        let (degrees, high) = match part {
            Part::Cpu => (last.cpu_heat?, 85),
            Part::Gpu => (self.gpu(last)?.heat?, 80),
            _ => return None,
        };
        let degrees = degrees.round() as i32;
        let level = if degrees >= high + 10 {
            Level::Critical
        } else if degrees >= high {
            Level::High
        } else {
            Level::Normal
        };
        Some((degrees, level))
    }

    /// Whether a part of the PC is hot right now.
    #[must_use]
    pub fn hot(&self) -> bool {
        self.samples.back().is_some_and(|last| {
            [Part::Cpu, Part::Gpu]
                .into_iter()
                .filter_map(|part| self.heat(part, last))
                .any(|(_, level)| level != Level::Normal)
        })
    }

    /// Load over time. Space hardly moves, so a drive shows its traffic instead.
    fn line(&self, part: Part) -> Vec<f32> {
        let samples = self.samples.iter();
        if part == Part::Disk {
            let rates: Vec<_> = samples
                .filter_map(|s| self.drive(s)?.rate)
                .map(|(read, write)| read + write)
                .collect();
            // Quiet drives keep a flat line instead of magnified noise.
            let top = rates.iter().copied().fold(MIB, f64::max);
            return rates.iter().map(|rate| (rate / top) as f32).collect();
        }
        samples
            .filter_map(|s| match part {
                Part::Cpu => s.cpu,
                Part::Memory => s.memory.map(|(used, total)| percent(used, total)),
                _ => self.gpu(s).map(|gpu| gpu.load),
            })
            .map(|value| (value / 100.0).clamp(0.0, 1.0))
            .collect()
    }
}

/// Splits a counter instance such as `pid_4_luid_0x0_0xD1C2_phys_0_eng_3_engtype_3D`
/// into the adapter and what follows.
#[must_use]
pub fn adapter(instance: &str) -> Option<(u64, &str)> {
    let (_, rest) = instance.split_once("luid_")?;
    let mut parts = rest.splitn(3, '_');
    let mut half = || u32::from_str_radix(parts.next()?.strip_prefix("0x")?, 16).ok();
    let id = (u64::from(half()?) << 32) | u64::from(half()?);
    Some((id, parts.next().unwrap_or_default()))
}

/// The load of each adapter's busiest engine. Every process counts separately.
pub fn busiest<'a>(readings: impl IntoIterator<Item = (&'a str, f64)>) -> BTreeMap<u64, f32> {
    let mut engines = BTreeMap::<_, f64>::new();
    for (instance, value) in readings {
        if let Some(engine) = adapter(instance) {
            *engines.entry(engine).or_default() += value;
        }
    }
    let mut adapters = BTreeMap::new();
    for ((id, _), load) in engines {
        let top = adapters.entry(id).or_insert(0.0_f32);
        *top = top.max(load.min(100.0) as f32);
    }
    adapters
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(id: u64, load: f32) -> Gpu {
        Gpu {
            id,
            load,
            heat: Some(load),
            used: 2_254_857_830,
            total: 8 << 30,
        }
    }

    fn drive(letter: char, used: u64, rate: Option<(f64, f64)>) -> Drive {
        Drive {
            letter,
            used,
            total: 100,
            rate,
        }
    }

    #[test]
    fn a_gpu_shows_its_busiest_engine_across_processes() {
        let load = busiest([
            (
                "pid_4_luid_0x00000000_0x0000D1C2_phys_0_eng_0_engtype_3D",
                30.0,
            ),
            (
                "pid_88_luid_0x00000000_0x0000D1C2_phys_0_eng_0_engtype_3D",
                25.0,
            ),
            (
                "pid_4_luid_0x00000000_0x0000D1C2_phys_0_eng_1_engtype_Copy",
                40.0,
            ),
            (
                "pid_4_luid_0x00000001_0x0000D1C2_phys_0_eng_0_engtype_3D",
                130.0,
            ),
            ("_Total", 99.0),
            ("pid_4_luid_broken", 99.0),
        ]);
        assert_eq!(
            load,
            BTreeMap::from([(0xd1c2, 55.0), (0x1_0000_d1c2, 100.0)])
        );
        let memory = adapter("luid_0x00000000_0x0000D1C2_phys_0");
        assert_eq!(memory, Some((0xd1c2, "phys_0")));
    }

    #[test]
    fn missing_readings_hide_their_card_instead_of_showing_zero() {
        let mut system = System::default();
        assert_eq!(system.parts().count(), 0);
        system.push(Sample {
            memory: Some((9 << 30, 16 << 30)),
            ..Sample::default()
        });
        assert!(system.parts().eq([Part::Memory]));
        assert!(system.card(Part::Cpu).is_none() && system.card(Part::Gpu).is_none());
        let card = system.card(Part::Memory).unwrap();
        assert_eq!((card.percent, card.detail.as_str()), (56, "9 of 16 GB"));
    }

    #[test]
    fn levels_follow_the_shown_number_and_disks_allow_more() {
        let level = |cpu, used| {
            let mut system = System::default();
            system.push(Sample {
                cpu: Some(cpu),
                drives: vec![drive('C', used, None)],
                ..Sample::default()
            });
            [Part::Cpu, Part::Disk].map(|part| system.card(part).unwrap().level)
        };
        assert_eq!(level(79.4, 89), [Level::Normal, Level::Normal]);
        assert_eq!(level(79.5, 90), [Level::High, Level::High]);
        assert_eq!(level(95.0, 96), [Level::Critical, Level::High]);
        assert_eq!(level(250.0, 97), [Level::Critical, Level::Critical]);
    }

    #[test]
    fn clicks_go_through_gpus_and_drives_and_survive_their_removal() {
        let mut system = System::default();
        let sample = Sample {
            gpus: vec![gpu(7, 10.0), gpu(9, 60.0)],
            drives: vec![drive('C', 50, None), drive('E', 20, None)],
            ..Sample::default()
        };
        system.push(sample.clone());
        let titles = |s: &System| {
            [Part::Gpu, Part::Disk].map(|part| {
                let card = s.card(part).unwrap();
                (card.title, card.percent)
            })
        };
        let named = |gpu: &str, a, disk: &str, b| [(gpu.to_string(), a), (disk.to_string(), b)];
        assert_eq!(titles(&system), named("GPU", 60, "Disk C", 50));
        for expected in [
            named("GPU 1", 10, "Disk E", 20),
            named("GPU 2", 60, "Disk C", 50),
            named("GPU", 60, "Disk E", 20),
        ] {
            system.switch(Part::Gpu);
            system.switch(Part::Disk);
            assert_eq!(titles(&system), expected);
        }
        system.push(Sample {
            gpus: vec![gpu(7, 10.0)],
            drives: vec![drive('C', 50, None)],
            ..Sample::default()
        });
        assert_eq!(titles(&system), named("GPU", 10, "Disk C", 50));
        assert!(!system.switchable(Part::Gpu) && !system.switchable(Part::Disk));
    }

    #[test]
    fn graphs_keep_one_minute_and_scale_disk_traffic() {
        let mut system = System::default();
        for n in 0..70 {
            system.push(Sample {
                cpu: Some(n as f32),
                drives: vec![drive('C', 50, Some((f64::from(n) * MIB, 0.0)))],
                ..Sample::default()
            });
        }
        let line = system.card(Part::Cpu).unwrap().line;
        assert_eq!((line.len(), line[0], line[59]), (SPAN, 0.1, 0.69));
        let disk = system.card(Part::Disk).unwrap();
        assert_eq!(
            (disk.line[59], disk.detail.as_str()),
            (1.0, "R 69  ·  W 0 MB/s")
        );
        system.clear();
        system.push(Sample {
            drives: vec![drive('C', 50, Some((MIB / 4.0, 0.0)))],
            ..Sample::default()
        });
        let quiet = system.card(Part::Disk).unwrap();
        assert_eq!(
            (quiet.line, quiet.detail.as_str()),
            (vec![0.25], "R 0.2  ·  W 0 MB/s")
        );
    }

    #[test]
    fn network_and_uptime_use_readable_units() {
        assert_eq!(uptime(7_380), "2h 3m");
        assert_eq!(uptime(273_600), "3d 4h");
        let mut system = System::default();
        for network in [None, Some((MIB * 12.0, 2048.0)), Some((MIB * 1.5, 0.0))] {
            system.push(Sample {
                network,
                ..Sample::default()
            });
        }
        let traffic = system.traffic().expect("a reading");
        assert_eq!(
            (traffic.down.as_str(), traffic.up.as_str()),
            ("1.5 MB/s", "0 KB/s")
        );
        assert_eq!(traffic.lines[0], [1.0, 0.125]);
        // Two kilobytes stay near the bottom.
        assert!(traffic.lines[1][0] < 0.02);
    }
}
