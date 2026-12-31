//! The table that HWiNFO shares with other programs, for the temperature of the processor.
//!
//! Windows itself does not know it on most PCs, and a driver of our own would need an
//! administrator. People who run HWiNFO already have the number.

/// `HWiS` in the first four bytes, or `DEAD` once the program has ended.
const ALIVE: u32 = 0x5369_5748;
const TEMPERATURE: u32 = 1;
const LABEL: usize = 128;
/// Kind, sensor and ID come before two labels and the unit, and then the value.
const VALUE: usize = 12 + 2 * LABEL + 16;

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// How many bytes the table has, from its header of 44 bytes.
#[must_use]
pub fn size(header: &[u8]) -> Option<usize> {
    let [offset, size, count] = [32, 36, 40].map(|at| number(header, at));
    let readings = size?.checked_mul(count?)?;
    let end = offset?.checked_add(readings)? as usize;
    (number(header, 0)? == ALIVE && end <= 4 * 1024 * 1024).then_some(end)
}

/// The whole processor rather than one of its cores: `CPU Package` on Intel, and
/// `CPU (Tctl/Tdie)` on AMD.
#[must_use]
pub fn processor(table: &[u8]) -> Option<f32> {
    size(table)?;
    let [offset, size, count] = [32, 36, 40].map(|at| number(table, at));
    let (offset, size) = (offset? as usize, size? as usize);
    if size < VALUE + 8 {
        return None;
    }
    let mut best: Option<(usize, f32)> = None;
    for index in 0..count? as usize {
        let entry = table.get(offset + index * size..)?.get(..size)?;
        if number(entry, 0) != Some(TEMPERATURE) {
            continue;
        }
        let label = entry[12..12 + LABEL].split(|byte| *byte == 0).next()?;
        let names = ["CPU Package", "CPU (Tctl/Tdie)", "CPU Die (average)", "CPU"];
        let Some(rank) = names.iter().position(|name| name.as_bytes() == label) else {
            continue;
        };
        let value = f64::from_le_bytes(entry[VALUE..VALUE + 8].try_into().ok()?) as f32;
        let plausible = (1.0..150.0).contains(&value);
        if plausible && best.is_none_or(|(known, _)| rank < known) {
            best = Some((rank, value));
        }
    }
    best.map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[(u32, &str, f64)]) -> Vec<u8> {
        let size = VALUE + 4 * 8;
        let mut bytes = vec![0; 44 + entries.len() * size];
        for (at, value) in [
            (0, ALIVE),
            (32, 44),
            (36, size as u32),
            (40, entries.len() as u32),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (index, (kind, label, value)) in entries.iter().enumerate() {
            let entry = &mut bytes[44 + index * size..];
            entry[..4].copy_from_slice(&kind.to_le_bytes());
            entry[12..12 + label.len()].copy_from_slice(label.as_bytes());
            entry[VALUE..VALUE + 8].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn the_whole_processor_wins_over_cores_and_other_parts() {
        let full = table(&[
            (1, "GPU Temperature", 51.0),
            (1, "Core 0", 80.0),
            (3, "CPU Package", 1.2),
            (1, "CPU", 44.0),
            (1, "CPU (Tctl/Tdie)", 62.5),
        ]);
        assert_eq!(processor(&full), Some(62.5));
        assert_eq!(processor(&table(&[(1, "Core 0", 80.0)])), None);
        for cut in [0, 3, 43, 60, full.len() - 1] {
            assert_eq!(processor(&full[..cut]), None, "{cut}");
        }
        let mut ended = full;
        ended[..4].copy_from_slice(b"DAED");
        assert_eq!(processor(&ended), None);
    }
}
