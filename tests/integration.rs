use raminfo::{dmi, dmi_constants::*, errors::RaminfoError, meminfo, output};
use std::fs;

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
    assert!(report.contains("RAM INFO"));
    assert!(report.contains("Ranura"));
}

#[test]
fn json_report_renders_real_dmi_fixture() {
    let table = load_fixture("dmi_table.bin");
    let devices = dmi::memory_devices(&table).expect("parse real DMI table");
    let total_bytes = 8 * 1024 * 1024 * 1024;
    let refs: Vec<&dmi::MemoryDevice> = devices.iter().collect();
    let json = output::json_report(total_bytes, &refs);
    assert!(json.contains("total_system_bytes"));
    assert!(json.contains("modules"));
    assert!(json.starts_with('{'));
    assert!(json.ends_with('}'));
}

#[test]
fn meminfo_fixture_produces_usage_text_and_json_reports() {
    let meminfo = fs::read_to_string("tests/fixtures/meminfo.txt").expect("fixture");
    let usage = meminfo::memory_usage(&meminfo).expect("parse meminfo");
    assert!(usage.total_bytes > 0);
    assert!(usage.used_estimated_bytes <= usage.total_bytes);

    let text = output::usage_text_report(&usage);
    assert!(text.contains("USO DE MEMORIA"));
    let json = output::usage_json_report(&usage);
    assert!(json.contains("total_system_bytes"));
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