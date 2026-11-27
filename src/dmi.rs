use std::{collections::HashSet, fs, io, path::Path};

use serde::Serialize;

use crate::dmi_constants::*;
use crate::errors::{RaminfoError, Result};

pub(crate) const DMI_TABLE: &str = "/sys/firmware/dmi/tables/DMI";

#[derive(Debug, PartialEq, Serialize, Clone)]
#[serde(rename_all = "snake_case")]
pub(crate) struct MemoryDevice {
    pub slot_index: usize,
    #[serde(rename = "slot")]
    pub locator: Option<String>,
    #[serde(rename = "bank")]
    pub bank_locator: Option<String>,
    pub installed: bool,
    #[serde(rename = "type")]
    pub memory_type: Option<String>,
    pub form_factor: Option<String>,
    pub manufacturer: Option<String>,
    #[serde(rename = "model")]
    pub part_number: Option<String>,
    pub serial_number: Option<String>,
    #[serde(rename = "capacity_bytes")]
    pub size_bytes: Option<u64>,
    pub ranks: Option<u8>,
    pub data_width_bits: Option<u16>,
    pub total_width_bits: Option<u16>,
    #[serde(rename = "max_speed_mt_s")]
    pub speed_mt_s: Option<u32>,
    pub configured_speed_mt_s: Option<u32>,
    pub min_voltage_mv: Option<u16>,
    pub max_voltage_mv: Option<u16>,
    pub configured_voltage_mv: Option<u16>,
}

pub(crate) fn read_dmi_table(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|error| match error.kind() {
        io::ErrorKind::PermissionDenied => RaminfoError::PermissionDenied(format!(
            "no se puede leer {}: faltan permisos. Vuelve a ejecutar este programa con sudo",
            path.display()
        )),
        io::ErrorKind::NotFound => RaminfoError::NotFound(format!(
            "no existe {}. Este sistema no expone la tabla SMBIOS mediante Linux",
            path.display()
        )),
        _ => RaminfoError::from(error),
    })
}

pub(crate) fn memory_devices(table: &[u8]) -> Result<Vec<MemoryDevice>> {
    let mut offset = 0;
    let mut system_arrays = HashSet::new();
    let mut devices = Vec::new();

    while offset < table.len() {
        let header = table.get(offset..offset + 4).ok_or_else(invalid_table)?;
        let length = read_structure_length(header)?;
        if length < 4 {
            return Err(invalid_table());
        }
        let formatted_end = offset.checked_add(length).ok_or_else(invalid_table)?;
        let formatted = table.get(offset..formatted_end).ok_or_else(invalid_table)?;
        let strings_end = table[formatted_end..]
            .windows(2)
            .position(|pair| pair == [0, 0])
            .map(|position| formatted_end + position)
            .ok_or_else(invalid_table)?;

        if header[0] == SmbiosType::MEMORY_ARRAY.0 {
            if formatted.len() < MIN_MEMORY_ARRAY_LENGTH {
                return Err(invalid_table());
            }
            if formatted[OFFSET_MEMORY_ARRAY_USE] == MemoryArrayUse::SYSTEM_MEMORY.0 {
                system_arrays.insert(read_u16(formatted, 2).ok_or_else(invalid_table)?);
            }
        } else if header[0] == SmbiosType::MEMORY_DEVICE.0 {
            if formatted.len() < MIN_MEMORY_DEVICE_LENGTH {
                return Err(invalid_table());
            }
            if formatted.len() > OFFSET_MEMORY_DEVICE_TYPE
                && formatted[OFFSET_MEMORY_DEVICE_TYPE] != LOGICAL_MEMORY_TYPE
            {
                let strings: Vec<&[u8]> = if strings_end == formatted_end {
                    Vec::new()
                } else {
                    table[formatted_end..strings_end]
                        .split(|byte| *byte == 0)
                        .collect()
                };
                let array_handle = read_u16(formatted, OFFSET_MEMORY_DEVICE_ARRAY_HANDLE)
                    .ok_or_else(invalid_table)?;
                devices.push((
                    array_handle,
                    parse_memory_device(formatted, &strings, 0),
                ));
            }
        }

        offset = strings_end + 2;
        if header[0] == SmbiosType::END_OF_TABLE.0 {
            break;
        }
    }

    let devices: Vec<MemoryDevice> = devices
        .into_iter()
        .filter(|(handle, _)| system_arrays.contains(handle))
        .enumerate()
        .map(|(index, (_, mut device))| {
            device.slot_index = index + 1;
            device
        })
        .collect();

    if devices.is_empty() {
        return Err(RaminfoError::NotFound(
            "la tabla SMBIOS no contiene dispositivos de memoria del sistema".to_owned(),
        ));
    }
    Ok(devices)
}

fn invalid_table() -> RaminfoError {
    RaminfoError::InvalidData("la tabla SMBIOS está incompleta o dañada".to_owned())
}

fn parse_memory_device(data: &[u8], strings: &[&[u8]], slot_index: usize) -> MemoryDevice {
    let installed = read_u16(data, OFFSET_MEMORY_DEVICE_SIZE) != Some(0);
    let locator = dmi_string(data.get(OFFSET_MEMORY_DEVICE_LOCATOR).copied(), strings);
    let bank_locator = dmi_string(data.get(OFFSET_MEMORY_DEVICE_BANK_LOCATOR).copied(), strings);
    if !installed {
        return MemoryDevice {
            slot_index,
            locator,
            bank_locator,
            installed,
            memory_type: None,
            form_factor: None,
            manufacturer: None,
            part_number: None,
            serial_number: None,
            size_bytes: None,
            ranks: None,
            data_width_bits: None,
            total_width_bits: None,
            speed_mt_s: None,
            configured_speed_mt_s: None,
            min_voltage_mv: None,
            max_voltage_mv: None,
            configured_voltage_mv: None,
        };
    }

    let memory_type = data
        .get(OFFSET_MEMORY_DEVICE_TYPE)
        .and_then(|&code| memory_type_name(code).map(str::to_owned));

    MemoryDevice {
        slot_index,
        locator,
        bank_locator,
        installed,
        memory_type,
        form_factor: data
            .get(OFFSET_MEMORY_DEVICE_FORM_FACTOR)
            .and_then(|&code| form_factor_name(code).map(str::to_owned)),
        manufacturer: dmi_string(
            data.get(OFFSET_MEMORY_DEVICE_MANUFACTURER).copied(),
            strings,
        ),
        part_number: dmi_string(
            data.get(OFFSET_MEMORY_DEVICE_PART_NUMBER).copied(),
            strings,
        ),
        serial_number: dmi_string(
            data.get(OFFSET_MEMORY_DEVICE_SERIAL).copied(),
            strings,
        ),
        size_bytes: module_size_bytes(data),
        ranks: data
            .get(OFFSET_MEMORY_DEVICE_RANKS)
            .map(|value| value & 0x0f)
            .filter(|value| *value != 0),
        data_width_bits: known_width(read_u16(data, OFFSET_MEMORY_DEVICE_DATA_WIDTH)),
        total_width_bits: known_width(read_u16(data, OFFSET_MEMORY_DEVICE_TOTAL_WIDTH)),
        speed_mt_s: memory_speed(
            data,
            OFFSET_MEMORY_DEVICE_SPEED,
            OFFSET_MEMORY_DEVICE_EXTENDED_SPEED,
        ),
        configured_speed_mt_s: memory_speed(
            data,
            OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED,
            OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED,
        ),
        min_voltage_mv: known_voltage(read_u16(data, OFFSET_MEMORY_DEVICE_MIN_VOLTAGE)),
        max_voltage_mv: known_voltage(read_u16(data, OFFSET_MEMORY_DEVICE_MAX_VOLTAGE)),
        configured_voltage_mv: known_voltage(read_u16(data, OFFSET_MEMORY_DEVICE_CONFIGURED_VOLTAGE)),
    }
}

fn known_width(width: Option<u16>) -> Option<u16> {
    width.filter(|value| *value != UNKNOWN_WIDTH)
}

fn known_voltage(voltage: Option<u16>) -> Option<u16> {
    voltage.filter(|value| *value != UNKNOWN_VOLTAGE)
}

fn dmi_string(index: Option<u8>, strings: &[&[u8]]) -> Option<String> {
    let index = usize::from(index?);
    let bytes = strings.get(index.checked_sub(1)?)?;
    let value = String::from_utf8_lossy(bytes).trim().to_owned();
    (!value.is_empty()).then_some(value)
}

fn read_structure_length(header: &[u8]) -> Result<usize> {
    let length = usize::from(header[1]);
    if length != 0xff {
        return Ok(length);
    }
    let extended = header.get(2..4).ok_or_else(invalid_table)?;
    Ok(u16::from_le_bytes([extended[0], extended[1]]) as usize)
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn module_size_bytes(data: &[u8]) -> Option<u64> {
    let size = read_u16(data, OFFSET_MEMORY_DEVICE_SIZE)?;
    match size {
        0 | 0xffff => None,
        EXTENDED_SIZE_MARKER => read_u32(data, OFFSET_MEMORY_DEVICE_EXTENDED_SIZE)
            .filter(|size| (EXTENDED_SIZE_MARKER as u32..0x8000_0000).contains(size))
            .map(|size| u64::from(size) * 1024 * 1024),
        size if size & SIZE_UNIT_KIB != 0 => Some(u64::from(size & 0x7fff) * 1024),
        size => Some(u64::from(size) * 1024 * 1024),
    }
}

fn memory_speed(data: &[u8], offset: usize, extended_offset: usize) -> Option<u32> {
    match read_u16(data, offset)? {
        0 => None,
        0xffff => read_u32(data, extended_offset)
            .filter(|speed| (0xffff..0x8000_0000).contains(speed)),
        speed => Some(u32::from(speed)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn parses_modules_and_empty_socket() {
        let mut first = vec![0; 0x5c];
        first[4..6].copy_from_slice(&1u16.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
            .copy_from_slice(&EXTENDED_SIZE_MARKER.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_EXTENDED_SIZE..OFFSET_MEMORY_DEVICE_EXTENDED_SIZE + 4]
            .copy_from_slice(&32768u32.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_LOCATOR] = 1;
        first[OFFSET_MEMORY_DEVICE_BANK_LOCATOR] = 4;
        first[OFFSET_MEMORY_DEVICE_TYPE] = MemoryDeviceType::DDR5.0;
        first[OFFSET_MEMORY_DEVICE_FORM_FACTOR] = FormFactor::SODIMM.0;
        first[OFFSET_MEMORY_DEVICE_MANUFACTURER] = 2;
        first[OFFSET_MEMORY_DEVICE_SERIAL] = 5;
        first[OFFSET_MEMORY_DEVICE_PART_NUMBER] = 3;
        first[OFFSET_MEMORY_DEVICE_RANKS] = 2;
        first[OFFSET_MEMORY_DEVICE_TOTAL_WIDTH..OFFSET_MEMORY_DEVICE_TOTAL_WIDTH + 2]
            .copy_from_slice(&72u16.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_DATA_WIDTH..OFFSET_MEMORY_DEVICE_DATA_WIDTH + 2]
            .copy_from_slice(&64u16.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED..OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED + 2]
            .copy_from_slice(&5200u16.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_MIN_VOLTAGE..OFFSET_MEMORY_DEVICE_MIN_VOLTAGE + 2]
            .copy_from_slice(&1000u16.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_MAX_VOLTAGE..OFFSET_MEMORY_DEVICE_MAX_VOLTAGE + 2]
            .copy_from_slice(&1100u16.to_le_bytes());
        first[OFFSET_MEMORY_DEVICE_CONFIGURED_VOLTAGE..OFFSET_MEMORY_DEVICE_CONFIGURED_VOLTAGE + 2]
            .copy_from_slice(&1050u16.to_le_bytes());
        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(dmi_record(
            SmbiosType::MEMORY_DEVICE.0,
            first,
            &["DIMM_A1", "Micron", "MTC123", "BANK 0", "TEST-SERIAL"],
        ));

        let mut empty = vec![0; 0x1b];
        empty[4..6].copy_from_slice(&1u16.to_le_bytes());
        empty[OFFSET_MEMORY_DEVICE_LOCATOR] = 1;
        table.extend(dmi_record(SmbiosType::MEMORY_DEVICE.0, empty, &["DIMM_B1"]));
        table.extend(dmi_record(SmbiosType::END_OF_TABLE.0, vec![0; 4], &[]));

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].memory_type.as_deref(), Some("DDR5"));
        assert_eq!(devices[0].manufacturer.as_deref(), Some("Micron"));
        assert_eq!(devices[0].size_bytes, Some(32 * 1024 * 1024 * 1024));
        assert_eq!(devices[0].configured_speed_mt_s, Some(5200));
        assert_eq!(devices[0].bank_locator.as_deref(), Some("BANK 0"));
        assert_eq!(devices[0].form_factor.as_deref(), Some("SODIMM"));
        assert_eq!(devices[0].serial_number.as_deref(), Some("TEST-SERIAL"));
        assert_eq!(devices[0].ranks, Some(2));
        assert_eq!(devices[0].data_width_bits, Some(64));
        assert_eq!(devices[0].total_width_bits, Some(72));
        assert_eq!(devices[0].min_voltage_mv, Some(1000));
        assert_eq!(devices[0].max_voltage_mv, Some(1100));
        assert_eq!(devices[0].configured_voltage_mv, Some(1050));
        assert_eq!(devices[1].locator.as_deref(), Some("DIMM_B1"));
        assert!(!devices[1].installed);
        assert_eq!(devices[1].slot_index, 2);
        assert_eq!(devices[1].bank_locator, None);
        assert_eq!(devices[1].form_factor, None);
    }

    #[test]
    fn rejects_truncated_dmi_and_reads_extended_speed() {
        assert!(memory_devices(&[17, 0x1b, 0, 0]).is_err());
        let mut data = vec![0; 0x5c];
        data[OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED..OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED + 2]
            .copy_from_slice(&0xffffu16.to_le_bytes());
        data[OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED..OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED + 4]
            .copy_from_slice(&70000u32.to_le_bytes());
        assert_eq!(
            memory_speed(&data, OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED, OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED),
            Some(70000)
        );
        assert_eq!(
            memory_speed(
                &data[..0x5b],
                OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED,
                OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED
            ),
            None
        );
        assert_eq!(known_width(Some(UNKNOWN_WIDTH)), None);
        assert_eq!(known_voltage(Some(UNKNOWN_VOLTAGE)), None);
        assert_eq!(form_factor_name(FormFactor::NONE.0), None);
    }

    #[test]
    fn includes_only_devices_from_system_memory_arrays() {
        let mut video = vec![0; MIN_MEMORY_DEVICE_LENGTH];
        video[4..6].copy_from_slice(&2u16.to_le_bytes());
        video[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
            .copy_from_slice(&1024u16.to_le_bytes());
        video[OFFSET_MEMORY_DEVICE_LOCATOR] = 1;
        let mut system = video.clone();
        system[4..6].copy_from_slice(&1u16.to_le_bytes());

        let mut table = dmi_record(SmbiosType::MEMORY_DEVICE.0, video, &["VIDEO"]);
        table.extend(dmi_record(SmbiosType::MEMORY_DEVICE.0, system, &["DIMM_A1"]));
        table.extend(memory_array(2, 4));
        table.extend(memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0));
        table.extend(dmi_record(SmbiosType::END_OF_TABLE.0, vec![0; 4], &[]));

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].slot_index, 1);
        assert_eq!(devices[0].locator.as_deref(), Some("DIMM_A1"));

        let mut video_only = memory_array(2, 4);
        let mut video_device = vec![0; MIN_MEMORY_DEVICE_LENGTH];
        video_device[4..6].copy_from_slice(&2u16.to_le_bytes());
        video_only.extend(dmi_record(SmbiosType::MEMORY_DEVICE.0, video_device, &[]));
        assert!(memory_devices(&video_only).is_err());
        assert!(memory_devices(&dmi_record(SmbiosType::MEMORY_ARRAY.0, vec![0; 6], &[])).is_err());
    }

    #[test]
    fn rejects_invalid_extended_values() {
        let mut data = vec![0; 0x5c];
        data[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
            .copy_from_slice(&EXTENDED_SIZE_MARKER.to_le_bytes());
        data[OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED..OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED + 2]
            .copy_from_slice(&0xffffu16.to_le_bytes());
        assert_eq!(module_size_bytes(&data), None);
        assert_eq!(
            memory_speed(&data, OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED, OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED),
            None
        );

        data[OFFSET_MEMORY_DEVICE_EXTENDED_SIZE..OFFSET_MEMORY_DEVICE_EXTENDED_SIZE + 4]
            .copy_from_slice(&0x8000_8000u32.to_le_bytes());
        data[OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED..OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED + 4]
            .copy_from_slice(&0x8001_0000u32.to_le_bytes());
        assert_eq!(module_size_bytes(&data), None);
        assert_eq!(
            memory_speed(&data, OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED, OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED),
            None
        );

        data[OFFSET_MEMORY_DEVICE_EXTENDED_SIZE..OFFSET_MEMORY_DEVICE_EXTENDED_SIZE + 4]
            .copy_from_slice(&32768u32.to_le_bytes());
        data[OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED..OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED + 4]
            .copy_from_slice(&70000u32.to_le_bytes());
        assert_eq!(module_size_bytes(&data), Some(32 * 1024 * 1024 * 1024));
        assert_eq!(
            memory_speed(&data, OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED, OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED),
            Some(70000)
        );
    }
}