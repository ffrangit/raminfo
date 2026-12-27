use std::{borrow::Cow, fmt::Write};

use crate::dmi::MemoryDevice;
use crate::errors::escape_terminal_text;
use crate::meminfo::MemoryUsage;
use serde::{Serialize, Serializer, ser::SerializeStruct};

#[derive(Serialize)]
struct JsonReport<'a> {
    total_system_bytes: u64,
    modules: &'a [&'a MemoryDevice],
}

// The CLI uses total_system_bytes, while the library exposes total_bytes.
struct JsonUsageReport<'a>(&'a MemoryUsage);

impl Serialize for JsonUsageReport<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let usage = self.0;
        let mut report = serializer.serialize_struct("JsonUsageReport", 6)?;
        report.serialize_field("total_system_bytes", &usage.total_bytes)?;
        report.serialize_field("available_bytes", &usage.available_bytes)?;
        report.serialize_field("used_estimated_bytes", &usage.used_estimated_bytes)?;
        report.serialize_field("swap_total_bytes", &usage.swap_total_bytes)?;
        report.serialize_field("swap_free_bytes", &usage.swap_free_bytes)?;
        report.serialize_field("swap_used_bytes", &usage.swap_used_bytes)?;
        report.end()
    }
}

pub fn usage_text_report(usage: &MemoryUsage) -> String {
    let mut output = String::new();
    writeln!(output, "============= USO DE MEMORIA =============").unwrap();
    writeln!(output, "RAM total: {}", format_bytes(usage.total_bytes)).unwrap();
    writeln!(
        output,
        "RAM disponible (estimada): {}",
        format_bytes(usage.available_bytes)
    )
    .unwrap();
    writeln!(
        output,
        "RAM usada (estimada): {}",
        format_bytes(usage.used_estimated_bytes)
    )
    .unwrap();
    writeln!(
        output,
        "Swap total: {}",
        format_bytes(usage.swap_total_bytes)
    )
    .unwrap();
    writeln!(
        output,
        "Swap libre: {}",
        format_bytes(usage.swap_free_bytes)
    )
    .unwrap();
    writeln!(
        output,
        "Swap usada: {}",
        format_bytes(usage.swap_used_bytes)
    )
    .unwrap();
    writeln!(output, "==========================================").unwrap();
    output
}

pub fn usage_json_report(usage: &MemoryUsage) -> String {
    let report = JsonUsageReport(usage);
    serde_json::to_string_pretty(&report)
        .expect("la serialización del informe de uso a JSON no debería fallar")
}

pub fn text_report(total_bytes: u64, modules: &[&MemoryDevice]) -> String {
    let mut output = String::new();
    writeln!(output, "=============== RAM INFO ===============").unwrap();
    writeln!(
        output,
        "Memoria total del sistema: {}",
        format_bytes(total_bytes)
    )
    .unwrap();

    for module in modules {
        writeln!(output).unwrap();
        let locator = escape_terminal_text(module.locator().unwrap_or("sin ubicación"));
        writeln!(output, "Ranura {} ({locator})", module.slot_index()).unwrap();
        let installed = match module {
            MemoryDevice::Installed(module) => module,
            MemoryDevice::Empty(_) => {
                writeln!(output, "  Sin módulo instalado").unwrap();
                continue;
            }
        };
        writeln!(output, "  Identificación:").unwrap();
        writeln!(
            output,
            "    Banco: {}",
            display_optional(installed.bank_locator.as_deref())
        )
        .unwrap();
        writeln!(
            output,
            "    Tipo: {}",
            display_optional(installed.memory_type.as_deref())
        )
        .unwrap();
        writeln!(
            output,
            "    Formato: {}",
            display_optional(installed.form_factor.as_deref())
        )
        .unwrap();
        writeln!(
            output,
            "    Fabricante: {}",
            display_optional(installed.manufacturer.as_deref())
        )
        .unwrap();
        writeln!(
            output,
            "    Modelo: {}",
            display_optional(installed.part_number.as_deref())
        )
        .unwrap();
        writeln!(
            output,
            "    Número de serie: {}",
            display_optional(installed.serial_number.as_deref())
        )
        .unwrap();
        writeln!(output, "  Organización:").unwrap();
        writeln!(
            output,
            "    Capacidad: {}",
            installed
                .size_bytes
                .map_or_else(|| "no informada".to_owned(), format_bytes)
        )
        .unwrap();
        writeln!(
            output,
            "    Ranks: {}",
            installed
                .ranks
                .map_or_else(|| "no informado".to_owned(), |value| value.to_string())
        )
        .unwrap();
        writeln!(
            output,
            "    Ancho de datos: {}",
            format_bits(installed.data_width_bits)
        )
        .unwrap();
        writeln!(
            output,
            "    Ancho total: {}",
            format_bits(installed.total_width_bits)
        )
        .unwrap();
        writeln!(output, "  Operación:").unwrap();
        if let Some(speed) = installed.speed_mt_s {
            writeln!(output, "    Velocidad máxima admitida: {speed} MT/s").unwrap();
        }
        if let Some(speed) = installed.configured_speed_mt_s {
            writeln!(output, "    Velocidad configurada: {speed} MT/s").unwrap();
        }
        if installed.speed_mt_s.is_none() && installed.configured_speed_mt_s.is_none() {
            writeln!(output, "    Velocidad: no informada").unwrap();
        }
        writeln!(
            output,
            "    Voltaje mínimo: {}",
            format_volts(installed.min_voltage_mv)
        )
        .unwrap();
        writeln!(
            output,
            "    Voltaje máximo: {}",
            format_volts(installed.max_voltage_mv)
        )
        .unwrap();
        writeln!(
            output,
            "    Voltaje configurado: {}",
            format_volts(installed.configured_voltage_mv)
        )
        .unwrap();
    }

    writeln!(output, "========================================").unwrap();
    output
}

pub fn json_report(total_bytes: u64, modules: &[&MemoryDevice]) -> String {
    let report = JsonReport {
        total_system_bytes: total_bytes,
        modules,
    };
    serde_json::to_string_pretty(&report)
        .expect("la serialización del inventario a JSON no debería fallar")
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;
    const TIB: u64 = GIB * 1024;
    const PIB: u64 = TIB * 1024;

    if bytes >= PIB {
        format_fixed(bytes, PIB, "PiB")
    } else if bytes >= TIB {
        format_fixed(bytes, TIB, "TiB")
    } else if bytes >= GIB {
        format_fixed(bytes, GIB, "GiB")
    } else if bytes >= MIB {
        format_fixed(bytes, MIB, "MiB")
    } else if bytes >= KIB {
        format_fixed(bytes, KIB, "KiB")
    } else {
        format!("{bytes} B")
    }
}

fn format_fixed(bytes: u64, unit: u64, suffix: &str) -> String {
    let whole = bytes / unit;
    let frac = (bytes % unit) * 100 / unit;
    format!("{whole}.{frac:02} {suffix}")
}

fn display_optional(value: Option<&str>) -> Cow<'_, str> {
    value.map_or(Cow::Borrowed("no informado"), escape_terminal_text)
}

fn format_bits(value: Option<u16>) -> String {
    value.map_or_else(|| "no informado".to_owned(), |bits| format!("{bits} bits"))
}

fn format_volts(value: Option<u16>) -> String {
    value.map_or_else(
        || "no informado".to_owned(),
        |mv| format!("{}.{:03} V", mv / 1000, mv % 1000),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmi::{EmptySlot, InstalledModule, MemoryDevice};

    #[test]
    fn renders_empty_slot_and_escapes_json() {
        let module = MemoryDevice::Empty(EmptySlot {
            slot_index: 2,
            locator: Some("DIMM\"B\\1\n".to_owned()),
            bank_locator: None,
        });
        let json = json_report(1024, &[&module]);
        eprintln!("JSON: {}", json);
        assert!(json.contains("DIMM"));
        assert!(json.contains("\\\""));
        assert!(json.contains("\\\\"));
        assert!(json.contains("\\n"));
        assert!(json.contains("\"installed\": false") || json.contains("\"slot_index\": 2"));
        assert!(text_report(1024, &[&module]).contains("Sin módulo instalado"));
    }

    #[test]
    fn renders_module_details_and_voltage_units() {
        let module = MemoryDevice::Installed(InstalledModule {
            slot_index: 1,
            locator: Some("Slot A".to_owned()),
            bank_locator: Some("BANK 0".to_owned()),
            memory_type: Some("DDR5".to_owned()),
            form_factor: Some("SODIMM".to_owned()),
            manufacturer: Some("Example Vendor".to_owned()),
            part_number: Some("TEST-MODULE".to_owned()),
            serial_number: Some("TEST-SERIAL".to_owned()),
            size_bytes: Some(8 * 1024 * 1024 * 1024),
            ranks: Some(2),
            data_width_bits: Some(64),
            total_width_bits: Some(72),
            speed_mt_s: Some(5600),
            configured_speed_mt_s: Some(5600),
            min_voltage_mv: Some(1000),
            max_voltage_mv: Some(1100),
            configured_voltage_mv: Some(1050),
        });
        let text = text_report(7 * 1024 * 1024 * 1024, &[&module]);
        assert!(text.contains("Banco: BANK 0"));
        assert!(text.contains("Formato: SODIMM"));
        assert!(text.contains("Ancho total: 72 bits"));
        assert!(text.contains("Voltaje configurado: 1.050 V"));
        let json = json_report(7 * 1024 * 1024 * 1024, &[&module]);
        assert!(json.contains("\"serial_number\": \"TEST-SERIAL\""));
        assert!(json.contains("\"configured_voltage_mv\": 1050"));
    }

    #[test]
    fn renders_usage_in_text_and_json() {
        let usage = MemoryUsage {
            total_bytes: 1024,
            available_bytes: 512,
            used_estimated_bytes: 512,
            swap_total_bytes: 0,
            swap_free_bytes: 0,
            swap_used_bytes: 0,
        };
        assert!(usage_text_report(&usage).contains("RAM usada (estimada)"));
        assert!(usage_json_report(&usage).contains("\"swap_used_bytes\": 0"));
    }

    #[test]
    fn uses_readable_units_and_escapes_terminal_controls() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(256 * 1024), "256.00 KiB");
        assert_eq!(format_bytes(512 * 1024 * 1024), "512.00 MiB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GiB");
        let escaped = escape_terminal_text("DIMM\u{1b}[2J\nA\r");
        assert_eq!(escaped, "DIMM\\u{1b}[2J\\nA\\r");
        assert!(!escaped.contains('\u{1b}'));
        assert!(!escaped.contains('\n'));
        assert!(!escaped.contains('\r'));
        assert_eq!(escape_terminal_text("Memória"), "Memória");
        let slot = r#"DIMM'A\B "0""#;
        assert_eq!(escape_terminal_text(slot), slot);
        assert_eq!(
            escape_terminal_text(&format!("{slot}\n")),
            format!(r"{slot}\n")
        );
    }

    #[test]
    fn text_report_escapes_dmi_string_controls() {
        let firmware_locator = "DIMM\u{1b}[2J\nA";
        let module = MemoryDevice::Empty(EmptySlot {
            slot_index: 2,
            locator: Some(firmware_locator.to_owned()),
            bank_locator: None,
        });

        let report = text_report(1024, &[&module]);
        assert!(report.contains("Ranura 2 (DIMM\\u{1b}[2J\\nA)"));
        assert!(!report.contains(firmware_locator));
        assert!(!report.contains('\u{1b}'));
    }
}
