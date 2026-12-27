# 🧠 raminfo

> **Información de la memoria RAM en Linux, sin intermediarios.**
>
> Inventario de módulos mediante SMBIOS y uso de RAM y swap mediante `/proc/meminfo`.

`raminfo` es una herramienta de línea de comandos escrita en **Rust** para consultar la memoria instalada y su uso en Linux. Lee los datos de memoria directamente del kernel. El aviso opcional de actualizaciones consulta GitHub mediante `curl`.

---

## ✨ Qué permite hacer

- Mostrar la memoria total visible para Linux.
- Enumerar los módulos de memoria informados por SMBIOS.
- Consultar ranuras concretas e incluir ranuras vacías.
- Mostrar fabricante, modelo, número de serie, tipo y factor de forma.
- Consultar capacidad, ranks, anchos de datos y anchos totales.
- Mostrar velocidades y voltajes reportados por el firmware.
- Medir una instantánea del uso de RAM y swap.
- Monitorizar RAM y swap en la terminal con un historial de 60 segundos.
- Obtener la salida en texto legible o en JSON para automatización.
- Funcionar como ejecutable y como biblioteca Rust.

---

## 🔍 Cómo funciona

El inventario combina la tabla SMBIOS y su punto de entrada con la memoria total que informa Linux. El modo de uso lee las métricas de memoria y swap desde `/proc/meminfo`.

| Fuente | Ruta | Información obtenida |
|---|---|---|
| Tabla SMBIOS/DMI | `/sys/firmware/dmi/tables/DMI` | Módulos, ranuras, capacidades y características físicas |
| Punto de entrada SMBIOS | `/sys/firmware/dmi/tables/smbios_entry_point` | Longitud y, en el formato de 32 bits, número de estructuras |
| Información de memoria del kernel | `/proc/meminfo` | RAM visible, disponible y uso de swap |

Durante un inventario, el flujo es el siguiente:

```text
Argumentos
    │
    ▼
Análisis de opciones
    │
    ▼
Lectura de MemTotal desde /proc/meminfo
    │
    ▼
Lectura y validación de DMI con smbios_entry_point
    │
    ▼
Estructuras SMBIOS tipo 16 y 17
    │
    ▼
Dispositivos de memoria del sistema
    │
    ▼
Filtrado por ranura y estado
    │
    ▼
Salida en texto o JSON
```

El parser recorre las estructuras binarias SMBIOS y localiza:

- **Tipo 16 — Physical Memory Array:** identifica los arrays destinados a memoria del sistema.
- **Tipo 17 — Memory Device:** describe los módulos y ranuras asociados a esos arrays.

La asociación se realiza mediante los handles SMBIOS, sin depender de que el array aparezca antes que sus dispositivos. Los dispositivos lógicos no volátiles se excluyen del inventario físico.

`--usage` y `--watch` calculan el uso a partir de `/proc/meminfo`:

```text
RAM usada estimada = MemTotal - MemAvailable
Swap usada         = SwapTotal - SwapFree
```

`MemAvailable` es una estimación proporcionada por el kernel; por eso la RAM usada también se presenta como estimada.

---

## 📋 Información del inventario

Para cada módulo instalado, `raminfo` puede mostrar:

| Categoría | Campos |
|---|---|
| Ubicación | Índice, ranura y banco |
| Identificación | Fabricante, modelo y número de serie |
| Memoria | Tipo, factor de forma y capacidad |
| Organización | Ranks, ancho de datos y ancho total |
| Operación | Velocidad máxima, velocidad configurada y voltajes |

La implementación reconoce, entre otros, DDR, DDR2, DDR3, DDR4, DDR5, LPDDR, LPDDR2, LPDDR3, LPDDR4, LPDDR5, LPDDR6, HBM, HBM2, HBM3 y MRDIMM. También reconoce factores de forma como DIMM, SODIMM, CAMM, CUDIMM y CSODIMM, además de varios formatos anteriores.

Los códigos que no tengan una correspondencia implementada se muestran como no informados. Actualmente no existen identificadores específicos para **LPDDR5X** ni **LPCAMM**.

> [!NOTE]
> La información depende del firmware. Un campo puede faltar, estar marcado como desconocido o contener datos incorrectos aunque la estructura SMBIOS sea válida.

La memoria total visible para Linux puede ser menor que la capacidad física instalada. Además, una diferencia entre el ancho total y el ancho de datos **no demuestra por sí sola que ECC esté habilitado**.

---

## 🐧 Requisitos

### Para ejecutar

- Un sistema **Linux**.
- Acceso a `/proc/meminfo`.
- Para el inventario, acceso de lectura a `DMI` y `smbios_entry_point` en `/sys/firmware/dmi/tables/`.
- `curl` es opcional y habilita la consulta de actualizaciones en una terminal interactiva.

En muchos sistemas, la tabla DMI solo puede leerse con privilegios de administrador. El programa no eleva privilegios por sí mismo.

### Para compilar

- **Rust y Cargo 1.85 o posteriores**, con soporte para la edición 2024 de Rust.
- Las herramientas habituales de compilación requeridas por la toolchain.

### Para el instalador

- **Bash**.
- Utilidades básicas del sistema: `uname`, `realpath`, `mktemp`, `install`, `mv` con soporte para `-T`, `rm`, `mkdir`, `cat`, `cmp` y `stat`.
- `jq` para leer la ruta del ejecutable que informa Cargo.
- `curl` y `sh` si es necesario descargar e instalar rustup.
- Conexión a Internet si hay que descargar Rust o si las dependencias de Cargo todavía no están en caché.
- `git` y conexión con GitHub para `./install.sh --update`. El instalador también usa Git para registrar el commit del binario desde una copia oficial limpia.
- `sudo` solo cuando el usuario no pueda escribir en las rutas de instalación.

---

## 🚀 Instalación recomendada

El método más sencillo es utilizar `install.sh`:

```bash
git clone https://github.com/ffrangit/raminfo.git
cd raminfo
./install.sh
```

En una terminal interactiva con `sleep` disponible, un cuadrado naranja animado muestra la etapa en curso. Usa `NO_COLOR=1 ./install.sh` para quitar el color. Con la salida redirigida, el progreso se escribe en texto plano. Si una etapa falla, se muestra el diagnóstico de la herramienta.

El instalador se encarga de todo el proceso:

1. Comprueba que el entorno sea Linux y que las herramientas necesarias estén disponibles.
2. Desde el directorio del proyecto, busca Rust y Cargo en `PATH` y en el directorio de binarios de Cargo.
3. Si usa el toolchain estable de rustup, comprueba si hay una actualización de Rust y Cargo. Pide confirmación antes de instalar un toolchain que falta o de instalar rustup.
4. Compila `raminfo` para el sistema local en modo release con el usuario normal y las versiones fijadas en `Cargo.lock`.
5. Prueba el ejecutable informado por Cargo con `--help`, incluso si se configuró otro directorio de compilación.
6. Compara el binario con la copia instalada. Si coinciden byte por byte, la copia tiene permisos `755` y arranca, termina sin sobrescribirla ni solicitar `sudo`.
7. Si hace falta instalar o actualizar, prepara una copia temporal, comprueba que arranque y la renombra a `/usr/local/bin/raminfo`.

Al finalizar:

```bash
raminfo --help
raminfo --usage
```

### Instalación de Rust mediante rustup

Si Rust o Cargo no están disponibles, el script ofrece instalarlos mediante el instalador oficial de rustup. Esta operación:

- Requiere confirmación explícita.
- Descarga el instalador desde `https://sh.rustup.rs` por HTTPS, con límites de tiempo y sin leer `.curlrc`.
- Instala el toolchain stable con el perfil mínimo.
- No se ejecuta como root.
- No modifica la configuración del shell gracias a `--no-modify-path`.
- Activa el entorno únicamente para el proceso de instalación.

Cuando el instalador selecciona el toolchain estable, invoca Rust y Cargo mediante `rustup run stable` para esa ejecución. Si rustup ya estaba instalado, se conserva su toolchain predeterminado.

Las ejecuciones en línea comprueban el canal `stable` mediante `rustup update stable --no-self-update` cuando el instalador utiliza un toolchain administrado por rustup. Si la consulta falla, se puede seguir con el toolchain estable local compatible. El Rust proporcionado por la distribución se actualiza con su gestor de paquetes.

### Privilegios y seguridad del instalador

- Debe ejecutarse como usuario normal: **no debe invocarse con `sudo ./install.sh`**.
- La compilación y la instalación de Rust nunca se realizan mediante `sudo`.
- `sudo` se reserva para crear `/usr/local/bin` si fuera necesario y para preparar y sustituir el binario.
- La actualización se prepara en un archivo temporal del directorio de destino. El instalador prueba el arranque como usuario normal y publica la copia con `mv -T`.
- Los temporales se eliminan al terminar, cancelar o producirse un error.
- No se sobrescriben enlaces simbólicos ni destinos que no sean archivos regulares.
- Solo `./install.sh --update` incorpora nuevos commits de GitHub a la copia local.

### Actualizar una instalación

Puedes volver a ejecutar el instalador después de una interrupción. Cargo reutiliza los artefactos que ya tiene en caché. Si el ejecutable instalado coincide con el compilado, tiene permisos `755` y arranca, el instalador muestra «Raminfo ya está actualizado» y termina. Cuando hay cambios, la versión anterior permanece disponible hasta que el reemplazo supera las comprobaciones.

| Comando | Qué hace |
|---|---|
| `./install.sh` | Compila la copia local y comprueba si hay una actualización de Rust cuando usa el toolchain estable de rustup. |
| `./install.sh --update` | Trae `main` desde el repositorio oficial de GitHub antes de compilar e instalar. Requiere estar en una rama `main` limpia y permite avanzar únicamente por fast-forward. |
| `./install.sh --offline` | Compila la copia local con un toolchain compatible y las dependencias en caché. Usa el modo offline de Cargo y omite las consultas a GitHub y Rustup. |

### Avisos de actualización

Al instalar con el script desde una copia oficial limpia de un commit publicado en `main`, el ejecutable registra ese commit. Al terminar un informe o mostrar la ayuda en una terminal interactiva sin privilegios, `raminfo` puede consultar GitHub. Si `main` ha avanzado, el aviso se escribe en `stderr` y sugiere ejecutar `./install.sh --update` desde el repositorio. Los informes de texto y JSON se siguen escribiendo en `stdout`.

La consulta se realiza como máximo una vez por día UTC y por commit. El resultado se guarda en `$XDG_CACHE_HOME/raminfo` o, por defecto, en `~/.cache/raminfo`. Las ejecuciones con `sudo` o con la salida redirigida omiten la consulta. Puedes desactivarla con `RAMINFO_NO_UPDATE_CHECK=1`. Si GitHub o `curl` no están disponibles, el comando local sigue funcionando.

---

## 🛠️ Instalación y ejecución alternativas

### Compilar y ejecutar sin instalar

```bash
git clone https://github.com/ffrangit/raminfo.git
cd raminfo
cargo build --release --locked
```

Con la configuración predeterminada de Cargo, el ejecutable queda en `target/release/raminfo`:

```bash
./target/release/raminfo --usage
sudo ./target/release/raminfo
sudo ./target/release/raminfo --json
```

La compilación se realiza siempre con el usuario normal. Solo la lectura del inventario puede requerir `sudo`.

### Compilar e instalar manualmente

```bash
cargo build --release --locked
sudo install -m 755 target/release/raminfo /usr/local/bin/raminfo
```

Después podrás ejecutar:

```bash
raminfo --help
raminfo --usage
sudo raminfo
```

Si `/usr/local/bin` no está incluido en `PATH`, utiliza la ruta completa `/usr/local/bin/raminfo`.

---

## ⌨️ Opciones de la línea de comandos

| Opción | Descripción | Combinaciones |
|---|---|---|
| `--json` | Produce JSON con valores en unidades explícitas | Compatible con inventario y `--usage` |
| `--slot NOMBRE` | Selecciona ranuras cuyo nombre SMBIOS coincida exactamente, ignorando mayúsculas ASCII | Compatible con `--all` y `--json` |
| `--all` | Incluye ranuras vacías | Compatible con `--slot` y `--json` |
| `--usage` | Muestra uso de RAM y swap sin leer SMBIOS | Compatible con `--json`; incompatible con `--slot` y `--all` |
| `--watch` | Abre el monitor de RAM y swap en una terminal interactiva | Opción independiente |
| `-h`, `--help` | Muestra la ayuda | No requiere acceso a SMBIOS ni a `/proc/meminfo` |

`--slot` solo puede indicarse una vez y requiere un nombre no vacío. Si el firmware repite el mismo nombre, se muestran todas las coincidencias. Para seleccionar una ranura vacía debes añadir `--all`.

### Qué comandos necesitan `sudo`

| Comando | Fuentes del informe | ¿Normalmente necesita `sudo`? |
|---|---|---|
| `raminfo` | SMBIOS y `/proc/meminfo` | **Sí**, si DMI está restringido |
| `raminfo --json` | SMBIOS y `/proc/meminfo` | **Sí**, si DMI está restringido |
| `raminfo --all` | SMBIOS y `/proc/meminfo` | **Sí**, si DMI está restringido |
| `raminfo --slot NOMBRE` | SMBIOS y `/proc/meminfo` | **Sí**, si DMI está restringido |
| `raminfo --usage` | Solo `/proc/meminfo` | **No** |
| `raminfo --usage --json` | Solo `/proc/meminfo` | **No** |
| `raminfo --watch` | Solo `/proc/meminfo` | **No** |
| `raminfo --help` | Ninguna fuente del sistema | **No** |

Los permisos dependen del modo de consulta. El inventario requiere acceso a los archivos SMBIOS. Los informes de uso y el monitor funcionan con acceso a `/proc/meminfo`.

### Monitor en terminal

```bash
raminfo --watch
```

El monitor muestra las mismas cifras que `--usage` desde la primera lectura y las actualiza cada segundo. Debajo de cada barra de ocupación, un gráfico ASCII en su propio recuadro muestra los últimos 60 segundos de uso con escala fija de 0–100 %. El historial se llena desde la derecha con las lecturas de la sesión. La altura del área sombreada indica el porcentaje de uso. En equipos sin swap, el panel indica «Sin swap».

Los paneles se apilan al estrechar la terminal. Si hay poco espacio, se priorizan las cifras y las teclas de salida. Usa `NO_COLOR=1 raminfo --watch` para ver el monitor en monocromo. Pulsa `q`, `Esc` o `Ctrl+C` para salir y recuperar la pantalla anterior.

Si falla una lectura durante la sesión, el monitor conserva las últimas cifras, las marca como desactualizadas y vuelve a intentar al segundo siguiente. La sesión es local y puede cerrarse aunque haya una consulta de actualizaciones en curso. Para guardar una instantánea en un archivo o enviarla a otro programa, usa `raminfo --usage`.

### Ejemplos

Inventario de módulos instalados:

```bash
sudo raminfo
```

Inventario completo, incluidas las ranuras vacías:

```bash
sudo raminfo --all
```

Buscar una ranura concreta:

```bash
sudo raminfo --slot "DIMM_A1"
sudo raminfo --slot "Slot A" --json
```

Incluir una ranura aunque esté vacía:

```bash
sudo raminfo --slot "DIMM_B1" --all
```

Uso actual de memoria, sin privilegios:

```bash
raminfo --usage
raminfo --usage --json
```

Combinación inválida:

```bash
raminfo --usage --all
# Error: --usage no se combina con --slot ni --all
```

---

## 📤 Formatos de salida

### Texto

La salida de texto presenta la información agrupada por ranura y utiliza unidades binarias:

- `KiB`
- `MiB`
- `GiB`
- `TiB`
- `PiB`

Los valores ausentes se indican como no informados. Las cadenas procedentes del firmware se escapan para evitar que caracteres de control modifiquen el estado de la terminal.

### JSON

En JSON:

- Capacidades y memoria se expresan en **bytes**.
- Velocidades se expresan en **MT/s**.
- Anchos se expresan en **bits**.
- Voltajes se expresan en **milivoltios**.
- Los valores ausentes se representan como `null`.
- Las cadenas se escapan siguiendo las reglas estándar de JSON.

#### Inventario

La raíz contiene `total_system_bytes` y `modules`.

Un módulo instalado puede incluir:

```text
slot_index
slot
bank
type
form_factor
manufacturer
model
serial_number
capacity_bytes
ranks
data_width_bits
total_width_bits
max_speed_mt_s
configured_speed_mt_s
min_voltage_mv
max_voltage_mv
configured_voltage_mv
```

Una ranura vacía solo incluye:

```text
slot_index
slot
bank
```

Esto evita añadir campos irrelevantes y `null` innecesarios a las ranuras vacías.

#### Uso de memoria

La salida de `--usage --json` contiene:

```text
total_system_bytes
available_bytes
used_estimated_bytes
swap_total_bytes
swap_free_bytes
swap_used_bytes
```

Si el receptor de una tubería cierra la salida, `raminfo` termina normalmente. Otros errores de escritura se informan de forma controlada en lugar de provocar un pánico.

---

## 🧱 Estructura del proyecto

```text
raminfo/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── install.sh
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── cli.rs
│   ├── dmi.rs
│   ├── dmi_constants.rs
│   ├── meminfo.rs
│   ├── output.rs
│   ├── errors.rs
│   ├── update.rs
│   └── watch.rs
└── tests/
    ├── integration.rs
    └── fixtures/
        ├── dmi_table.bin
        ├── empty_system_array.bin
        ├── meminfo.txt
        ├── mixed_slots.bin
        └── multi_array.bin
```

### Archivos principales

| Archivo | Responsabilidad |
|---|---|
| `Cargo.toml` | Define el paquete, la edición y versión mínima de Rust, las dependencias y las pruebas |
| `Cargo.lock` | Fija las versiones resueltas de las dependencias |
| `install.sh` | Comprueba el toolchain, actualiza la copia local bajo petición e instala el binario verificado |
| `src/main.rs` | Punto de entrada, coordinación, selección de módulos y escritura de la salida |
| `src/lib.rs` | Expone los módulos de la biblioteca `raminfo` |
| `src/cli.rs` | Analiza y valida las opciones de la línea de comandos |
| `src/dmi.rs` | Recorre SMBIOS y construye el modelo de módulos y ranuras |
| `src/dmi_constants.rs` | Centraliza códigos, offsets, valores especiales y nombres SMBIOS |
| `src/meminfo.rs` | Interpreta `/proc/meminfo` y calcula el uso de memoria |
| `src/output.rs` | Genera los informes de texto y JSON |
| `src/errors.rs` | Define `RaminfoError`, el tipo `Result` y los mensajes de error |
| `src/update.rs` | Consulta actualizaciones de GitHub, conserva el resultado en caché y emite el aviso en la terminal |
| `src/watch.rs` | Gestiona las lecturas periódicas, el historial y los paneles del monitor |
| `tests/integration.rs` | Prueba el parser, los informes y el ejecutable completo |
| `tests/fixtures/` | Contiene tablas DMI y contenido de meminfo usados en las pruebas |

### Dependencias Rust

| Dependencia | Uso |
|---|---|
| `serde` | Serialización de los informes y deserialización de la respuesta de actualizaciones |
| `serde_json` | Generación de los informes JSON y lectura de la comparación de commits de GitHub |
| `ratatui` | Diseño y dibujo de los paneles del monitor |
| `crossterm` | Control de la terminal y eventos de teclado y redimensionado |
| `fastrand` | Mutaciones deterministas de tablas SMBIOS durante las pruebas; solo desarrollo |

---

## 🛡️ Robustez y límites

- Los accesos a estructuras SMBIOS comprueban longitudes y terminadores antes de leer.
- Los tamaños y velocidades extendidos tienen en cuenta sus marcadores y valores desconocidos.
- Las conversiones de `/proc/meminfo` comprueban unidades, campos ausentes y desbordamientos.
- La CLI verifica el punto de entrada SMBIOS y comprueba que la tabla respete la longitud declarada. Para un punto de entrada de 32 bits exige el número declarado de estructuras, incluso si Linux recortó bytes sobrantes. Para uno de 64 bits exige un marcador de fin válido.
- En la biblioteca, `dmi::memory_devices_with_entry_point` aplica las mismas verificaciones. `dmi::memory_devices` acepta tablas sin metadatos y puede leer estructuras completas aunque falte el marcador de fin.
- `dmi::read_dmi_table` acepta hasta 16 MiB por archivo y devuelve un error si la lectura supera ese límite.
- Un dato ausente no se sustituye por un valor inventado.
- La salida de texto escapa caracteres de control del firmware. Los diagnósticos también escapan los caracteres de control de los argumentos y las rutas DMI que muestran.
- El inventario depende de la calidad de la información proporcionada por el firmware.
- Solo se admite Linux, porque tanto SMBIOS como meminfo se obtienen mediante rutas específicas de ese sistema.

---

## ✅ Desarrollo y verificación

Compilar en modo desarrollo:

```bash
cargo build --locked
```

Ejecutar todas las pruebas:

```bash
cargo test --locked --all-targets
```

Ejecutar Clippy tratando las advertencias como errores:

```bash
cargo clippy --locked --all-targets -- -D warnings
```

Las pruebas cubren el parser y los informes con fixtures SMBIOS, el ejecutable, los avisos de actualización y la caché diaria. Las mutaciones deterministas de tablas comprueban que entradas dañadas no provoquen pánicos.

---

## 🤖 Sobre el desarrollo y el uso de IA

`raminfo` fue desarrollado con asistencia intensiva de modelos de lenguaje (LLM), utilizados principalmente para generar código, explorar implementaciones, depurar y resolver problemas técnicos.

Mi rol estuvo centrado en la arquitectura del proyecto, la definición de requisitos, las decisiones de diseño y la dirección del desarrollo, utilizando estas herramientas como parte del proceso de implementación.

No pretendo presentar el código como si hubiera sido escrito íntegramente a mano. Prefiero ser transparente respecto a cómo se construyó y compartir el resultado por lo que es: una herramienta que quise desarrollar, diseñé y llevé adelante con ayuda de IA.
