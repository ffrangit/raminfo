mod cli;
mod dmi;
mod meminfo;
mod output;

use std::{fs, io, path::Path};

use cli::{Command, Options};
use dmi::MemoryDevice;

const MEMINFO: &str = "/proc/meminfo";

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string().map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "los argumentos deben ser texto UTF-8",
                )
            })
        })
        .collect::<io::Result<Vec<_>>>()?;
    let options = match Options::parse(args)
        .map_err(|message| io::Error::new(io::ErrorKind::InvalidInput, message))?
    {
        Command::Help => {
            println!("{}", cli::HELP);
            return Ok(());
        }
        Command::Run(options) => options,
    };

    if options.usage {
        let usage = meminfo::memory_usage(&fs::read_to_string(MEMINFO)?)?;
        let report = if options.json {
            output::usage_json_report(&usage)
        } else {
            output::usage_text_report(&usage)
        };
        print!("{report}");
        return Ok(());
    }

    let table = dmi::read_dmi_table(Path::new(dmi::DMI_TABLE))?;
    let modules = dmi::memory_devices(&table)?;
    let selected = select_modules(&modules, &options)
        .map_err(|message| io::Error::new(io::ErrorKind::NotFound, message))?;
    let total_bytes = meminfo::system_memory_bytes(&fs::read_to_string(MEMINFO)?)?;

    let report = if options.json {
        output::json_report(total_bytes, &selected)
    } else {
        output::text_report(total_bytes, &selected)
    };
    print!("{report}");
    Ok(())
}

fn select_modules<'a>(
    modules: &'a [MemoryDevice],
    options: &Options,
) -> Result<Vec<&'a MemoryDevice>, String> {
    if let Some(slot) = options.slot.as_deref() {
        let matching: Vec<&MemoryDevice> = modules
            .iter()
            .filter(|module| {
                module
                    .locator
                    .as_deref()
                    .is_some_and(|name| name.eq_ignore_ascii_case(slot))
            })
            .collect();
        if matching.is_empty() {
            return Err(format!("no existe la ranura '{slot}' en SMBIOS"));
        }
        let selected: Vec<&MemoryDevice> = matching
            .into_iter()
            .filter(|module| options.all || module.installed)
            .collect();
        if selected.is_empty() {
            return Err(format!(
                "la ranura '{slot}' está vacía; usa --all para verla"
            ));
        }
        return Ok(selected);
    }

    let selected: Vec<&MemoryDevice> = modules
        .iter()
        .filter(|module| options.all || module.installed)
        .collect();
    if selected.is_empty() {
        return Err(
            "no se encontraron módulos instalados; usa --all para ver las ranuras vacías"
                .to_owned(),
        );
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, installed: bool) -> MemoryDevice {
        MemoryDevice {
            slot_index: 1,
            locator: Some(name.to_owned()),
            bank_locator: None,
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
        }
    }

    #[test]
    fn filters_slots_and_requires_all_for_empty_one() {
        let modules = [device("DIMM_A1", true), device("DIMM_B1", false)];
        let options = Options {
            json: false,
            slot: None,
            all: false,
            usage: false,
        };
        assert_eq!(select_modules(&modules, &options).unwrap().len(), 1);

        let options = Options {
            json: true,
            slot: Some("dimm_b1".to_owned()),
            all: false,
            usage: false,
        };
        assert!(
            select_modules(&modules, &options)
                .unwrap_err()
                .contains("--all")
        );

        let options = Options {
            all: true,
            ..options
        };
        assert_eq!(
            select_modules(&modules, &options).unwrap()[0]
                .locator
                .as_deref(),
            Some("DIMM_B1")
        );
        assert!(
            select_modules(
                &modules,
                &Options {
                    slot: Some("noexiste".to_owned()),
                    ..options
                }
            )
            .is_err()
        );
    }
}
