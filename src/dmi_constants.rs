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
pub struct MemoryDeviceType(pub u8);

impl MemoryDeviceType {
    pub const OTHER: Self = Self(0x01);
    pub const UNKNOWN: Self = Self(0x02);
    pub const DRAM: Self = Self(0x03);
    pub const EDRAM: Self = Self(0x04);
    pub const VRAM: Self = Self(0x05);
    pub const SRAM: Self = Self(0x06);
    pub const RAM: Self = Self(0x07);
    pub const ROM: Self = Self(0x08);
    pub const FLASH: Self = Self(0x09);
    pub const EEPROM: Self = Self(0x0a);
    pub const FEPROM: Self = Self(0x0b);
    pub const EPROM: Self = Self(0x0c);
    pub const CDRAM: Self = Self(0x0d);
    pub const THREE_DRAM: Self = Self(0x0e);
    pub const SDRAM: Self = Self(0x0f);
    pub const SGRAM: Self = Self(0x10);
    pub const RDRAM: Self = Self(0x11);
    pub const DDR: Self = Self(0x12);
    pub const DDR2: Self = Self(0x13);
    pub const DDR2_FB_DIMM: Self = Self(0x14);
    pub const DDR3: Self = Self(0x18);
    pub const FBD2: Self = Self(0x19);
    pub const DDR4: Self = Self(0x1a);
    pub const LPDDR: Self = Self(0x1b);
    pub const LPDDR2: Self = Self(0x1c);
    pub const LPDDR3: Self = Self(0x1d);
    pub const LPDDR4: Self = Self(0x1e);
    pub const LOGICAL_NON_VOLATILE: Self = Self(0x1f);
    pub const HBM: Self = Self(0x20);
    pub const HBM2: Self = Self(0x21);
    pub const DDR5: Self = Self(0x22);
    pub const LPDDR5: Self = Self(0x23);
    pub const HBM3: Self = Self(0x24);
    pub const MRDIMM: Self = Self(0x25);
    pub const LPDDR6: Self = Self(0x26);
}

pub fn memory_type_name(code: u8) -> Option<&'static str> {
    match MemoryDeviceType(code) {
        MemoryDeviceType::OTHER => Some("Otro"),
        MemoryDeviceType::DRAM => Some("DRAM"),
        MemoryDeviceType::EDRAM => Some("EDRAM"),
        MemoryDeviceType::VRAM => Some("VRAM"),
        MemoryDeviceType::SRAM => Some("SRAM"),
        MemoryDeviceType::RAM => Some("RAM"),
        MemoryDeviceType::ROM => Some("ROM"),
        MemoryDeviceType::FLASH => Some("FLASH"),
        MemoryDeviceType::EEPROM => Some("EEPROM"),
        MemoryDeviceType::FEPROM => Some("FEPROM"),
        MemoryDeviceType::EPROM => Some("EPROM"),
        MemoryDeviceType::CDRAM => Some("CDRAM"),
        MemoryDeviceType::THREE_DRAM => Some("3DRAM"),
        MemoryDeviceType::SDRAM => Some("SDRAM"),
        MemoryDeviceType::SGRAM => Some("SGRAM"),
        MemoryDeviceType::RDRAM => Some("RDRAM"),
        MemoryDeviceType::DDR => Some("DDR"),
        MemoryDeviceType::DDR2 => Some("DDR2"),
        MemoryDeviceType::DDR2_FB_DIMM => Some("DDR2 FB-DIMM"),
        MemoryDeviceType::DDR3 => Some("DDR3"),
        MemoryDeviceType::FBD2 => Some("FBD2"),
        MemoryDeviceType::DDR4 => Some("DDR4"),
        MemoryDeviceType::LPDDR => Some("LPDDR"),
        MemoryDeviceType::LPDDR2 => Some("LPDDR2"),
        MemoryDeviceType::LPDDR3 => Some("LPDDR3"),
        MemoryDeviceType::LPDDR4 => Some("LPDDR4"),
        MemoryDeviceType::LOGICAL_NON_VOLATILE => Some("Logical non-volatile device"),
        MemoryDeviceType::HBM => Some("HBM"),
        MemoryDeviceType::HBM2 => Some("HBM2"),
        MemoryDeviceType::DDR5 => Some("DDR5"),
        MemoryDeviceType::LPDDR5 => Some("LPDDR5"),
        MemoryDeviceType::HBM3 => Some("HBM3"),
        MemoryDeviceType::MRDIMM => Some("MRDIMM"),
        MemoryDeviceType::LPDDR6 => Some("LPDDR6"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormFactor(pub u8);

impl FormFactor {
    pub const OTHER: Self = Self(0x01);
    pub const UNKNOWN: Self = Self(0x02);
    pub const SIMM: Self = Self(0x03);
    pub const SIP: Self = Self(0x04);
    pub const CHIP: Self = Self(0x05);
    pub const DIP: Self = Self(0x06);
    pub const ZIP: Self = Self(0x07);
    pub const PROPRIETARY: Self = Self(0x08);
    pub const DIMM: Self = Self(0x09);
    pub const TSOP: Self = Self(0x0a);
    pub const CHIP_ROW: Self = Self(0x0b);
    pub const RIMM: Self = Self(0x0c);
    pub const SODIMM: Self = Self(0x0d);
    pub const SRIMM: Self = Self(0x0e);
    pub const FB_DIMM: Self = Self(0x0f);
    pub const DIE: Self = Self(0x10);
    pub const CAMM: Self = Self(0x11);
    pub const CUDIMM: Self = Self(0x12);
    pub const CSODIMM: Self = Self(0x13);
}

pub fn form_factor_name(code: u8) -> Option<&'static str> {
    match FormFactor(code) {
        FormFactor::OTHER => Some("Otro"),
        FormFactor::SIMM => Some("SIMM"),
        FormFactor::SIP => Some("SIP"),
        FormFactor::CHIP => Some("Chip"),
        FormFactor::DIP => Some("DIP"),
        FormFactor::ZIP => Some("ZIP"),
        FormFactor::PROPRIETARY => Some("Tarjeta propietaria"),
        FormFactor::DIMM => Some("DIMM"),
        FormFactor::TSOP => Some("TSOP"),
        FormFactor::CHIP_ROW => Some("Fila de chips"),
        FormFactor::RIMM => Some("RIMM"),
        FormFactor::SODIMM => Some("SODIMM"),
        FormFactor::SRIMM => Some("SRIMM"),
        FormFactor::FB_DIMM => Some("FB-DIMM"),
        FormFactor::DIE => Some("Die"),
        FormFactor::CAMM => Some("CAMM"),
        FormFactor::CUDIMM => Some("CUDIMM"),
        FormFactor::CSODIMM => Some("CSODIMM"),
        _ => None,
    }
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
pub const LOGICAL_MEMORY_TYPE: u8 = MemoryDeviceType::LOGICAL_NON_VOLATILE.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_hbm3_for_memory_type_0x24() {
        assert_eq!(MemoryDeviceType::HBM3.0, 0x24);
        assert_eq!(memory_type_name(0x24), Some("HBM3"));
    }

    #[test]
    fn memory_type_mappings_match_smbios_3_10() {
        let cases = [
            (0x01, "Otro"),
            (0x03, "DRAM"),
            (0x04, "EDRAM"),
            (0x05, "VRAM"),
            (0x06, "SRAM"),
            (0x07, "RAM"),
            (0x08, "ROM"),
            (0x09, "FLASH"),
            (0x0a, "EEPROM"),
            (0x0b, "FEPROM"),
            (0x0c, "EPROM"),
            (0x0d, "CDRAM"),
            (0x0e, "3DRAM"),
            (0x0f, "SDRAM"),
            (0x10, "SGRAM"),
            (0x11, "RDRAM"),
            (0x12, "DDR"),
            (0x13, "DDR2"),
            (0x14, "DDR2 FB-DIMM"),
            (0x18, "DDR3"),
            (0x19, "FBD2"),
            (0x1a, "DDR4"),
            (0x1b, "LPDDR"),
            (0x1c, "LPDDR2"),
            (0x1d, "LPDDR3"),
            (0x1e, "LPDDR4"),
            (0x1f, "Logical non-volatile device"),
            (0x20, "HBM"),
            (0x21, "HBM2"),
            (0x22, "DDR5"),
            (0x23, "LPDDR5"),
            (0x24, "HBM3"),
            (0x25, "MRDIMM"),
            (0x26, "LPDDR6"),
        ];
        for (code, name) in cases {
            assert_eq!(memory_type_name(code), Some(name));
        }
        assert_eq!(MemoryDeviceType::OTHER.0, 0x01);
        assert_eq!(MemoryDeviceType::UNKNOWN.0, 0x02);
        assert_eq!(memory_type_name(MemoryDeviceType::UNKNOWN.0), None);
        assert_eq!(memory_type_name(0x15), None);
        assert_eq!(memory_type_name(0xff), None);
    }

    #[test]
    fn form_factor_mappings_match_smbios_3_10() {
        let cases = [
            (0x01, "Otro"),
            (0x03, "SIMM"),
            (0x04, "SIP"),
            (0x05, "Chip"),
            (0x06, "DIP"),
            (0x07, "ZIP"),
            (0x08, "Tarjeta propietaria"),
            (0x09, "DIMM"),
            (0x0a, "TSOP"),
            (0x0b, "Fila de chips"),
            (0x0c, "RIMM"),
            (0x0d, "SODIMM"),
            (0x0e, "SRIMM"),
            (0x0f, "FB-DIMM"),
            (0x10, "Die"),
            (0x11, "CAMM"),
            (0x12, "CUDIMM"),
            (0x13, "CSODIMM"),
        ];
        for (code, name) in cases {
            assert_eq!(form_factor_name(code), Some(name));
        }
        assert_eq!(FormFactor::UNKNOWN.0, 0x02);
        assert_eq!(form_factor_name(FormFactor::UNKNOWN.0), None);
        assert_eq!(form_factor_name(0x14), None);
    }
}
