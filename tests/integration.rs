use raminfo::{dmi, dmi_constants::*, errors::RaminfoError, meminfo, output};
use std::{fs, process::Command};

fn load_fixture(name: &str) -> Vec<u8> {
    let path = format!("tests/fixtures/{name}");
    fs::read(&path).unwrap_or_else(|_| panic!("fixture not found: {path}"))
}

fn dmi_record(kind: u8, mut formatted: Vec<u8>, strings: &[&str]) -> Vec<u8> {
    formatted[0] = kind;
    formatted[1] = formatted.len() as u8;
    for string in strings {
        formatted.extend_from_slice(string.as_bytes());
        formatted.push(0);
    }
    formatted.push(0);
    if strings.is_empty() {
        formatted.push(0);
    }
    formatted
}

fn memory_array(handle: u16, usage: u8) -> Vec<u8> {
    let mut data = vec![0; MIN_MEMORY_ARRAY_LENGTH];
    data[2..4].copy_from_slice(&handle.to_le_bytes());
    data[OFFSET_MEMORY_ARRAY_USE] = usage;
    dmi_record(SmbiosType::MEMORY_ARRAY.0, data, &[])
}

fn installed_memory_device(array_handle: u16, locator: &str) -> Vec<u8> {
    let mut data = vec![0; MIN_MEMORY_DEVICE_LENGTH];
    data[OFFSET_MEMORY_DEVICE_ARRAY_HANDLE..OFFSET_MEMORY_DEVICE_ARRAY_HANDLE + 2]
        .copy_from_slice(&array_handle.to_le_bytes());
    data[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
        .copy_from_slice(&8192u16.to_le_bytes());
    data[OFFSET_MEMORY_DEVICE_LOCATOR] = 1;
    dmi_record(SmbiosType::MEMORY_DEVICE.0, data, &[locator])
}

fn end_of_table() -> Vec<u8> {
    dmi_record(SmbiosType::END_OF_TABLE.0, vec![0; 4], &[])
}

fn device_summary(devices: &[dmi::MemoryDevice]) -> Vec<(usize, Option<&str>, bool)> {
    devices
        .iter()
        .map(|device| (device.slot_index(), device.locator(), device.installed()))
        .collect()
}

#[test]
fn valid_empty_smbios_table_returns_not_found() {
    let result = dmi::memory_devices(&end_of_table());
    assert!(matches!(result, Err(RaminfoError::NotFound(_))));
}

#[test]
fn memory_device_with_truncated_formatted_area_returns_invalid_data() {
    let result = dmi::memory_devices(&[17, 0x1b, 0, 0]);
    assert!(matches!(result, Err(RaminfoError::InvalidData(_))));
}

#[test]
fn non_system_memory_array_returns_not_found() {
    let mut table = memory_array(1, 4);
    table.extend(end_of_table());
    let result = dmi::memory_devices(&table);
    assert!(matches!(result, Err(RaminfoError::NotFound(_))));
}

#[test]
fn real_dmi_fixture_preserves_module_order_types_and_indices() {
    let table = load_fixture("dmi_table.bin");
    let devices = dmi::memory_devices(&table).expect("parse real DMI table");
    assert_eq!(
        device_summary(&devices),
        vec![
            (1, Some("DIMM_A1"), true),
            (2, Some("DIMM_B1"), false),
        ]
    );
    assert_eq!(devices.iter().filter(|device| device.installed()).count(), 1);
    assert_eq!(devices.iter().filter(|device| !device.installed()).count(), 1);

    let installed = match &devices[0] {
        dmi::MemoryDevice::Installed(module) => module,
        dmi::MemoryDevice::Empty(_) => panic!("expected installed module"),
    };
    assert_eq!(installed.memory_type.as_deref(), Some("DDR5"));
    assert!(installed.size_bytes.is_some());
}

#[test]
fn text_report_renders_real_dmi_fixture() {
    let table = load_fixture("dmi_table.bin");
    let devices = dmi::memory_devices(&table).expect("parse real DMI table");
    let total_bytes = 8 * 1024 * 1024 * 1024;
    let refs: Vec<&dmi::MemoryDevice> = devices.iter().collect();
    let report = output::text_report(total_bytes, &refs);

    assert!(report.contains("Memoria total del sistema: 8.00 GiB"));
    assert!(report.contains("Ranura 1 (DIMM_A1)"));
    assert!(report.contains("Banco: BANK 0"));
    assert!(report.contains("Tipo: DDR5"));
    assert!(report.contains("Formato: SODIMM"));
    assert!(report.contains("Fabricante: Micron"));
    assert!(report.contains("Modelo: MTC123"));
    assert!(report.contains("Número de serie: TEST-SERIAL"));
    assert!(report.contains("Capacidad: 32.00 TiB"));
    assert!(report.contains("Ranks: 2"));
    assert!(report.contains("Ancho de datos: 64 bits"));
    assert!(report.contains("Ancho total: 72 bits"));
    assert!(report.contains("Velocidad configurada: 5200 MT/s"));
    assert!(report.contains("Voltaje configurado: 1.050 V"));
    assert!(report.contains("Ranura 2 (DIMM_B1)"));
    assert!(report.contains("Sin módulo instalado"));
}

#[test]
fn json_report_renders_real_dmi_fixture() {
    let table = load_fixture("dmi_table.bin");
    let devices = dmi::memory_devices(&table).expect("parse real DMI table");
    let total_bytes = 8 * 1024 * 1024 * 1024;
    let refs: Vec<&dmi::MemoryDevice> = devices.iter().collect();
    let json = output::json_report(total_bytes, &refs);
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON report");
    let expected = serde_json::json!({
        "total_system_bytes": 8_589_934_592u64,
        "modules": [
            {
                "slot_index": 1,
                "slot": "DIMM_A1",
                "bank": "BANK 0",
                "type": "DDR5",
                "form_factor": "SODIMM",
                "manufacturer": "Micron",
                "model": "MTC123",
                "serial_number": "TEST-SERIAL",
                "capacity_bytes": 35_184_372_088_832u64,
                "ranks": 2,
                "data_width_bits": 64,
                "total_width_bits": 72,
                "max_speed_mt_s": null,
                "configured_speed_mt_s": 5200,
                "min_voltage_mv": 1000,
                "max_voltage_mv": 1100,
                "configured_voltage_mv": 1050
            },
            {
                "slot_index": 2,
                "slot": "DIMM_B1",
                "bank": null
            }
        ]
    });
    assert_eq!(value, expected);
}

#[test]
fn meminfo_fixture_produces_usage_text_and_json_reports() {
    let meminfo = fs::read_to_string("tests/fixtures/meminfo.txt").expect("fixture");
    let usage = meminfo::memory_usage(&meminfo).expect("parse meminfo");
    assert_eq!(usage.total_bytes, 8_589_934_592);
    assert_eq!(usage.available_bytes, 4_294_967_296);
    assert_eq!(usage.used_estimated_bytes, 4_294_967_296);
    assert_eq!(usage.swap_total_bytes, 4_294_967_296);
    assert_eq!(usage.swap_free_bytes, 3_221_225_472);
    assert_eq!(usage.swap_used_bytes, 1_073_741_824);

    let text = output::usage_text_report(&usage);
    assert!(text.contains("RAM total: 8.00 GiB"));
    assert!(text.contains("RAM disponible (estimada): 4.00 GiB"));
    assert!(text.contains("RAM usada (estimada): 4.00 GiB"));
    assert!(text.contains("Swap total: 4.00 GiB"));
    assert!(text.contains("Swap libre: 3.00 GiB"));
    assert!(text.contains("Swap usada: 1.00 GiB"));

    let json = output::usage_json_report(&usage);
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid usage JSON");
    let expected = serde_json::json!({
        "total_system_bytes": 8_589_934_592u64,
        "available_bytes": 4_294_967_296u64,
        "used_estimated_bytes": 4_294_967_296u64,
        "swap_total_bytes": 4_294_967_296u64,
        "swap_free_bytes": 3_221_225_472u64,
        "swap_used_bytes": 1_073_741_824u64
    });
    assert_eq!(value, expected);
}

#[test]
fn mixed_slots_preserve_order_and_exclude_devices_without_system_array() {
    let table = load_fixture("mixed_slots.bin");
    let devices = dmi::memory_devices(&table).expect("parse mixed slots");
    assert_eq!(
        device_summary(&devices),
        vec![
            (1, Some("Slot1"), true),
            (2, Some("Slot2"), false),
            (3, Some("Slot3"), false),
        ]
    );
    assert_eq!(devices.iter().filter(|device| device.installed()).count(), 1);
    assert_eq!(devices.iter().filter(|device| !device.installed()).count(), 2);
    assert!(!devices.iter().any(|device| device.locator() == Some("Slot4")));
}

#[test]
fn memory_device_without_double_nul_terminator_returns_invalid_data() {
    let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
    table.extend(installed_memory_device(1, "DIMM_A1"));
    table.pop();

    let result = dmi::memory_devices(&table);
    assert!(matches!(result, Err(RaminfoError::InvalidData(_))));
}

#[test]
fn multiple_system_arrays_preserve_module_order_types_and_indices() {
    let table = load_fixture("multi_array.bin");
    let devices = dmi::memory_devices(&table).expect("parse multi-array");
    assert_eq!(
        device_summary(&devices),
        vec![
            (1, Some("DIMM_A1"), true),
            (2, Some("DIMM_B1"), true),
        ]
    );
    assert_eq!(devices.iter().filter(|device| device.installed()).count(), 2);
    assert_eq!(devices.iter().filter(|device| !device.installed()).count(), 0);
}

#[test]
fn empty_system_array_fixture_returns_not_found() {
    let table = load_fixture("empty_system_array.bin");
    let result = dmi::memory_devices(&table);
    assert!(matches!(result, Err(RaminfoError::NotFound(_))));
}

#[test]
fn executable_help_succeeds_and_documents_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_raminfo"))
        .arg("--help")
        .output()
        .expect("run raminfo --help");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 help");
    assert!(stdout.contains("Uso: raminfo"));
    assert!(stdout.contains("--usage"));
    assert!(stdout.contains("--slot NOMBRE"));
}

#[test]
fn executable_rejects_unknown_options_with_exit_code_one() {
    let output = Command::new(env!("CARGO_BIN_EXE_raminfo"))
        .arg("--opcion-inexistente")
        .output()
        .expect("run raminfo with invalid option");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 error");
    assert!(stderr.contains("Error: Entrada inválida: opción desconocida"));
    assert!(stderr.contains("--opcion-inexistente"));
}

#[test]
fn executable_usage_succeeds_without_smbios_access() {
    let output = Command::new(env!("CARGO_BIN_EXE_raminfo"))
        .arg("--usage")
        .output()
        .expect("run raminfo --usage");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 usage");
    assert!(stdout.contains("USO DE MEMORIA"));
    assert!(stdout.contains("RAM total:"));
    assert!(stdout.contains("Swap usada:"));
}