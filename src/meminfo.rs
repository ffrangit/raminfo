use crate::errors::{RaminfoError, Result};

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryUsage {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_estimated_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_free_bytes: u64,
    pub swap_used_bytes: u64,
}

pub fn system_memory_bytes(meminfo: &str) -> Result<u64> {
    field_bytes(meminfo, "MemTotal")
}

pub fn memory_usage(meminfo: &str) -> Result<MemoryUsage> {
    let mut total_bytes = None;
    let mut available_bytes = None;
    let mut swap_total_bytes = None;
    let mut swap_free_bytes = None;

    for line in meminfo.lines() {
        let Some((key, _)) = line.split_once(':') else {
            continue;
        };
        let target = match key {
            "MemTotal" => &mut total_bytes,
            "MemAvailable" => &mut available_bytes,
            "SwapTotal" => &mut swap_total_bytes,
            "SwapFree" => &mut swap_free_bytes,
            _ => continue,
        };
        if target.is_none() {
            *target = Some(line_bytes(line, key)?);
        }
    }

    let total_bytes = total_bytes.ok_or_else(|| missing_field("MemTotal"))?;
    let available_bytes = available_bytes.ok_or_else(|| missing_field("MemAvailable"))?;
    let swap_total_bytes = swap_total_bytes.ok_or_else(|| missing_field("SwapTotal"))?;
    let swap_free_bytes = swap_free_bytes.ok_or_else(|| missing_field("SwapFree"))?;
    let used_estimated_bytes = total_bytes.checked_sub(available_bytes).ok_or_else(|| {
        RaminfoError::InvalidData("MemAvailable supera MemTotal".to_owned())
    })?;
    let swap_used_bytes = swap_total_bytes
        .checked_sub(swap_free_bytes)
        .ok_or_else(|| RaminfoError::InvalidData("SwapFree supera SwapTotal".to_owned()))?;

    Ok(MemoryUsage {
        total_bytes,
        available_bytes,
        used_estimated_bytes,
        swap_total_bytes,
        swap_free_bytes,
        swap_used_bytes,
    })
}

fn field_bytes(meminfo: &str, key: &str) -> Result<u64> {
    let line = meminfo
        .lines()
        .find(|line| line.split_once(':').is_some_and(|(name, _)| name == key))
        .ok_or_else(|| missing_field(key))?;
    line_bytes(line, key)
}

fn missing_field(key: &str) -> RaminfoError {
    RaminfoError::InvalidData(format!("{key} no aparece en /proc/meminfo"))
}

fn line_bytes(line: &str, key: &str) -> Result<u64> {
    let mut fields = line.split_whitespace();
    let _name = fields.next();
    let kib = fields
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| {
            RaminfoError::InvalidData(format!("{key} no contiene una cantidad válida"))
        })?;
    if fields.next() != Some("kB") {
        return Err(RaminfoError::InvalidData(format!(
            "{key} no está expresado en kB"
        )));
    }
    kib.checked_mul(1024).ok_or_else(|| {
        RaminfoError::InvalidData(format!("{key} excede el rango admitido"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "MemTotal: 1048576 kB\nMemAvailable: 262144 kB\nSwapTotal: 524288 kB\nSwapFree: 131072 kB\n";

    fn assert_invalid(input: &str, expected_message: &str) {
        let Err(error) = memory_usage(input) else {
            panic!("expected invalid meminfo: {input}");
        };
        assert!(matches!(error, RaminfoError::InvalidData(_)));
        assert!(error.to_string().contains(expected_message));
    }

    #[test]
    fn reads_usage_and_rejects_inconsistent_values() {
        let usage = memory_usage(SAMPLE).unwrap();
        assert_eq!(usage.total_bytes, 1024 * 1024 * 1024);
        assert_eq!(usage.used_estimated_bytes, 768 * 1024 * 1024);
        assert_eq!(usage.swap_used_bytes, 384 * 1024 * 1024);
        assert_invalid(
            &SAMPLE.replace("MemAvailable: 262144", "MemAvailable: 2097152"),
            "MemAvailable supera MemTotal",
        );
        assert_invalid(
            &SAMPLE.replace("SwapFree: 131072", "SwapFree: 1048576"),
            "SwapFree supera SwapTotal",
        );
        assert!(matches!(
            system_memory_bytes("MemFree: 123 kB"),
            Err(RaminfoError::InvalidData(_))
        ));
    }

    #[test]
    fn rejects_missing_incorrect_units_and_invalid_amounts() {
        let cases = [
            ("MemTotal: 1048576\n", "no está expresado en kB"),
            ("MemTotal: 1048576 MB\n", "no está expresado en kB"),
            ("MemTotal: -1 kB\n", "no contiene una cantidad válida"),
            ("MemTotal: muchos kB\n", "no contiene una cantidad válida"),
        ];
        for (replacement, message) in cases {
            let input = SAMPLE.replacen("MemTotal: 1048576 kB\n", replacement, 1);
            assert_invalid(&input, message);
        }
    }

    #[test]
    fn reports_each_required_field_when_missing() {
        for key in ["MemTotal", "MemAvailable", "SwapTotal", "SwapFree"] {
            let prefix = format!("{key}:");
            let input = SAMPLE
                .lines()
                .filter(|line| !line.starts_with(&prefix))
                .collect::<Vec<_>>()
                .join("\n");
            assert_invalid(&input, &format!("{key} no aparece"));
        }
    }

    #[test]
    fn rejects_kib_to_bytes_overflow() {
        let input = SAMPLE.replacen(
            "MemTotal: 1048576",
            "MemTotal: 18446744073709551615",
            1,
        );
        assert_invalid(&input, "MemTotal excede el rango admitido");
    }

    #[test]
    fn duplicate_fields_use_the_first_value() {
        let input = SAMPLE.replace(
            "MemTotal: 1048576 kB",
            "MemTotal: 1048576 kB\nMemTotal: 1 kB",
        );
        let usage = memory_usage(&input).unwrap();
        assert_eq!(usage.total_bytes, 1024 * 1024 * 1024);
    }

    #[test]
    fn accepts_zero_values_and_exactly_zero_usage() {
        let zero = memory_usage(
            "MemTotal: 0 kB\nMemAvailable: 0 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n",
        )
        .unwrap();
        assert_eq!(zero.total_bytes, 0);
        assert_eq!(zero.used_estimated_bytes, 0);
        assert_eq!(zero.swap_used_bytes, 0);

        let no_usage = memory_usage(
            "MemTotal: 1024 kB\nMemAvailable: 1024 kB\nSwapTotal: 2048 kB\nSwapFree: 2048 kB\n",
        )
        .unwrap();
        assert_eq!(no_usage.used_estimated_bytes, 0);
        assert_eq!(no_usage.swap_used_bytes, 0);
    }
}
