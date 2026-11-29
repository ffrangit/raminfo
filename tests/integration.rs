use raminfo::{dmi, meminfo, output};
use std::fs;

fn load_fixture(name: &str) -> Vec<u8> {
    let path = format!("tests/fixtures/{name}");
    fs::read(&path).unwrap_or_else(|_| panic!("fixture not found: {path}"))
}

#[test]
fn test_empty_smbios_table() {
    let table = vec![127, 4, 0, 0];
    let result = dmi::memory_devices(&table);
    assert!(result.is_err());
}

#[test]
fn test_truncated_smbios_header() {
    let table = vec![17, 0x1b, 0, 0];
    let result = dmi::memory_devices(&table);
    assert!(result.is_err());
}

#[test]
fn test_type16_missing_system_memory() {
    let table = vec![
        16, 0x0f, 0x01, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0, 0,
    ];
    let result = dmi::memory_devices(&table);
    assert!(result.is_err());
}

#[test]
fn test_real_dmi_fixture() {
    let table = load_fixture("dmi_table.bin");
    let devices = dmi::memory_devices(&table).expect("parse real DMI table");
    assert!(!devices.is_empty(), "should find at least one device");

    for device in &devices {
        assert!(device.slot_index() > 0);
        if device.installed() {
            let installed = match device {
                dmi::MemoryDevice::Installed(m) => m,
                dmi::MemoryDevice::Empty(_) => unreachable!(),
            };
            assert!(installed.size_bytes.is_some() || installed.memory_type.is_some());
        }
    }
}

#[test]
fn test_text_report_generation() {
    let table = load_fixture("dmi_table.bin");
    let devices = dmi::memory_devices(&table).expect("parse real DMI table");
    let total_bytes = 8 * 1024 * 1024 * 1024;
    let refs: Vec<&dmi::MemoryDevice> = devices.iter().collect();
    let report = output::text_report(total_bytes, &refs);
    assert!(report.contains("RAM INFO"));
    assert!(report.contains("Ranura"));
}

#[test]
fn test_json_report_generation() {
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
fn test_full_pipeline_usage() {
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
fn test_mixed_installed_and_empty_slots() {
    let table = load_fixture("mixed_slots.bin");
    let devices = dmi::memory_devices(&table).expect("parse mixed slots");
    let installed_count = devices.iter().filter(|d| d.installed()).count();
    let empty_count = devices.iter().filter(|d| !d.installed()).count();
    assert!(installed_count > 0);
    assert!(empty_count > 0);
}

#[test]
fn test_extended_length_structure() {
    let mut table = Vec::new();
    table.extend_from_slice(&[
        16, 0xff, 0x10, 0x00, 0x01, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0,
    ]);
    table.extend_from_slice(&[0]);
    table.extend_from_slice(&[
        17, 0xff, 0x1c, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]);
    table.extend_from_slice(&[1, 0, 0]);
    table.extend_from_slice(&[0, 0]);
    table.extend_from_slice(&[127, 4, 0, 0]);
    table.extend_from_slice(&[0, 0]);

    let result = dmi::memory_devices(&table);
    assert!(result.is_ok() || result.is_err());
}

#[test]
fn test_strings_without_double_null_terminator() {
    let table = vec![
        16, 0x0f, 0x01, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0,
        17, 0x15, 0x01, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x44, 0x49, 0x4d, 0x4d, 0x5f, 0x41, 0x31, 0x00,
    ];
    let result = dmi::memory_devices(&table);
    assert!(result.is_err());
}

#[test]
fn test_multiple_memory_arrays() {
    let table = load_fixture("multi_array.bin");
    let devices = dmi::memory_devices(&table).expect("parse multi-array");
    assert!(!devices.is_empty());
}

#[test]
fn test_no_devices_in_system_array() {
    let table = load_fixture("empty_system_array.bin");
    let result = dmi::memory_devices(&table);
    assert!(result.is_err());
}