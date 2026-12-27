use super::dmi_constants::*;

pub(crate) fn dmi_record(kind: u8, mut formatted: Vec<u8>, strings: &[&str]) -> Vec<u8> {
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

pub(crate) fn memory_array(handle: u16, usage: u8) -> Vec<u8> {
    let mut data = vec![0; MIN_MEMORY_ARRAY_LENGTH];
    data[2..4].copy_from_slice(&handle.to_le_bytes());
    data[OFFSET_MEMORY_ARRAY_USE] = usage;
    dmi_record(SmbiosType::MEMORY_ARRAY.0, data, &[])
}

pub(crate) fn installed_memory_device(array_handle: u16, locator: &str) -> Vec<u8> {
    let mut data = vec![0; MIN_MEMORY_DEVICE_LENGTH];
    data[OFFSET_MEMORY_DEVICE_ARRAY_HANDLE..OFFSET_MEMORY_DEVICE_ARRAY_HANDLE + 2]
        .copy_from_slice(&array_handle.to_le_bytes());
    data[OFFSET_MEMORY_DEVICE_SIZE..OFFSET_MEMORY_DEVICE_SIZE + 2]
        .copy_from_slice(&8192u16.to_le_bytes());
    data[OFFSET_MEMORY_DEVICE_LOCATOR] = 1;
    dmi_record(SmbiosType::MEMORY_DEVICE.0, data, &[locator])
}

pub(crate) fn end_of_table() -> Vec<u8> {
    dmi_record(SmbiosType::END_OF_TABLE.0, vec![0; 4], &[])
}
