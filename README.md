# 🧠 raminfo

Herramienta de terminal escrita en Rust para **Linux**. Permite consultar los módulos de memoria instalados y seguir el uso de RAM y swap en tiempo real.

## Instalación

Necesitas Git, Bash y `jq`. Ejecuta el instalador como usuario normal.

```bash
git clone https://github.com/ffrangit/raminfo.git
cd raminfo
./install.sh
```

La compilación requiere **Rust y Cargo 1.85 o posteriores**. Si faltan, el script ofrece instalarlos mediante rustup. En línea puede actualizar el canal estable de rustup. Solo solicita `sudo` si necesita permisos para instalar el ejecutable en `/usr/local/bin/raminfo`.

## Uso rápido

| Comando | Resultado |
|---|---|
| `raminfo --usage` | Uso actual de RAM y swap |
| `raminfo --watch` | Monitor interactivo con gráficos ASCII |
| `raminfo --usage --json` | Uso actual en JSON para scripts |
| `sudo raminfo` | Capacidad, tipo, fabricante y velocidad de cada módulo |
| `sudo raminfo --all` | Inventario con las ranuras vacías incluidas |
| `sudo raminfo --slot "DIMM_A1"` | Detalles de una ranura concreta |
| `sudo raminfo --json` | Inventario en JSON |
| `raminfo --help` | Opciones disponibles |

`--usage` y `--watch` leen `/proc/meminfo` **sin sudo**. Estiman la RAM usada con `MemTotal - MemAvailable`. El inventario puede requerir `sudo` para leer las tablas SMBIOS del firmware.

Para consultar una ranura vacía, combina `--slot` con `--all`. Puedes añadir `--json` a cualquier informe para obtener las capacidades en bytes.

## Monitor en tiempo real

Ejecuta `raminfo --watch` como opción independiente en una terminal interactiva. Los paneles de RAM y swap se actualizan cada segundo. Debajo de cada barra, un gráfico muestra los últimos 60 segundos de uso en una escala de 0 a 100 %. La lectura más reciente aparece a la derecha.

- Pulsa **`p`** para mostrar u ocultar los procesos visibles que más RAM residente (RSS) usan. La RSS incluye memoria compartida.
- Para salir, pulsa **`q`**, **`Esc`** o **`Ctrl+C`**.
- Para ver los gráficos en monocromo, usa `NO_COLOR=1 raminfo --watch`.

## Actualizaciones

- `./install.sh --update` descarga e instala los cambios del repositorio oficial. Ejecútalo desde la rama `main` sin cambios locales pendientes.
- `./install.sh --offline` instala la copia local sin conexión. Requiere Rust y las dependencias en caché.

En una terminal interactiva, `raminfo` puede consultar GitHub mediante `curl` como máximo una vez al día por commit. Desactiva los avisos con `RAMINFO_NO_UPDATE_CHECK=1`. La ayuda y el monitor funcionan de forma local.

## Desarrollo

Si usas la biblioteca Rust y tu `match` sobre `Options::parse` solo contempla `Command::Help` y `Command::Run`, añade una rama para `Command::Watch`.

```bash
cargo run --locked -- --watch
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
```

Para probar el instalador y la terminal en Linux, ejecuta las pruebas de Rust anteriores y `cargo build --locked`. Luego ejecuta `python3 -B -m unittest discover -s tests` como usuario normal. Estas pruebas requieren Python 3.11 o posterior y `jq`.

Definí la arquitectura, los requisitos y el diseño de `raminfo`. Usé modelos de IA de forma intensiva para generar código, explorar alternativas y depurar el programa.

[Licencia MIT](LICENSE)
