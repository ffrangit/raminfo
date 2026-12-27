use raminfo::{cli, dmi, errors, meminfo, output};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

use cli::{Command, Options};
use dmi::MemoryDevice;
use errors::{RaminfoError, Result, escape_terminal_text};

mod update;
mod watch;

const MEMINFO: &str = "/proc/meminfo";

fn main() {
    if let Err(error) = run() {
        let _ = writeln!(io::stderr().lock(), "Error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string().map_err(|_| {
                RaminfoError::InvalidInput("los argumentos deben ser texto UTF-8".to_owned())
            })
        })
        .collect::<Result<Vec<_>>>()?;
    match Options::parse(args).map_err(RaminfoError::InvalidInput)? {
        Command::Help => return write_output(io::stdout().lock(), &format!("{}\n", cli::HELP)),
        Command::Run(options) => run_report(&options),
        Command::Watch => return watch::run(read_memory_usage),
    }?;
    update::notify();
    Ok(())
}

fn read_meminfo() -> Result<String> {
    fs::read_to_string(MEMINFO).map_err(|source| RaminfoError::Io {
        context: Some(format!("no se puede leer {MEMINFO}")),
        source,
    })
}

fn read_memory_usage() -> Result<meminfo::MemoryUsage> {
    meminfo::memory_usage(&read_meminfo()?)
}

fn run_report(options: &Options) -> Result<()> {
    if options.usage {
        let usage = read_memory_usage()?;
        let report = if options.json {
            output::usage_json_report(&usage)
        } else {
            output::usage_text_report(&usage)
        };
        return write_output(io::stdout().lock(), &report);
    }

    let meminfo_content = read_meminfo()?;
    let table = dmi::read_dmi_table(Path::new(dmi::DMI_TABLE))?;
    let entry_point = dmi::read_dmi_table(Path::new(dmi::SMBIOS_ENTRY_POINT))?;
    let modules = dmi::memory_devices_with_entry_point(&table, &entry_point)?;
    let selected = select_modules(&modules, options)?;
    let total_bytes = meminfo::system_memory_bytes(&meminfo_content)?;

    let report = if options.json {
        output::json_report(total_bytes, &selected)
    } else {
        output::text_report(total_bytes, &selected)
    };
    write_output(io::stdout().lock(), &report)
}

fn write_output(mut output: impl Write, report: &str) -> Result<()> {
    let result = output
        .write_all(report.as_bytes())
        .and_then(|()| output.flush());

    match result {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(source) => Err(RaminfoError::Io {
            context: Some("no se puede escribir en la salida estándar".to_owned()),
            source,
        }),
    }
}

fn select_modules<'a>(
    modules: &'a [MemoryDevice],
    options: &Options,
) -> Result<Vec<&'a MemoryDevice>> {
    if let Some(slot) = options.slot.as_deref() {
        let mut slot_found = false;
        let mut selected = Vec::new();
        for module in modules {
            let matches = module
                .locator()
                .is_some_and(|name| name.eq_ignore_ascii_case(slot));
            if !matches {
                continue;
            }
            slot_found = true;
            if options.all || module.installed() {
                selected.push(module);
            }
        }
        if !slot_found {
            return Err(RaminfoError::NotFound(format!(
                "no existe la ranura '{}' en SMBIOS",
                escape_terminal_text(slot)
            )));
        }
        if selected.is_empty() {
            return Err(RaminfoError::NotFound(format!(
                "la ranura '{}' está vacía; usa --all para verla",
                escape_terminal_text(slot)
            )));
        }
        return Ok(selected);
    }

    let selected: Vec<&MemoryDevice> = modules
        .iter()
        .filter(|module| options.all || module.installed())
        .collect();
    if selected.is_empty() {
        return Err(RaminfoError::NotFound(
            "no se encontraron módulos instalados; usa --all para ver las ranuras vacías"
                .to_owned(),
        ));
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmi::InstalledModule;

    struct FailingWriter {
        kind: io::ErrorKind,
        fail_on_flush: bool,
    }

    impl Write for FailingWriter {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if self.fail_on_flush {
                Ok(buffer.len())
            } else {
                Err(io::Error::new(self.kind, "fallo de escritura"))
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.fail_on_flush {
                Err(io::Error::new(self.kind, "fallo al vaciar la salida"))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn output_errors_are_controlled_and_broken_pipe_is_accepted() {
        for fail_on_flush in [false, true] {
            let error = write_output(
                FailingWriter {
                    kind: io::ErrorKind::Other,
                    fail_on_flush,
                },
                "informe",
            )
            .unwrap_err();
            assert!(matches!(&error, RaminfoError::Io { .. }));
            assert!(error.to_string().contains("no se puede escribir"));

            assert!(
                write_output(
                    FailingWriter {
                        kind: io::ErrorKind::BrokenPipe,
                        fail_on_flush,
                    },
                    "informe",
                )
                .is_ok()
            );
        }
    }

    fn installed_device(name: &str) -> MemoryDevice {
        MemoryDevice::Installed(InstalledModule {
            slot_index: 1,
            locator: Some(name.to_owned()),
            bank_locator: None,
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
        })
    }

    fn empty_device(name: &str) -> MemoryDevice {
        MemoryDevice::Empty(crate::dmi::EmptySlot {
            slot_index: 1,
            locator: Some(name.to_owned()),
            bank_locator: None,
        })
    }

    #[test]
    fn filters_slots_and_requires_all_for_empty_one() {
        let modules = [installed_device("DIMM_A1"), empty_device("DIMM_B1")];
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
                .to_string()
                .contains("--all")
        );

        let options = Options {
            all: true,
            ..options
        };
        assert_eq!(
            select_modules(&modules, &options).unwrap()[0].locator(),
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

    #[test]
    fn slot_errors_escape_the_name_after_lookup() {
        let empty_slot = "DIMM\nB";
        let modules = [empty_device(empty_slot)];
        for (slot, expected) in [
            (empty_slot, r"la ranura 'DIMM\nB' está vacía"),
            ("DIMM\nC", r"no existe la ranura 'DIMM\nC'"),
        ] {
            let options = Options {
                slot: Some(slot.to_owned()),
                ..Options::default()
            };
            let error = select_modules(&modules, &options).unwrap_err().to_string();
            assert!(error.contains(expected));
            assert!(!error.contains('\n'));
        }
    }
}
