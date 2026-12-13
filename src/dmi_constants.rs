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
    pub const OTHER: Self = Self(0x01);
    #[allow(dead_code)]
    pub const UNKNOWN: Self = Self(0x02);
    #[allow(dead_code)]
    pub const DRAM: Self = Self(0x03);
    #[allow(dead_code)]
    pub const EDRAM: Self = Self(0x04);
    #[allow(dead_code)]
    pub const VRAM: Self = Self(0x05);
    #[allow(dead_code)]
    pub const SRAM: Self = Self(0x06);
    #[allow(dead_code)]
    pub const RAM: Self = Self(0x07);
    #[allow(dead_code)]
    pub const ROM: Self = Self(0x08);
    #[allow(dead_code)]
    pub const FLASH: Self = Self(0x09);
    #[allow(dead_code)]
    pub const EEPROM: Self = Self(0x0a);
    #[allow(dead_code)]
    pub const FEPROM: Self = Self(0x0b);
    #[allow(dead_code)]
    pub const EPROM: Self = Self(0x0c);
    #[allow(dead_code)]
    pub const CDRAM: Self = Self(0x0d);
    #[allow(dead_code)]
    pub const THREE_DRAM: Self = Self(0x0e);
    #[allow(dead_code)]
    pub const SDRAM: Self = Self(0x0f);
    #[allow(dead_code)]
    pub const SGRAM: Self = Self(0x10);
    #[allow(dead_code)]
    pub const RDRAM: Self = Self(0x11);
    #[allow(dead_code)]
    pub const DDR: Self = Self(0x12);
    #[allow(dead_code)]
    pub const DDR2: Self = Self(0x13);
    #[allow(dead_code)]
    pub const DDR2_FB_DIMM: Self = Self(0x14);
    #[allow(dead_code)]
    pub const DDR3: Self = Self(0x18);
    #[allow(dead_code)]
    pub const FBD2: Self = Self(0x19);
    #[allow(dead_code)]
    pub const DDR4: Self = Self(0x1a);
    #[allow(dead_code)]
    pub const LPDDR: Self = Self(0x1b);
    #[allow(dead_code)]
    pub const LPDDR2: Self = Self(0x1c);
    #[allow(dead_code)]
    pub const LPDDR3: Self = Self(0x1d);
    #[allow(dead_code)]
    pub const LPDDR4: Self = Self(0x1e);
    #[allow(dead_code)]
    pub const LOGICAL_NON_VOLATILE: Self = Self(0x1f);
    #[allow(dead_code)]
    pub const HBM: Self = Self(0x20);
    #[allow(dead_code)]
    pub const HBM2: Self = Self(0x21);
    #[allow(dead_code)]
    pub const DDR5: Self = Self(0x22);
    #[allow(dead_code)]
    pub const LPDDR5: Self = Self(0x23);
    #[allow(dead_code)]
    pub const HBM3: Self = Self(0x24);
    #[allow(dead_code)]
    pub const MRDIMM: Self = Self(0x25);
    #[allow(dead_code)]
    pub const LPDDR6: Self = Self(0x26);
}

pub fn memory_type_name(code: u8) -> Option<&'static str> {
    static MAP: once_cell::sync::Lazy<HashMap<u8, &'static str>> = once_cell::sync::Lazy::new(|| {
        let mut m = HashMap::new();
        m.insert(MemoryDeviceType::OTHER.0, "Otro");
        m.insert(MemoryDeviceType::DRAM.0, "DRAM");
        m.insert(MemoryDeviceType::EDRAM.0, "EDRAM");
        m.insert(MemoryDeviceType::VRAM.0, "VRAM");
        m.insert(MemoryDeviceType::SRAM.0, "SRAM");
        m.insert(MemoryDeviceType::RAM.0, "RAM");
        m.insert(MemoryDeviceType::ROM.0, "ROM");
        m.insert(MemoryDeviceType::FLASH.0, "FLASH");
        m.insert(MemoryDeviceType::EEPROM.0, "EEPROM");
        m.insert(MemoryDeviceType::FEPROM.0, "FEPROM");
        m.insert(MemoryDeviceType::EPROM.0, "EPROM");
        m.insert(MemoryDeviceType::CDRAM.0, "CDRAM");
        m.insert(MemoryDeviceType::THREE_DRAM.0, "3DRAM");
        m.insert(MemoryDeviceType::SDRAM.0, "SDRAM");
        m.insert(MemoryDeviceType::SGRAM.0, "SGRAM");
        m.insert(MemoryDeviceType::RDRAM.0, "RDRAM");
        m.insert(MemoryDeviceType::DDR.0, "DDR");
        m.insert(MemoryDeviceType::DDR2.0, "DDR2");
        m.insert(MemoryDeviceType::DDR2_FB_DIMM.0, "DDR2 FB-DIMM");
        m.insert(MemoryDeviceType::DDR3.0, "DDR3");
        m.insert(MemoryDeviceType::FBD2.0, "FBD2");
        m.insert(MemoryDeviceType::DDR4.0, "DDR4");
        m.insert(MemoryDeviceType::LPDDR.0, "LPDDR");
        m.insert(MemoryDeviceType::LPDDR2.0, "LPDDR2");
        m.insert(MemoryDeviceType::LPDDR3.0, "LPDDR3");
        m.insert(MemoryDeviceType::LPDDR4.0, "LPDDR4");
        m.insert(
            MemoryDeviceType::LOGICAL_NON_VOLATILE.0,
            "Logical non-volatile device",
        );
        m.insert(MemoryDeviceType::HBM.0, "HBM");
        m.insert(MemoryDeviceType::HBM2.0, "HBM2");
        m.insert(MemoryDeviceType::DDR5.0, "DDR5");
        m.insert(MemoryDeviceType::LPDDR5.0, "LPDDR5");
        m.insert(MemoryDeviceType::HBM3.0, "HBM3");
        m.insert(MemoryDeviceType::MRDIMM.0, "MRDIMM");
        m.insert(MemoryDeviceType::LPDDR6.0, "LPDDR6");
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
    pub const UNKNOWN: Self = Self(0x02);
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
}

pub fn form_factor_name(code: u8) -> Option<&'static str> {
    static MAP: once_cell::sync::Lazy<HashMap<u8, &'static str>> = once_cell::sync::Lazy::new(|| {
        let mut m = HashMap::new();
        m.insert(FormFactor::OTHER.0, "Otro");
        m.insert(FormFactor::SIMM.0, "SIMM");
        m.insert(FormFactor::SIP.0, "SIP");
        m.insert(FormFactor::CHIP.0, "Chip");
        m.insert(FormFactor::DIP.0, "DIP");
        m.insert(FormFactor::ZIP.0, "ZIP");
        m.insert(FormFactor::PROPRIETARY.0, "Tarjeta propietaria");
        m.insert(FormFactor::DIMM.0, "DIMM");
        m.insert(FormFactor::TSOP.0, "TSOP");
        m.insert(FormFactor::CHIP_ROW.0, "Fila de chips");
        m.insert(FormFactor::RIMM.0, "RIMM");
        m.insert(FormFactor::SODIMM.0, "SODIMM");
        m.insert(FormFactor::SRIMM.0, "SRIMM");
        m.insert(FormFactor::FB_DIMM.0, "FB-DIMM");
        m.insert(FormFactor::DIE.0, "Die");
        m.insert(FormFactor::CAMM.0, "CAMM");
        m.insert(FormFactor::CUDIMM.0, "CUDIMM");
        m.insert(FormFactor::CSODIMM.0, "CSODIMM");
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