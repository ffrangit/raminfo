use crate::errors::escape_terminal_text;

#[derive(Default)]
pub struct Options {
    pub json: bool,
    pub slot: Option<String>,
    pub all: bool,
    pub usage: bool,
}

/// Parsed CLI action. Callers matching only Help and Run must also handle Watch.
pub enum Command {
    Help,
    Run(Options),
    Watch,
}

impl Options {
    pub fn validate(&self) -> Result<(), String> {
        if self.usage && (self.slot.is_some() || self.all) {
            return Err("--usage no se combina con --slot ni --all".to_owned());
        }
        Ok(())
    }

    /// Parse arguments without the program name. The token after `--slot` is literal.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
        let mut options = Self::default();
        let mut watch = false;
        let mut args = args.into_iter();

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--json" => options.json = true,
                "--all" => options.all = true,
                "--usage" => options.usage = true,
                "--watch" if !watch => watch = true,
                "--watch" => return Err("--watch solo puede indicarse una vez".to_owned()),
                "--slot" => {
                    if options.slot.is_some() {
                        return Err("--slot solo puede indicarse una vez".to_owned());
                    }
                    let slot = args
                        .next()
                        .filter(|value| !value.is_empty())
                        .ok_or("--slot requiere un nombre de ranura")?;
                    options.slot = Some(slot);
                }
                "--help" | "-h" => return Ok(Command::Help),
                _ => {
                    return Err(format!(
                        "opción desconocida: {}. Usa --help para ver las opciones",
                        escape_terminal_text(&arg)
                    ));
                }
            }
        }
        if watch {
            if options.json || options.slot.is_some() || options.all || options.usage {
                return Err("--watch se usa sin --json, --slot, --all ni --usage".to_owned());
            }
            return Ok(Command::Watch);
        }
        options.validate()?;
        Ok(Command::Run(options))
    }
}

pub const HELP: &str = "Uso: raminfo [--json] [--slot NOMBRE] [--all]
     raminfo --usage [--json]
     raminfo --watch

Opciones:
  --json          Muestra la salida como JSON.
  --slot NOMBRE   Muestra la ranura indicada (sin distinguir mayúsculas ASCII).
                  El nombre se toma literalmente, incluso si empieza con guion.
  --all           Incluye las ranuras vacías.
  --usage         Muestra el uso actual de RAM y swap sin requerir SMBIOS.
  --watch         Monitoriza RAM y swap cada segundo sin sudo.
                  Pulsa p para mostrar u ocultar los procesos por RAM residente.
                  Sal con q, Esc o Ctrl+C.
  -h, --help      Muestra esta ayuda.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combined_options_and_rejects_missing_slot() {
        let Command::Run(options) =
            Options::parse(["--json", "--slot", "DIMM_A1", "--all"].map(str::to_owned)).unwrap()
        else {
            panic!("se esperaba una consulta");
        };
        assert!(options.json && options.all);
        assert_eq!(options.slot.as_deref(), Some("DIMM_A1"));
        assert!(Options::parse(["--slot".to_owned()]).is_err());
        assert!(Options::parse(["--slot", ""].map(str::to_owned)).is_err());
        let options = match Options::parse(["--slot", "-h"].map(str::to_owned)) {
            Ok(Command::Run(o)) => o,
            _ => panic!("expected Run"),
        };
        assert_eq!(options.slot.as_deref(), Some("-h"));
    }

    #[test]
    fn usage_accepts_json_but_not_slot_filters() {
        let Command::Run(options) =
            Options::parse(["--usage", "--json"].map(str::to_owned)).unwrap()
        else {
            panic!("se esperaba una consulta");
        };
        assert!(options.usage && options.json);
        assert!(Options::parse(["--usage", "--all"].map(str::to_owned)).is_err());
        assert!(Options::parse(["--usage", "--slot", "Slot A"].map(str::to_owned)).is_err());
    }

    #[test]
    fn watch_is_a_standalone_command() {
        assert!(matches!(
            Options::parse(["--watch".to_owned()]),
            Ok(Command::Watch)
        ));
        for other in ["--json", "--all", "--usage", "--watch"] {
            assert!(Options::parse(["--watch", other].map(str::to_owned)).is_err());
            assert!(Options::parse([other, "--watch"].map(str::to_owned)).is_err());
        }
        assert!(Options::parse(["--watch", "--slot", "Slot A"].map(str::to_owned)).is_err());
        assert!(Options::parse(["--slot", "Slot A", "--watch"].map(str::to_owned)).is_err());
    }
}
