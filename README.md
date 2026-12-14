# raminfo

`raminfo` es una herramienta de línea de comandos para inspeccionar la RAM en Linux. Lee los detalles de los módulos de memoria desde la tabla SMBIOS expuesta por el kernel y el uso actual de memoria desde `/proc/meminfo`. No requiere `dmidecode` ni ejecuta otros programas para obtener esta información.

## Qué muestra

- Memoria total visible para Linux, mostrada en unidades binarias adecuadas (KiB, MiB, GiB, TiB, PiB).
- Para cada dispositivo en un array de memoria del sistema SMBIOS: posición de ranura o placa, banco, tipo (DDR/DDR2/DDR3/DDR4/DDR5/LPDDR4/LPDDR5/LPDDR5X), factor de forma (DIMM, SODIMM, CAMM, CUDIMM, CSODIMM, LPCAMM, etc.), fabricante, modelo, número de serie, capacidad, ranks, anchos de datos y total, velocidades y voltajes reportados por el firmware.
- Ranuras vacías con `--all` y uso actual de RAM y swap con `--usage`.

Los detalles de los módulos dependen de lo que reporte el firmware. Cuando un valor falta, `raminfo` indica que no está disponible. La memoria visible para Linux puede ser menor que la capacidad instalada. Una diferencia entre ancho total y ancho de datos por sí sola no prueba que ECC esté habilitado.
La salida de texto escapa caracteres de control en strings del firmware. La salida JSON preserva esos caracteres usando escapes JSON estándar.

## Requisitos

- Linux con `/sys/firmware/dmi/tables/DMI` disponible.
- Rust con soporte para la edición 2024 y Cargo para compilar.
- Permisos para leer la tabla SMBIOS. Muchos sistemas requieren `sudo`; `--usage` y `--help` no leen esa tabla.

## Instalación con `install.sh`

Requiere Linux, Bash, Rust con soporte para la edición 2024 y Cargo. El script no instala Rust automáticamente. Compila con el usuario normal y utiliza `sudo` únicamente si necesita permisos para escribir en `/usr/local/bin`.

```sh
git clone https://github.com/ffrangit/raminfo.git
cd raminfo
./install.sh
```

El binario queda instalado en `/usr/local/bin/raminfo`. Para actualizar la instalación después de actualizar o modificar el código, vuelve a ejecutar `./install.sh` para recompilarlo e instalarlo nuevamente.

## Clonar y compilar

```sh
git clone https://github.com/ffrangit/raminfo.git
cd raminfo
cargo build --release
```

La compilación crea `target/release/raminfo`.

## Opción 1: ejecutar desde el repositorio

```sh
sudo ./target/release/raminfo
sudo ./target/release/raminfo --json
```

`sudo` otorga acceso a la tabla SMBIOS cuando Linux lo restringe. `./target/release/raminfo` es la ruta al programa compilado dentro del repositorio. Ejecuta estos comandos desde el directorio `raminfo`.

## Opción 2: instalar el comando `raminfo`

Tras compilar, copia el ejecutable a `/usr/local/bin`:

```sh
sudo install -m 755 target/release/raminfo /usr/local/bin/raminfo
```

`install` copia el archivo y lo hace ejecutable (`755`). Luego puedes ejecutarlo desde cualquier directorio:

```sh
sudo raminfo
sudo raminfo --json
raminfo --usage
raminfo --usage --json
```

Tras modificar el código, ejecuta `cargo build --release` y el comando `sudo install ...` de nuevo para actualizar la copia instalada. Si `sudo` no encuentra `raminfo` por nombre, usa `sudo /usr/local/bin/raminfo`.

## Opciones

| Opción | Descripción |
| --- | --- |
| `--json` | Muestra la salida como JSON. Capacidades y uso en bytes, velocidades en MT/s, anchos en bits, voltajes en mV. Valores ausentes son `null`. |
| `--slot NOMBRE` | Muestra ranuras que coinciden con su nombre SMBIOS, ignorando mayúsculas ASCII. Nombres con espacios entre comillas: `--slot "Slot A"`. Si el firmware repite un nombre, se muestran todas las coincidencias. |
| `--all` | Incluye ranuras vacías. Combinable con `--slot` y `--json`. |
| `--usage` | Muestra RAM total, disponible, usada (estimada), y swap total, libre, usado. Solo lee `/proc/meminfo`, no requiere `sudo`. Combinable con `--json`, **no** con `--slot` ni `--all`. |
| `-h, --help` | Muestra esta ayuda sin requerir `sudo`. |

Ejemplos con el comando instalado:

```sh
sudo raminfo --slot "Slot A"
sudo raminfo --all
sudo raminfo --all --json
raminfo --usage
raminfo --usage --json
raminfo --help
```

La RAM usada se estima como `MemTotal - MemAvailable`; `MemAvailable` es una estimación del kernel. El programa no eleva privilegios por sí mismo: si el acceso es denegado, pide ejecutarlo de nuevo con `sudo`.

## Verificación

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

## Estructura del proyecto

```
src/
├── main.rs           # Punto de entrada, wiring de args → casos de uso → salida
├── lib.rs            # Re-export público de la librería
├── cli.rs            # Parseo de argumentos (--json, --slot, --all, --usage, --help)
├── dmi.rs            # Parser SMBIOS: recorre tabla binaria, extrae type 16/17
├── dmi_constants.rs  # Constantes SMBIOS centralizadas (offsets, códigos, lookups)
├── meminfo.rs        # Parser /proc/meminfo → MemoryUsage
├── output.rs         # Formateo texto/JSON con serde_json
└── errors.rs         # Tipos de error propios (RaminfoError, Result<T>)

tests/
├── integration.rs    # Tests de integración con fixtures SMBIOS reales
└── fixtures/         # Tablas DMI binarias y meminfo de prueba
```

## Tipos de datos (JSON)

La salida JSON usa estructuras tipadas:

- **Módulo instalado**: todos los campos (slot_index, slot, bank, type, form_factor, manufacturer, model, serial_number, capacity_bytes, ranks, data_width_bits, total_width_bits, max_speed_mt_s, configured_speed_mt_s, min_voltage_mv, max_voltage_mv, configured_voltage_mv)
- **Ranura vacía**: solo slot_index, slot, bank

Esto evita `null` innecesarios y hace la salida JSON más limpia y predecible.

## Precisiones sobre la implementación

La lista de la sección «Qué muestra» es orientativa. El código también reconoce HBM, HBM2, HBM3, MRDIMM y LPDDR6. Actualmente no incluye identificadores específicos para LPDDR5X ni LPCAMM; los códigos no reconocidos se muestran como «no informado» en texto y `null` en JSON.

Si falla la escritura en la salida estándar, `raminfo` informa el error por la salida de error y termina con código 1. Si el receptor cierra una tubería (`BrokenPipe`), el programa termina normalmente. Un fallo al escribir el propio mensaje de error tampoco provoca un pánico.

## Sobre el desarrollo

`raminfo` fue desarrollado con asistencia intensiva de modelos de lenguaje (LLM), utilizados principalmente para generar código, explorar implementaciones, depurar y resolver problemas técnicos.

Mi rol estuvo centrado en la arquitectura del proyecto, la definición de requisitos, las decisiones de diseño y la dirección del desarrollo, utilizando estas herramientas como parte del proceso de implementación.

No pretendo presentar el código como si hubiera sido escrito íntegramente a mano. Prefiero ser transparente respecto a cómo se construyó y compartir el resultado por lo que es: una herramienta que quise desarrollar, diseñé y llevé adelante con ayuda de IA.