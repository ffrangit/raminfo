use std::{
    collections::HashSet,
    fs,
    io::{self, Read},
    path::Path,
};

use serde::Serialize;

use crate::dmi_constants::*;
use crate::errors::{RaminfoError, Result, escape_terminal_text};

pub const DMI_TABLE: &str = "/sys/firmware/dmi/tables/DMI";
pub const SMBIOS_ENTRY_POINT: &str = "/sys/firmware/dmi/tables/smbios_entry_point";
const MAX_DMI_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, PartialEq, Clone)]
pub enum MemoryDevice {
    Installed(InstalledModule),
    Empty(EmptySlot),
}

#[derive(Debug, PartialEq, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct InstalledModule {
    pub slot_index: usize,
    #[serde(rename = "slot")]
    pub locator: Option<String>,
    #[serde(rename = "bank")]
    pub bank_locator: Option<String>,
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

#[derive(Debug, PartialEq, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct EmptySlot {
    pub slot_index: usize,
    #[serde(rename = "slot")]
    pub locator: Option<String>,
    #[serde(rename = "bank")]
    pub bank_locator: Option<String>,
}

impl MemoryDevice {
    pub fn slot_index(&self) -> usize {
        match self {
            MemoryDevice::Installed(m) => m.slot_index,
            MemoryDevice::Empty(m) => m.slot_index,
        }
    }

    pub fn locator(&self) -> Option<&str> {
        match self {
            MemoryDevice::Installed(m) => m.locator.as_deref(),
            MemoryDevice::Empty(m) => m.locator.as_deref(),
        }
    }

    #[allow(dead_code)]
    pub fn bank_locator(&self) -> Option<&str> {
        match self {
            MemoryDevice::Installed(m) => m.bank_locator.as_deref(),
            MemoryDevice::Empty(m) => m.bank_locator.as_deref(),
        }
    }

    pub fn installed(&self) -> bool {
        matches!(self, MemoryDevice::Installed(_))
    }
}

impl Serialize for MemoryDevice {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            MemoryDevice::Installed(m) => m.serialize(serializer),
            MemoryDevice::Empty(m) => m.serialize(serializer),
        }
    }
}

/// Reads a DMI file up to 16 MiB and rejects larger inputs.
pub fn read_dmi_table(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_DMI_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|source| {
            let path = path.to_string_lossy();
            let path = escape_terminal_text(&path);
            let context = match source.kind() {
                io::ErrorKind::PermissionDenied => format!(
                    "no se puede leer {path}: faltan permisos. Vuelve a ejecutar este programa con sudo"
                ),
                io::ErrorKind::NotFound => {
                    format!("no existe {path}. Este sistema no expone la tabla SMBIOS mediante Linux")
                }
                _ => format!("no se puede leer {path}"),
            };
            RaminfoError::Io {
                context: Some(context),
                source,
            }
        })?;
    if bytes.len() > MAX_DMI_BYTES {
        return Err(RaminfoError::InvalidData(format!(
            "{} supera el límite de lectura SMBIOS de {MAX_DMI_BYTES} bytes",
            escape_terminal_text(&path.to_string_lossy())
        )));
    }
    Ok(bytes)
}

enum TableBoundary {
    Unspecified,
    Counted { max_length: usize, count: usize },
    EndMarker { max_length: usize },
}

fn table_boundary(entry_point: &[u8]) -> Option<TableBoundary> {
    if entry_point.starts_with(b"_SM3_") {
        let length = usize::from(*entry_point.get(6)?);
        let header = entry_point.get(..length)?;
        if length < 0x18 || !valid_checksum(header) {
            return None;
        }
        let max_length = usize::try_from(read_u32(header, 0x0c)?).ok()?;
        return Some(TableBoundary::EndMarker { max_length });
    }

    let (dmi_header, has_complete_dmi_header) = if entry_point.starts_with(b"_SM_") {
        let length = usize::from(*entry_point.get(5)?);
        let header = entry_point.get(..length)?;
        if length < 0x1e || !valid_checksum(header) {
            return None;
        }
        // Linux can expose the 30-byte SMBIOS 2.1 entry point without the final BCD byte.
        (&header[0x10..], length > 0x1e)
    } else {
        (entry_point, true)
    };
    if !dmi_header.starts_with(b"_DMI_")
        || (has_complete_dmi_header && !dmi_header.get(..0x0f).is_some_and(valid_checksum))
    {
        return None;
    }
    Some(TableBoundary::Counted {
        max_length: usize::from(read_u16(dmi_header, 0x06)?),
        count: usize::from(read_u16(dmi_header, 0x0c)?),
    })
}

fn valid_checksum(bytes: &[u8]) -> bool {
    bytes.iter().copied().fold(0u8, u8::wrapping_add) == 0
}

struct Structure<'a> {
    kind: u8,
    handle: u16,
    formatted: &'a [u8],
    strings: &'a [u8],
}

fn read_structure(table: &[u8], offset: usize) -> Result<(Structure<'_>, usize)> {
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
    let structure = Structure {
        kind: header[0],
        handle: read_u16(header, 2).ok_or_else(invalid_table)?,
        formatted,
        strings: &table[formatted_end..strings_end],
    };
    Ok((structure, strings_end + 2))
}

/// Parses raw structures without requiring entry-point metadata or an end marker.
pub fn memory_devices(table: &[u8]) -> Result<Vec<MemoryDevice>> {
    parse_memory_devices(table, TableBoundary::Unspecified)
}

/// Checks that the table is complete according to its SMBIOS entry point.
pub fn memory_devices_with_entry_point(
    table: &[u8],
    entry_point: &[u8],
) -> Result<Vec<MemoryDevice>> {
    let boundary = table_boundary(entry_point).ok_or_else(|| {
        RaminfoError::InvalidData(
            "el punto de entrada SMBIOS es inválido o está incompleto".to_owned(),
        )
    })?;
    parse_memory_devices(table, boundary)
}

fn parse_memory_devices(table: &[u8], boundary: TableBoundary) -> Result<Vec<MemoryDevice>> {
    let max_length = match boundary {
        TableBoundary::Counted { max_length, .. } | TableBoundary::EndMarker { max_length } => {
            max_length
        }
        TableBoundary::Unspecified => table.len(),
    };
    if table.len() > max_length {
        return Err(RaminfoError::InvalidData(
            "la tabla SMBIOS supera la longitud declarada en el punto de entrada".to_owned(),
        ));
    }

    let mut system_arrays = HashSet::new();
    let mut devices = Vec::new();
    let mut offset = 0;
    let mut structure_count = 0;
    let mut valid_end_marker = false;

    while offset < table.len() {
        let (structure, next_offset) = read_structure(table, offset)?;
        offset = next_offset;
        structure_count += 1;
        // Counted tables can contain structures after type 127 on some systems.
        if structure.kind == SmbiosType::END_OF_TABLE.0
            && !matches!(boundary, TableBoundary::Counted { .. })
        {
            valid_end_marker = structure.formatted.len() == 4 && structure.strings.is_empty();
            break;
        }
        if structure.kind == SmbiosType::MEMORY_ARRAY.0 {
            if structure.formatted.len() < MIN_MEMORY_ARRAY_LENGTH {
                return Err(invalid_table());
            }
            if structure.formatted[OFFSET_MEMORY_ARRAY_USE] == MemoryArrayUse::SYSTEM_MEMORY.0 {
                system_arrays.insert(structure.handle);
            }
        } else if structure.kind == SmbiosType::MEMORY_DEVICE.0 {
            if structure.formatted.len() < MIN_MEMORY_DEVICE_LENGTH {
                return Err(invalid_table());
            }
            if structure.formatted.len() > OFFSET_MEMORY_DEVICE_TYPE
                && structure.formatted[OFFSET_MEMORY_DEVICE_TYPE] != LOGICAL_MEMORY_TYPE
            {
                let array_handle = read_u16(
                    structure.formatted,
                    OFFSET_MEMORY_DEVICE_ARRAY_HANDLE,
                )
                .ok_or_else(invalid_table)?;
                devices.push((array_handle, structure.formatted, structure.strings));
            }
        }
    }

    match boundary {
        TableBoundary::Counted { count, .. } if structure_count != count => {
            return Err(RaminfoError::InvalidData(format!(
                "la tabla SMBIOS contiene {structure_count} estructuras y el punto de entrada declara {count}"
            )));
        }
        TableBoundary::EndMarker { .. } if !valid_end_marker => {
            return Err(RaminfoError::InvalidData(
                "la tabla SMBIOS no contiene un marcador de fin de tabla válido".to_owned(),
            ));
        }
        _ => {}
    }

    let devices: Vec<MemoryDevice> = devices
        .into_iter()
        .filter(|(handle, _, _)| system_arrays.contains(handle))
        .enumerate()
        .map(|(index, (_, data, strings))| parse_memory_device(data, strings, index + 1))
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

fn parse_memory_device(data: &[u8], strings: &[u8], slot_index: usize) -> MemoryDevice {
    let installed = read_u16(data, OFFSET_MEMORY_DEVICE_SIZE) != Some(0);
    let locator = dmi_string(data.get(OFFSET_MEMORY_DEVICE_LOCATOR).copied(), strings);
    let bank_locator = dmi_string(data.get(OFFSET_MEMORY_DEVICE_BANK_LOCATOR).copied(), strings);

    if !installed {
        return MemoryDevice::Empty(EmptySlot {
            slot_index,
            locator,
            bank_locator,
        });
    }

    let memory_type = data
        .get(OFFSET_MEMORY_DEVICE_TYPE)
        .and_then(|&code| memory_type_name(code).map(str::to_owned));

    MemoryDevice::Installed(InstalledModule {
        slot_index,
        locator,
        bank_locator,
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
    })
}

fn known_width(width: Option<u16>) -> Option<u16> {
    width.filter(|value| *value != UNKNOWN_WIDTH)
}

fn known_voltage(voltage: Option<u16>) -> Option<u16> {
    voltage.filter(|value| *value != UNKNOWN_VOLTAGE)
}

fn dmi_string(index: Option<u8>, strings: &[u8]) -> Option<String> {
    let index = usize::from(index?);
    let bytes = strings
        .split(|byte| *byte == 0)
        .nth(index.checked_sub(1)?)?;
    let value = String::from_utf8_lossy(bytes).trim().to_owned();
    (!value.is_empty()).then_some(value)
}

pub fn read_structure_length(header: &[u8]) -> Result<usize> {
    if header.len() < 4 {
        return Err(invalid_table());
    }
    let length = header.get(1).copied().ok_or_else(invalid_table)?;
    Ok(usize::from(length))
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

        let installed = match &devices[0] {
            MemoryDevice::Installed(m) => m,
            MemoryDevice::Empty(_) => panic!("expected installed"),
        };
        assert_eq!(installed.memory_type.as_deref(), Some("DDR5"));
        assert_eq!(installed.manufacturer.as_deref(), Some("Micron"));
        assert_eq!(installed.size_bytes, Some(32 * 1024 * 1024 * 1024));
        assert_eq!(installed.configured_speed_mt_s, Some(5200));
        assert_eq!(installed.bank_locator.as_deref(), Some("BANK 0"));
        assert_eq!(installed.form_factor.as_deref(), Some("SODIMM"));
        assert_eq!(installed.serial_number.as_deref(), Some("TEST-SERIAL"));
        assert_eq!(installed.ranks, Some(2));
        assert_eq!(installed.data_width_bits, Some(64));
        assert_eq!(installed.total_width_bits, Some(72));
        assert_eq!(installed.min_voltage_mv, Some(1000));
        assert_eq!(installed.max_voltage_mv, Some(1100));
        assert_eq!(installed.configured_voltage_mv, Some(1050));

        let empty_slot = match &devices[1] {
            MemoryDevice::Empty(m) => m,
            MemoryDevice::Installed(_) => panic!("expected empty"),
        };
        assert_eq!(empty_slot.locator.as_deref(), Some("DIMM_B1"));
        assert_eq!(empty_slot.slot_index, 2);
        assert_eq!(empty_slot.bank_locator, None);
    }

    #[test]
    fn truncated_memory_device_returns_invalid_data() {
        assert!(matches!(
            memory_devices(&[17, 0x1b, 0, 0]),
            Err(RaminfoError::InvalidData(_))
        ));
    }

    #[test]
    fn reads_extended_configured_speed_and_filters_unknown_values() {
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
        assert_eq!(form_factor_name(FormFactor::UNKNOWN.0), None);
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
        assert_eq!(devices[0].slot_index(), 1);
        assert_eq!(devices[0].locator(), Some("DIMM_A1"));
    }

    #[test]
    fn devices_without_system_memory_array_return_not_found() {
        let mut table = memory_array(2, 4);
        let mut video_device = vec![0; MIN_MEMORY_DEVICE_LENGTH];
        video_device[4..6].copy_from_slice(&2u16.to_le_bytes());
        table.extend(dmi_record(SmbiosType::MEMORY_DEVICE.0, video_device, &[]));
        table.extend(dmi_record(
            SmbiosType::END_OF_TABLE.0,
            vec![0; 4],
            &[],
        ));

        assert!(matches!(
            memory_devices(&table),
            Err(RaminfoError::NotFound(_))
        ));
    }

    #[test]
    fn short_memory_array_returns_invalid_data() {
        let mut table = dmi_record(SmbiosType::MEMORY_ARRAY.0, vec![0; 6], &[]);
        table.extend(dmi_record(
            SmbiosType::END_OF_TABLE.0,
            vec![0; 4],
            &[],
        ));

        assert!(matches!(
            memory_devices(&table),
            Err(RaminfoError::InvalidData(_))
        ));
    }

    #[test]
    fn reads_255_byte_structure_without_losing_alignment() {
        let mut oem = vec![0; 255];
        oem[2..4].copy_from_slice(&1u16.to_le_bytes());
        let mut table = dmi_record(0x80, oem, &[]);
        table.extend(memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0));

        let mut module = vec![0; MIN_MEMORY_DEVICE_LENGTH];
        module[4..6].copy_from_slice(&1u16.to_le_bytes());
        module[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
            .copy_from_slice(&8192u16.to_le_bytes());
        module[OFFSET_MEMORY_DEVICE_LOCATOR] = 1;
        table.extend(dmi_record(
            SmbiosType::MEMORY_DEVICE.0,
            module,
            &["DIMM_A1"],
        ));
        table.extend(dmi_record(
            SmbiosType::END_OF_TABLE.0,
            vec![0; 4],
            &[],
        ));

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].slot_index(), 1);
        assert_eq!(devices[0].locator(), Some("DIMM_A1"));
        assert!(devices[0].installed());
    }

    #[test]
    fn rejects_incomplete_structure_headers() {
        for header in [&[][..], &[17][..], &[17, 255][..]] {
            assert!(matches!(
                read_structure_length(header),
                Err(RaminfoError::InvalidData(_))
            ));
        }
        assert_eq!(read_structure_length(&[17, 255, 0, 0]).unwrap(), 255);
    }

    #[test]
    fn missing_dmi_table_preserves_io_source() {
        let error = read_dmi_table(Path::new("/no-existe/raminfo/dmi-table")).unwrap_err();
        let RaminfoError::Io {
            context: Some(context),
            source,
        } = error
        else {
            panic!("expected contextual I/O error");
        };
        assert_eq!(source.kind(), io::ErrorKind::NotFound);
        assert!(context.contains("no existe"));
    }

    #[test]
    fn dmi_read_limit_accepts_exact_size_and_rejects_one_extra_byte() {
        let path = std::env::temp_dir().join(format!(
            "raminfo\ndmi-{}-{:016x}",
            std::process::id(),
            fastrand::u64(..)
        ));
        let file = fs::File::create_new(&path).unwrap();
        file.set_len(MAX_DMI_BYTES as u64).unwrap();
        let exact_size = read_dmi_table(&path).map(|bytes| bytes.len());

        file.set_len(MAX_DMI_BYTES as u64 + 1).unwrap();
        let oversized = read_dmi_table(&path);
        fs::remove_file(&path).unwrap();

        assert_eq!(exact_size.unwrap(), MAX_DMI_BYTES);
        let Err(RaminfoError::InvalidData(message)) = oversized else {
            panic!("expected DMI read limit error");
        };
        assert!(message.contains(&format!("{MAX_DMI_BYTES} bytes")));
        assert!(message.contains(r"raminfo\ndmi-"));
        assert!(!message.contains('\n'));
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

    #[test]
    fn minimum_length_memory_device_omits_unavailable_fields() {
        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(installed_memory_device(1, "DIMM_MIN"));
        table.extend(end_of_table());

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 1);
        let MemoryDevice::Installed(module) = &devices[0] else {
            panic!("expected installed module");
        };
        assert_eq!(module.locator.as_deref(), Some("DIMM_MIN"));
        assert_eq!(module.size_bytes, Some(8192 * 1024 * 1024));
        assert_eq!(module.ranks, None);
        assert_eq!(module.speed_mt_s, None);
        assert_eq!(module.configured_speed_mt_s, None);
        assert_eq!(module.manufacturer, None);
    }

    #[test]
    fn logical_memory_devices_are_excluded_without_slot_gaps() {
        let mut logical = vec![0; MIN_MEMORY_DEVICE_LENGTH];
        logical[OFFSET_MEMORY_DEVICE_ARRAY_HANDLE..OFFSET_MEMORY_DEVICE_ARRAY_HANDLE + 2]
            .copy_from_slice(&1u16.to_le_bytes());
        logical[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
            .copy_from_slice(&1024u16.to_le_bytes());
        logical[OFFSET_MEMORY_DEVICE_TYPE] = LOGICAL_MEMORY_TYPE;
        logical[OFFSET_MEMORY_DEVICE_LOCATOR] = 1;

        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(dmi_record(
            SmbiosType::MEMORY_DEVICE.0,
            logical,
            &["LOGICAL"],
        ));
        table.extend(installed_memory_device(1, "DIMM_A1"));
        table.extend(end_of_table());

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].slot_index(), 1);
        assert_eq!(devices[0].locator(), Some("DIMM_A1"));
    }

    #[test]
    fn records_after_end_of_table_are_ignored() {
        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(installed_memory_device(1, "BEFORE_EOT"));
        table.extend(end_of_table());
        table.extend(installed_memory_device(1, "AFTER_EOT"));

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].locator(), Some("BEFORE_EOT"));
    }

    #[test]
    fn table_without_end_of_table_is_accepted() {
        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(installed_memory_device(1, "DIMM_A1"));

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].locator(), Some("DIMM_A1"));
    }

    fn set_checksum(header: &mut [u8], offset: usize) {
        header[offset] = 0;
        header[offset] = 0u8.wrapping_sub(header.iter().copied().fold(0, u8::wrapping_add));
    }

    fn entry_point_32(max_length: usize, count: u16) -> [u8; 0x1f] {
        let mut header = [0; 0x1f];
        header[..4].copy_from_slice(b"_SM_");
        header[5] = 0x1f;
        header[6..8].copy_from_slice(&[2, 8]);
        header[0x10..0x15].copy_from_slice(b"_DMI_");
        header[0x16..0x18].copy_from_slice(&u16::try_from(max_length).unwrap().to_le_bytes());
        header[0x1c..0x1e].copy_from_slice(&count.to_le_bytes());
        header[0x1e] = 0x28;
        set_checksum(&mut header[0x10..], 5);
        set_checksum(&mut header, 4);
        header
    }

    fn entry_point_64(max_length: usize) -> [u8; 0x18] {
        let mut header = [0; 0x18];
        header[..5].copy_from_slice(b"_SM3_");
        header[6..10].copy_from_slice(&[0x18, 3, 9, 0]);
        header[0x0a] = 1;
        header[0x0c..0x10].copy_from_slice(&u32::try_from(max_length).unwrap().to_le_bytes());
        set_checksum(&mut header, 5);
        header
    }

    #[test]
    fn counted_table_requires_all_declared_records_within_the_length() {
        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(installed_memory_device(1, "DIMM_A1"));
        let first_device_end = table.len();
        table.extend(end_of_table());
        table.extend(installed_memory_device(1, "DIMM_B1"));

        // Linux may trim unused space once it reaches the declared structure count.
        let header = entry_point_32(table.len() + 16, 4);
        let devices = memory_devices_with_entry_point(&table, &header).unwrap();
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[1].locator(), Some("DIMM_B1"));
        assert!(matches!(
            memory_devices_with_entry_point(&table[..first_device_end], &header),
            Err(RaminfoError::InvalidData(message)) if message.contains("declara 4")
        ));
        for header in [
            entry_point_32(table.len(), 3),
            entry_point_32(table.len() - 1, 4),
        ] {
            assert!(matches!(
                memory_devices_with_entry_point(&table, &header),
                Err(RaminfoError::InvalidData(_))
            ));
        }
    }

    #[test]
    fn accepts_legacy_dmi_and_short_smbios_21_entry_points() {
        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(installed_memory_device(1, "DIMM_A1"));
        let expected = memory_devices(&table).unwrap();
        let mut header = entry_point_32(table.len(), 2);

        assert_eq!(
            memory_devices_with_entry_point(&table, &header[0x10..]).unwrap(),
            expected
        );

        header[5] = 0x1e;
        header[7] = 1;
        set_checksum(&mut header[..0x1e], 4);
        assert_eq!(
            memory_devices_with_entry_point(&table, &header[..0x1e]).unwrap(),
            expected
        );
    }

    #[test]
    fn smbios3_requires_a_complete_end_marker_within_its_bound() {
        let mut table = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        table.extend(installed_memory_device(1, "DIMM_A1"));
        let marker_start = table.len();
        table.extend(end_of_table());
        let header = entry_point_64(table.len() + 16);
        let devices = memory_devices_with_entry_point(&table, &header).unwrap();
        assert_eq!(devices.len(), 1);

        for size in [marker_start, table.len() - 1] {
            assert!(matches!(
                memory_devices_with_entry_point(&table[..size], &header),
                Err(RaminfoError::InvalidData(_))
            ));
        }
        assert!(matches!(
            memory_devices_with_entry_point(&table, &entry_point_64(table.len() - 1)),
            Err(RaminfoError::InvalidData(_))
        ));

        table.truncate(marker_start);
        table.extend(dmi_record(SmbiosType::END_OF_TABLE.0, vec![0; 4], &["extra"]));
        assert!(matches!(
            memory_devices_with_entry_point(&table, &header),
            Err(RaminfoError::InvalidData(message)) if message.contains("marcador")
        ));
    }

    #[test]
    fn rejects_incomplete_or_corrupt_entry_points() {
        let table = end_of_table();
        let mut header_32 = entry_point_32(table.len(), 1);
        // Keep the outer checksum valid to isolate the intermediate checksum.
        header_32[0x18] ^= 1;
        set_checksum(&mut header_32, 4);
        let mut header_64 = entry_point_64(table.len());
        header_64[5] ^= 1;
        for header in [&header_32[..], &header_64[..], b"_SM3_", b"_DMI_", b"other"] {
            assert!(matches!(
                memory_devices_with_entry_point(&table, header),
                Err(RaminfoError::InvalidData(message)) if message.contains("punto de entrada")
            ));
        }
    }

    #[test]
    fn dmi_strings_reject_zero_and_out_of_range_indices() {
        let strings = b"DIMM_A1\0BANK 0";
        assert_eq!(dmi_string(Some(0), strings), None);
        assert_eq!(dmi_string(Some(3), strings), None);
        assert_eq!(dmi_string(Some(2), strings).as_deref(), Some("BANK 0"));
    }

    #[test]
    fn module_sizes_cover_normal_kib_unknown_and_zero_values() {
        let mut data = vec![0; 0x5c];
        let cases = [
            (8192, Some(8192_u64 * 1024 * 1024)),
            (SIZE_UNIT_KIB | 512, Some(512 * 1024)),
            (0xffff, None),
            (SIZE_UNIT_KIB, Some(0)),
        ];
        for (size, expected) in cases {
            data[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
                .copy_from_slice(&size.to_le_bytes());
            assert_eq!(module_size_bytes(&data), expected);
        }
    }

    #[test]
    fn maximum_speed_supports_normal_and_extended_values() {
        let mut data = vec![0; 0x5c];
        data[OFFSET_MEMORY_DEVICE_SPEED..OFFSET_MEMORY_DEVICE_SPEED + 2]
            .copy_from_slice(&3200u16.to_le_bytes());
        assert_eq!(
            memory_speed(
                &data,
                OFFSET_MEMORY_DEVICE_SPEED,
                OFFSET_MEMORY_DEVICE_EXTENDED_SPEED,
            ),
            Some(3200)
        );

        data[OFFSET_MEMORY_DEVICE_SPEED..OFFSET_MEMORY_DEVICE_SPEED + 2]
            .copy_from_slice(&0xffffu16.to_le_bytes());
        data[OFFSET_MEMORY_DEVICE_EXTENDED_SPEED..OFFSET_MEMORY_DEVICE_EXTENDED_SPEED + 4]
            .copy_from_slice(&70000u32.to_le_bytes());
        assert_eq!(
            memory_speed(
                &data,
                OFFSET_MEMORY_DEVICE_SPEED,
                OFFSET_MEMORY_DEVICE_EXTENDED_SPEED,
            ),
            Some(70000)
        );

        data[OFFSET_MEMORY_DEVICE_SPEED..OFFSET_MEMORY_DEVICE_SPEED + 2]
            .copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(
            memory_speed(
                &data,
                OFFSET_MEMORY_DEVICE_SPEED,
                OFFSET_MEMORY_DEVICE_EXTENDED_SPEED,
            ),
            None
        );
    }

    #[test]
    fn ranks_are_masked_and_zero_means_unreported() {
        let mut data = vec![0; 0x5c];
        data[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
            .copy_from_slice(&8192u16.to_le_bytes());
        data[OFFSET_MEMORY_DEVICE_RANKS] = 0x82;
        let MemoryDevice::Installed(module) = parse_memory_device(&data, b"", 1) else {
            panic!("expected installed module");
        };
        assert_eq!(module.ranks, Some(2));

        data[OFFSET_MEMORY_DEVICE_RANKS] = 0;
        let MemoryDevice::Installed(module) = parse_memory_device(&data, b"", 1) else {
            panic!("expected installed module");
        };
        assert_eq!(module.ranks, None);
    }

    #[test]
    fn end_of_table_without_double_nul_returns_invalid_data() {
        assert!(matches!(
            memory_devices(&[127, 4, 0, 0]),
            Err(RaminfoError::InvalidData(_))
        ));
    }

    #[test]
    fn mutated_smbios_tables_never_panic_and_keep_slot_indices_sequential() {
        const SEED: u64 = 0x5eed_c0de;
        println!("SMBIOS mutation seed: {SEED}");
        let mut rng = fastrand::Rng::with_seed(SEED);
        let mut base = memory_array(1, MemoryArrayUse::SYSTEM_MEMORY.0);
        let first_device = base.len();
        base.extend(installed_memory_device(1, "DIMM_A1"));
        let second_device = base.len();
        base.extend(installed_memory_device(1, "DIMM_B1"));
        let end = base.len();
        base.extend(end_of_table());
        let records = [0, first_device, second_device, end];
        let devices = [first_device, second_device];

        for _ in 0..1000 {
            let mut table = base.clone();
            match rng.usize(0..5) {
                0 => {
                    let length = rng.usize(0..=table.len());
                    table.truncate(length);
                }
                1 => {
                    let offset = records[rng.usize(0..records.len())];
                    table[offset + 1] = rng.u8(..);
                }
                2 => {
                    let offset = records[rng.usize(0..records.len())];
                    let handle = rng.u16(..).to_le_bytes();
                    table[offset + 2..offset + 4].copy_from_slice(&handle);
                }
                3 => {
                    let terminator = end + 4 + rng.usize(0..2);
                    table[terminator] = 1;
                }
                4 => {
                    let offset = devices[rng.usize(0..devices.len())];
                    table[offset + OFFSET_MEMORY_DEVICE_LOCATOR] = rng.u8(..);
                }
                _ => unreachable!(),
            }

            let result = std::panic::catch_unwind(|| memory_devices(&table));
            match result {
                Ok(Ok(parsed)) => {
                    for (index, device) in parsed.iter().enumerate() {
                        assert_eq!(
                            device.slot_index(),
                            index + 1,
                            "seed={SEED} input={table:?}"
                        );
                    }
                }
                Ok(Err(_)) => {}
                Err(_) => panic!("SMBIOS parser panicked: seed={SEED} input={table:?}"),
            }
        }
    }
}
