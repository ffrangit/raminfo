use std::{collections::HashSet, fs, io, path::Path};

pub(crate) const DMI_TABLE: &str = "/sys/firmware/dmi/tables/DMI";

#[derive(Debug, PartialEq)]
pub(crate) struct MemoryDevice {
    pub slot_index: usize,
    pub locator: Option<String>,
    pub bank_locator: Option<String>,
    pub installed: bool,
    pub memory_type: Option<String>,
    pub form_factor: Option<String>,
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub serial_number: Option<String>,
    pub size_bytes: Option<u64>,
    pub ranks: Option<u8>,
    pub data_width_bits: Option<u16>,
    pub total_width_bits: Option<u16>,
    pub speed_mt_s: Option<u32>,
    pub configured_speed_mt_s: Option<u32>,
    pub min_voltage_mv: Option<u16>,
    pub max_voltage_mv: Option<u16>,
    pub configured_voltage_mv: Option<u16>,
}

pub(crate) fn read_dmi_table(path: &Path) -> io::Result<Vec<u8>> {
    fs::read(path).map_err(|error| match error.kind() {
        io::ErrorKind::PermissionDenied => io::Error::new(
            error.kind(),
            format!(
                "no se puede leer {}: faltan permisos. Vuelve a ejecutar este programa con sudo",
                path.display()
            ),
        ),
        io::ErrorKind::NotFound => io::Error::new(
            error.kind(),
            format!(
                "no existe {}. Este sistema no expone la tabla SMBIOS mediante Linux",
                path.display()
            ),
        ),
        _ => io::Error::new(
            error.kind(),
            format!("no se puede leer {}: {error}", path.display()),
        ),
    })
}

pub(crate) fn memory_devices(table: &[u8]) -> io::Result<Vec<MemoryDevice>> {
    let mut offset = 0;
    let mut system_arrays = HashSet::new();
    let mut devices = Vec::new();

    while offset < table.len() {
        let header = table.get(offset..offset + 4).ok_or_else(invalid_table)?;
        let length = usize::from(header[1]);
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

        if header[0] == 16 {
            if formatted.len() < 0x0f {
                return Err(invalid_table());
            }
            if formatted[5] == 3 {
                system_arrays.insert(read_u16(formatted, 2).ok_or_else(invalid_table)?);
            }
        } else if header[0] == 17 {
            if formatted.len() < 0x15 {
                return Err(invalid_table());
            }
            // SMBIOS 0x1f identifies logical, rather than socketed, memory.
            if formatted[0x12] != 0x1f {
                let strings: Vec<&[u8]> = if strings_end == formatted_end {
                    Vec::new()
                } else {
                    table[formatted_end..strings_end]
                        .split(|byte| *byte == 0)
                        .collect()
                };
                let array_handle = read_u16(formatted, 4).ok_or_else(invalid_table)?;
                devices.push((array_handle, parse_memory_device(formatted, &strings, 0)));
            }
        }

        offset = strings_end + 2;
        if header[0] == 127 {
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
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "la tabla SMBIOS no contiene dispositivos de memoria del sistema",
        ));
    }
    Ok(devices)
}

fn invalid_table() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "la tabla SMBIOS está incompleta o dañada",
    )
}

fn parse_memory_device(data: &[u8], strings: &[&[u8]], slot_index: usize) -> MemoryDevice {
    let installed = read_u16(data, 0x0c) != Some(0);
    let locator = dmi_string(data.get(0x10).copied(), strings);
    let bank_locator = dmi_string(data.get(0x11).copied(), strings);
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

    let memory_type = match data[0x12] {
        0x12 => Some("DDR".to_owned()),
        0x13 => Some("DDR2".to_owned()),
        0x18 => Some("DDR3".to_owned()),
        0x1a => Some("DDR4".to_owned()),
        0x1e => Some("LPDDR4".to_owned()),
        0x22 => Some("DDR5".to_owned()),
        0x23 => Some("LPDDR5".to_owned()),
        0x00 | 0x02 => None,
        code => Some(format!("otro (código SMBIOS 0x{code:02X})")),
    };

    MemoryDevice {
        slot_index,
        locator,
        bank_locator,
        installed,
        memory_type,
        form_factor: form_factor(data[0x0e]),
        manufacturer: dmi_string(data.get(0x17).copied(), strings),
        part_number: dmi_string(data.get(0x1a).copied(), strings),
        serial_number: dmi_string(data.get(0x18).copied(), strings),
        size_bytes: module_size_bytes(data),
        ranks: data
            .get(0x1b)
            .map(|value| value & 0x0f)
            .filter(|value| *value != 0),
        data_width_bits: known_width(read_u16(data, 0x0a)),
        total_width_bits: known_width(read_u16(data, 0x08)),
        speed_mt_s: memory_speed(data, 0x15, 0x54),
        configured_speed_mt_s: memory_speed(data, 0x20, 0x58),
        min_voltage_mv: known_voltage(read_u16(data, 0x22)),
        max_voltage_mv: known_voltage(read_u16(data, 0x24)),
        configured_voltage_mv: known_voltage(read_u16(data, 0x26)),
    }
}

fn form_factor(code: u8) -> Option<String> {
    let name = match code {
        0x00 | 0x02 => return None,
        0x01 => "Otro",
        0x03 => "SIMM",
        0x04 => "SIP",
        0x05 => "Chip",
        0x06 => "DIP",
        0x07 => "ZIP",
        0x08 => "Tarjeta propietaria",
        0x09 => "DIMM",
        0x0a => "TSOP",
        0x0b => "Fila de chips",
        0x0c => "RIMM",
        0x0d => "SODIMM",
        0x0e => "SRIMM",
        0x0f => "FB-DIMM",
        0x10 => "Die",
        0x11 => "CAMM",
        0x12 => "CUDIMM",
        0x13 => "CSODIMM",
        _ => return Some(format!("código SMBIOS 0x{code:02X}")),
    };
    Some(name.to_owned())
}

fn known_width(width: Option<u16>) -> Option<u16> {
    width.filter(|value| *value != 0xffff)
}

fn known_voltage(voltage: Option<u16>) -> Option<u16> {
    voltage.filter(|value| *value != 0)
}

fn dmi_string(index: Option<u8>, strings: &[&[u8]]) -> Option<String> {
    let index = usize::from(index?);
    let bytes = strings.get(index.checked_sub(1)?)?;
    let value = String::from_utf8_lossy(bytes).trim().to_owned();
    (!value.is_empty()).then_some(value)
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
    let size = read_u16(data, 0x0c)?;
    match size {
        0 | 0xffff => None,
        0x7fff => read_u32(data, 0x1c)
            .filter(|size| (0x7fff..0x8000_0000).contains(size))
            .map(|size| u64::from(size) * 1024 * 1024),
        size if size & 0x8000 != 0 => Some(u64::from(size & 0x7fff) * 1024),
        size => Some(u64::from(size) * 1024 * 1024),
    }
}

fn memory_speed(data: &[u8], offset: usize, extended_offset: usize) -> Option<u32> {
    match read_u16(data, offset)? {
        0 => None,
        0xffff => {
            read_u32(data, extended_offset).filter(|speed| (0xffff..0x8000_0000).contains(speed))
        }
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
        let mut data = vec![0; 0x0f];
        data[2..4].copy_from_slice(&handle.to_le_bytes());
        data[5] = usage;
        dmi_record(16, data, &[])
    }

    #[test]
    fn parses_modules_and_empty_socket() {
        let mut first = vec![0; 0x5c];
        first[4..6].copy_from_slice(&1u16.to_le_bytes());
        first[0x0c..0x0e].copy_from_slice(&0x7fffu16.to_le_bytes());
        first[0x1c..0x20].copy_from_slice(&32768u32.to_le_bytes());
        first[0x10] = 1;
        first[0x11] = 4;
        first[0x12] = 0x22;
        first[0x0e] = 0x0d;
        first[0x17] = 2;
        first[0x18] = 5;
        first[0x1a] = 3;
        first[0x1b] = 2;
        first[0x08..0x0a].copy_from_slice(&72u16.to_le_bytes());
        first[0x0a..0x0c].copy_from_slice(&64u16.to_le_bytes());
        first[0x20..0x22].copy_from_slice(&5200u16.to_le_bytes());
        first[0x22..0x24].copy_from_slice(&1000u16.to_le_bytes());
        first[0x24..0x26].copy_from_slice(&1100u16.to_le_bytes());
        first[0x26..0x28].copy_from_slice(&1050u16.to_le_bytes());
        let mut table = memory_array(1, 3);
        table.extend(dmi_record(
            17,
            first,
            &["DIMM_A1", "Micron", "MTC123", "BANK 0", "TEST-SERIAL"],
        ));

        let mut empty = vec![0; 0x1b];
        empty[4..6].copy_from_slice(&1u16.to_le_bytes());
        empty[0x10] = 1;
        table.extend(dmi_record(17, empty, &["DIMM_B1"]));
        table.extend(dmi_record(127, vec![0; 4], &[]));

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
        data[0x20..0x22].copy_from_slice(&0xffffu16.to_le_bytes());
        data[0x58..0x5c].copy_from_slice(&70000u32.to_le_bytes());
        assert_eq!(memory_speed(&data, 0x20, 0x58), Some(70000));
        assert_eq!(memory_speed(&data[..0x5b], 0x20, 0x58), None);
        assert_eq!(known_width(Some(0xffff)), None);
        assert_eq!(known_voltage(Some(0)), None);
        assert_eq!(form_factor(0x02), None);
    }

    #[test]
    fn includes_only_devices_from_system_memory_arrays() {
        let mut video = vec![0; 0x15];
        video[4..6].copy_from_slice(&2u16.to_le_bytes());
        video[0x0c..0x0e].copy_from_slice(&1024u16.to_le_bytes());
        video[0x10] = 1;
        let mut system = video.clone();
        system[4..6].copy_from_slice(&1u16.to_le_bytes());

        // The arrays can appear after their devices in the table.
        let mut table = dmi_record(17, video, &["VIDEO"]);
        table.extend(dmi_record(17, system, &["DIMM_A1"]));
        table.extend(memory_array(2, 4));
        table.extend(memory_array(1, 3));
        table.extend(dmi_record(127, vec![0; 4], &[]));

        let devices = memory_devices(&table).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].slot_index, 1);
        assert_eq!(devices[0].locator.as_deref(), Some("DIMM_A1"));

        let mut video_only = memory_array(2, 4);
        let mut video_device = vec![0; 0x15];
        video_device[4..6].copy_from_slice(&2u16.to_le_bytes());
        video_only.extend(dmi_record(17, video_device, &[]));
        assert!(memory_devices(&video_only).is_err());
        assert!(memory_devices(&dmi_record(16, vec![0; 6], &[])).is_err());
    }

    #[test]
    fn rejects_invalid_extended_values() {
        let mut data = vec![0; 0x5c];
        data[0x0c..0x0e].copy_from_slice(&0x7fffu16.to_le_bytes());
        data[0x20..0x22].copy_from_slice(&0xffffu16.to_le_bytes());
        assert_eq!(module_size_bytes(&data), None);
        assert_eq!(memory_speed(&data, 0x20, 0x58), None);

        data[0x1c..0x20].copy_from_slice(&0x8000_8000u32.to_le_bytes());
        data[0x58..0x5c].copy_from_slice(&0x8001_0000u32.to_le_bytes());
        assert_eq!(module_size_bytes(&data), None);
        assert_eq!(memory_speed(&data, 0x20, 0x58), None);

        data[0x1c..0x20].copy_from_slice(&32768u32.to_le_bytes());
        data[0x58..0x5c].copy_from_slice(&70000u32.to_le_bytes());
        assert_eq!(module_size_bytes(&data), Some(32 * 1024 * 1024 * 1024));
        assert_eq!(memory_speed(&data, 0x20, 0x58), Some(70000));
    }
}
