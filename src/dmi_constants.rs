use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmbiosType(pub u8);

impl SmbiosType {
    pub const MEMORY_ARRAY: Self = Self(16);
    pub const MEMORY_DEVICE: Self = Self(17);
    pub const END_OF_TABLE: Self = Self(127);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryArrayUse(pub u8);

impl MemoryArrayUse {
    pub const SYSTEM_MEMORY: Self = Self(3);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub struct MemoryDeviceType(pub u8);

impl MemoryDeviceType {
    #[allow(dead_code)]
    pub const DDR: Self = Self(0x12);
    #[allow(dead_code)]
    pub const DDR2: Self = Self(0x13);
    #[allow(dead_code)]
    pub const DDR3: Self = Self(0x18);
    #[allow(dead_code)]
    pub const DDR4: Self = Self(0x1a);
    #[allow(dead_code)]
    pub const LPDDR4: Self = Self(0x1e);
    #[allow(dead_code)]
    pub const DDR5: Self = Self(0x22);
    #[allow(dead_code)]
    pub const LPDDR5: Self = Self(0x23);
    #[allow(dead_code)]
    pub const HBM3: Self = Self(0x24);
    #[allow(dead_code)]
    pub const UNKNOWN: Self = Self(0x00);
    #[allow(dead_code)]
    pub const OTHER: Self = Self(0x02);
}

pub fn memory_type_name(code: u8) -> Option<&'static str> {
    static MAP: once_cell::sync::Lazy<HashMap<u8, &'static str>> = once_cell::sync::Lazy::new(|| {
        let mut m = HashMap::new();
        m.insert(0x12, "DDR");
        m.insert(0x13, "DDR2");
        m.insert(0x18, "DDR3");
        m.insert(0x1a, "DDR4");
        m.insert(0x1e, "LPDDR4");
        m.insert(0x22, "DDR5");
        m.insert(0x23, "LPDDR5");
        m.insert(0x24, "HBM3");
        m
    });
    MAP.get(&code).copied()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub struct FormFactor(pub u8);

impl FormFactor {
    #[allow(dead_code)]
    pub const OTHER: Self = Self(0x01);
    #[allow(dead_code)]
    pub const SIMM: Self = Self(0x03);
    #[allow(dead_code)]
    pub const SIP: Self = Self(0x04);
    #[allow(dead_code)]
    pub const CHIP: Self = Self(0x05);
    #[allow(dead_code)]
    pub const DIP: Self = Self(0x06);
    #[allow(dead_code)]
    pub const ZIP: Self = Self(0x07);
    #[allow(dead_code)]
    pub const PROPRIETARY: Self = Self(0x08);
    #[allow(dead_code)]
    pub const DIMM: Self = Self(0x09);
    #[allow(dead_code)]
    pub const TSOP: Self = Self(0x0a);
    #[allow(dead_code)]
    pub const CHIP_ROW: Self = Self(0x0b);
    #[allow(dead_code)]
    pub const RIMM: Self = Self(0x0c);
    #[allow(dead_code)]
    pub const SODIMM: Self = Self(0x0d);
    #[allow(dead_code)]
    pub const SRIMM: Self = Self(0x0e);
    #[allow(dead_code)]
    pub const FB_DIMM: Self = Self(0x0f);
    #[allow(dead_code)]
    pub const DIE: Self = Self(0x10);
    #[allow(dead_code)]
    pub const CAMM: Self = Self(0x11);
    #[allow(dead_code)]
    pub const CUDIMM: Self = Self(0x12);
    #[allow(dead_code)]
    pub const CSODIMM: Self = Self(0x13);
    #[allow(dead_code)]
    pub const LPCAMM: Self = Self(0x14);
    #[allow(dead_code)]
    pub const UNKNOWN: Self = Self(0x00);
    #[allow(dead_code)]
    pub const NONE: Self = Self(0x02);
}

pub fn form_factor_name(code: u8) -> Option<&'static str> {
    static MAP: once_cell::sync::Lazy<HashMap<u8, &'static str>> = once_cell::sync::Lazy::new(|| {
        let mut m = HashMap::new();
        m.insert(0x01, "Otro");
        m.insert(0x03, "SIMM");
        m.insert(0x04, "SIP");
        m.insert(0x05, "Chip");
        m.insert(0x06, "DIP");
        m.insert(0x07, "ZIP");
        m.insert(0x08, "Tarjeta propietaria");
        m.insert(0x09, "DIMM");
        m.insert(0x0a, "TSOP");
        m.insert(0x0b, "Fila de chips");
        m.insert(0x0c, "RIMM");
        m.insert(0x0d, "SODIMM");
        m.insert(0x0e, "SRIMM");
        m.insert(0x0f, "FB-DIMM");
        m.insert(0x10, "Die");
        m.insert(0x11, "CAMM");
        m.insert(0x12, "CUDIMM");
        m.insert(0x13, "CSODIMM");
        m.insert(0x14, "LPCAMM");
        m
    });
    MAP.get(&code).copied()
}

pub const UNKNOWN_WIDTH: u16 = 0xffff;
pub const UNKNOWN_VOLTAGE: u16 = 0;
pub const EXTENDED_SIZE_MARKER: u16 = 0x7fff;
pub const SIZE_UNIT_KIB: u16 = 0x8000;

pub const OFFSET_MEMORY_ARRAY_USE: usize = 5;
pub const OFFSET_MEMORY_DEVICE_ARRAY_HANDLE: usize = 4;
pub const OFFSET_MEMORY_DEVICE_FORM_FACTOR: usize = 0x0e;
pub const OFFSET_MEMORY_DEVICE_TYPE: usize = 0x12;
pub const OFFSET_MEMORY_DEVICE_LOCATOR: usize = 0x10;
pub const OFFSET_MEMORY_DEVICE_BANK_LOCATOR: usize = 0x11;
pub const OFFSET_MEMORY_DEVICE_MANUFACTURER: usize = 0x17;
pub const OFFSET_MEMORY_DEVICE_SERIAL: usize = 0x18;
pub const OFFSET_MEMORY_DEVICE_PART_NUMBER: usize = 0x1a;
pub const OFFSET_MEMORY_DEVICE_RANKS: usize = 0x1b;
pub const OFFSET_MEMORY_DEVICE_TOTAL_WIDTH: usize = 0x08;
pub const OFFSET_MEMORY_DEVICE_DATA_WIDTH: usize = 0x0a;
pub const OFFSET_MEMORY_DEVICE_SIZE: usize = 0x0c;
pub const OFFSET_MEMORY_DEVICE_EXTENDED_SIZE: usize = 0x1c;
pub const OFFSET_MEMORY_DEVICE_SPEED: usize = 0x15;
pub const OFFSET_MEMORY_DEVICE_EXTENDED_SPEED: usize = 0x54;
pub const OFFSET_MEMORY_DEVICE_CONFIGURED_SPEED: usize = 0x20;
pub const OFFSET_MEMORY_DEVICE_EXTENDED_CONFIGURED_SPEED: usize = 0x58;
pub const OFFSET_MEMORY_DEVICE_MIN_VOLTAGE: usize = 0x22;
pub const OFFSET_MEMORY_DEVICE_MAX_VOLTAGE: usize = 0x24;
pub const OFFSET_MEMORY_DEVICE_CONFIGURED_VOLTAGE: usize = 0x26;

pub const MIN_MEMORY_ARRAY_LENGTH: usize = 0x0f;
pub const MIN_MEMORY_DEVICE_LENGTH: usize = 0x15;
pub const LOGICAL_MEMORY_TYPE: u8 = 0x1f;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_hbm3_for_memory_type_0x24() {
        assert_eq!(MemoryDeviceType::HBM3.0, 0x24);
        assert_eq!(memory_type_name(0x24), Some("HBM3"));
    }
}