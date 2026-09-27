use std::io;

pub(crate) struct MemoryUsage {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_estimated_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_free_bytes: u64,
    pub swap_used_bytes: u64,
}

pub(crate) fn system_memory_bytes(meminfo: &str) -> io::Result<u64> {
    field_bytes(meminfo, "MemTotal")
}

pub(crate) fn memory_usage(meminfo: &str) -> io::Result<MemoryUsage> {
    let total_bytes = field_bytes(meminfo, "MemTotal")?;
    let available_bytes = field_bytes(meminfo, "MemAvailable")?;
    let swap_total_bytes = field_bytes(meminfo, "SwapTotal")?;
    let swap_free_bytes = field_bytes(meminfo, "SwapFree")?;
    let used_estimated_bytes = total_bytes.checked_sub(available_bytes).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "MemAvailable supera MemTotal")
    })?;
    let swap_used_bytes = swap_total_bytes
        .checked_sub(swap_free_bytes)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "SwapFree supera SwapTotal"))?;

    Ok(MemoryUsage {
        total_bytes,
        available_bytes,
        used_estimated_bytes,
        swap_total_bytes,
        swap_free_bytes,
        swap_used_bytes,
    })
}

fn field_bytes(meminfo: &str, key: &str) -> io::Result<u64> {
    let line = meminfo
        .lines()
        .find(|line| line.split_once(':').is_some_and(|(name, _)| name == key))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{key} no aparece en /proc/meminfo"),
            )
        })?;
    let mut fields = line.split_whitespace();
    let _name = fields.next();
    let kib = fields
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{key} no contiene una cantidad válida"),
            )
        })?;
    if fields.next() != Some("kB") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{key} no está expresado en kB"),
        ));
    }
    kib.checked_mul(1024).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{key} excede el rango admitido"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_usage_and_rejects_inconsistent_values() {
        let sample = "MemTotal: 1048576 kB\nMemAvailable: 262144 kB\nSwapTotal: 524288 kB\nSwapFree: 131072 kB\n";
        let usage = memory_usage(sample).unwrap();
        assert_eq!(usage.total_bytes, 1024 * 1024 * 1024);
        assert_eq!(usage.used_estimated_bytes, 768 * 1024 * 1024);
        assert_eq!(usage.swap_used_bytes, 384 * 1024 * 1024);
        assert!(
            memory_usage(&sample.replace("MemAvailable: 262144", "MemAvailable: 2097152")).is_err()
        );
        assert!(memory_usage(&sample.replace("SwapFree: 131072", "SwapFree: 1048576")).is_err());
        assert!(system_memory_bytes("MemFree: 123 kB").is_err());
    }
}
