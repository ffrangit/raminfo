# Informe de auditoría de `raminfo`

## Alcance y verificación

- Revisé el código de `src/`, las pruebas, fixtures y dependencias.
- Contrasté el parser con **DMTF DSP0134, SMBIOS 3.10.0**, especialmente el formato de cabecera y las tablas 76/77.
- `cargo test --all-targets`: **28 pruebas superadas**.
- `cargo clippy --all-targets -- -D warnings`: **sin avisos**.
- **No hay `unsafe`** en el código del proyecto.
- La auditoría no modificó el código fuente del proyecto.

Las pruebas verdes y Clippy limpio no detectan varios de los problemas siguientes: principalmente conformidad SMBIOS, falsos positivos en tests y allocations evitables.

---

# 🔴 Críticos

### 1. Interpretación inexistente de “longitud extendida” SMBIOS

**[Archivo/Línea]:** `src/dmi.rs:113-125`, `src/dmi.rs:269-275`  
**[Problema]:** Cuando `Length == 0xff`, el código interpreta los bytes del handle como una longitud extendida de 16 bits. SMBIOS define `Length` simplemente como un byte con la longitud del área formateada; `0xff` representa **255 bytes**, no un marcador especial.  
**[Impacto]:** Una estructura válida de 255 bytes puede rechazarse o desincronizar el recorrido del resto de la tabla. También afecta a estructuras OEM que `raminfo` ni siquiera necesita interpretar.  
**[Sugerencia de solución]:** Devolver directamente `header[1]` como longitud y eliminar la extensión. Sustituir `test_extended_length_structure` por una prueba con una estructura válida de 255 bytes seguida de dispositivos conocidos. Referencia: SMBIOS 3.10, tabla 3.

---

### 2. Panic accesible mediante la API pública con cabeceras cortas

**[Archivo/Línea]:** `src/dmi.rs:269-275`, exportado mediante `src/lib.rs:3`  
**[Problema]:** `read_structure_length()` accede a `header[1]` sin comprobar la longitud. `memory_devices()` lo llama con cuatro bytes, pero la función es pública y puede recibir directamente `[]` o `[17]`.  
**[Impacto]:** Un consumidor de la biblioteca puede provocar un panic en lugar de recibir `RaminfoError::InvalidData`. No es alcanzable actualmente desde el flujo normal del ejecutable.  
**[Sugerencia de solución]:** Usar `header.get(1)` y propagar `InvalidData`. Si no forma parte intencionada de la API, hacerla privada. Añadir pruebas para slices de 0, 1, 2 y 3 bytes.

---

### 3. HBM3 se presenta como LPDDR5X

**[Archivo/Línea]:** `src/dmi_constants.rs:38-39`, `src/dmi_constants.rs:46-60`  
**[Problema]:** El código `0x24` está asociado a `LPDDR5X`, pero SMBIOS 3.10 lo asigna a **HBM3**.  
**[Impacto]:** El inventario en texto y JSON puede identificar incorrectamente la tecnología de un módulo.  
**[Sugerencia de solución]:** Cambiar `0x24` a `HBM3`. No reasignar LPDDR5X a otro código sin una especificación o una excepción de firmware documentada. Añadir pruebas tabla-driven para todas las correspondencias.

---

### 4. La salida de texto no escapa caracteres de control, contradiciendo el contrato documentado

**[Archivo/Línea]:** `src/output.rs:87-88`, `src/output.rs:234-240`, `src/output.rs:320-328`, `README.md:12`  
**[Problema]:** `display_text()` se limita a copiar el string. El README promete escapar controles del firmware, pero el test `uses_readable_units_and_escapes_terminal_controls` afirma precisamente que ESC y newline se conservan sin cambios.  
**[Impacto]:** Un locator mal formado puede alterar la presentación del terminal o introducir secuencias de control. Además, el test protege el comportamiento contrario al documentado.  
**[Sugerencia de solución]:** Escapar controles para texto, conservando Unicode imprimible como `Memória`. Mantener JSON bajo las reglas propias de `serde_json`. Corregir el test y añadir una prueba de extremo a extremo desde un string DMI hasta `text_report()`.

---

# 🟡 Mejoras de corrección, rendimiento y mantenibilidad

## Parser y modelo SMBIOS

### 5. Constantes públicas SMBIOS incorrectas o ambiguas

**[Archivo/Línea]:** `src/dmi_constants.rs:40-43`, `src/dmi_constants.rs:103-108`  
**[Problema]:**

- `MemoryDeviceType::OTHER` debería ser `0x01`, no `0x02`.
- `MemoryDeviceType::UNKNOWN` debería ser `0x02`, no `0x00`.
- `FormFactor::UNKNOWN` debería ser `0x02`.
- `FormFactor::NONE(0x02)` corresponde realmente a `Unknown`.
- `LPCAMM(0x14)` no está asignado en SMBIOS 3.10; podría ser una extensión intencional, pero no está documentada.

**[Impacto]:** Actualmente el parser usa valores literales en los mapas, por lo que estas constantes apenas afectan al flujo interno. Son, sin embargo, una API pública engañosa y una fuente de errores en futuros refactors.  
**[Sugerencia de solución]:** Corregir códigos y nombres. Documentar cualquier extensión no estándar. Centralizar código y nombre en una sola tabla o enum para evitar que constantes y mapas diverjan.

---

### 6. Cobertura incompleta de tecnologías SMBIOS válidas

**[Archivo/Línea]:** `src/dmi_constants.rs:46-60`  
**[Problema]:** Solo se reconocen ocho tecnologías. Quedan como `None`, entre otras, SDRAM, DDR2 FB-DIMM, LPDDR/LPDDR2/LPDDR3, HBM/HBM2, MRDIMM y LPDDR6.  
**[Impacto]:** Hardware válido aparece sin tipo. La API tampoco distingue entre “desconocido por el firmware” y “válido, pero no implementado por `raminfo`”.  
**[Sugerencia de solución]:** Completar el mapa conforme a la versión SMBIOS elegida o documentar explícitamente el alcance reducido. Un enum con una variante para códigos no reconocidos daría mayor precisión que depender únicamente de `Option<String>`.

---

### 7. Se construyen dispositivos completos que después se descartan

**[Archivo/Línea]:** `src/dmi.rs:108-179`, especialmente `141-153` y `163-171`  
**[Problema]:** Cada type 17 no lógico se convierte inmediatamente en `MemoryDevice`, con todos sus `String`, aunque finalmente se descarte por no pertenecer a memoria del sistema. Después se construye otro `Vec` para el resultado filtrado.  
**[Impacto]:** Allocations temporales y una asignación adicional. El algoritmo sigue siendo lineal; no es una ineficiencia grave debido al tamaño habitual de las tablas.  
**[Sugerencia de solución]:** Guardar inicialmente el handle y slices del área formateada/string-set. Filtrar al terminar y parsear solo los dispositivos seleccionados. Como optimización más pequeña, usar `retain()` y numerar los dispositivos en el mismo vector, evitando el segundo `collect()`.

No conviene filtrar inmediatamente contra `system_arrays`: el parser admite correctamente dispositivos que aparecen antes de su type 16.

---

### 8. Allocation de un vector de strings por dispositivo

**[Archivo/Línea]:** `src/dmi.rs:141-147`, `src/dmi.rs:185-188`, `src/dmi.rs:262-266`  
**[Problema]:** Cada dispositivo crea un `Vec<&[u8]>` para sus strings. En UTF-8 inválido, `from_utf8_lossy().trim().to_owned()` también puede producir una conversión temporal y luego otra copia.  
**[Impacto]:** Más allocations por módulo, aunque el número de strings suele ser pequeño.  
**[Sugerencia de solución]:** Pasar el string-set como slice y resolver los índices mediante un pequeño helper iterador, sin construir el vector. Mantener `String` para los valores dinámicos es razonable porque los dispositivos sobreviven al buffer DMI.

No recomendaría convertir todo el modelo a `Cow<'a, str>` sin una medición previa: propagaría lifetimes por la biblioteca y complicaría su API. Sí tendría sentido usar enums o `&'static str` para tecnología y factor de forma, cuyos valores ya son estáticos.

---

## Allocations y eficiencia de salida

### 9. Clonación profunda de todos los módulos para generar JSON

**[Archivo/Línea]:** `src/output.rs:7-12`, `src/output.rs:197-203`  
**[Problema]:** `json_report()` clona cada `MemoryDevice`, incluidos todos sus `String`, únicamente para serializarlo inmediatamente después.  
**[Impacto]:** Es la allocation evitable más clara del proyecto: duplica temporalmente todo el inventario durante la generación de JSON.  
**[Sugerencia de solución]:** Hacer que `JsonReport` tenga una vida asociada y serialice `&[&MemoryDevice]`, o al menos un `Vec<&MemoryDevice>`. Serde puede serializar referencias; no necesita adquirir la propiedad de los módulos. Después podría evaluarse si el derive `Clone` sigue siendo necesario.

---

### 10. Cuatro recorridos completos de `/proc/meminfo`

**[Archivo/Línea]:** `src/meminfo.rs:20-24`, `src/meminfo.rs:42-48`  
**[Problema]:** `memory_usage()` llama cuatro veces a `field_bytes()`, y cada llamada vuelve a recorrer las líneas desde el principio.  
**[Impacto]:** Bajo: sigue siendo O(n), el archivo es pequeño y solo se procesa una vez por ejecución. `read_to_string()` es apropiado aquí.  
**[Sugerencia de solución]:** Para simplificar y reducir trabajo, recorrer una sola vez, guardar los cuatro campos en `Option<u64>` y comprobar los ausentes al final. No es una optimización prioritaria ni justifica un parser más complejo.

---

### 11. Doble filtrado y vector intermedio al seleccionar una ranura

**[Archivo/Línea]:** `src/main.rs:61-89`  
**[Problema]:** Con `--slot`, primero se crea `matching` y después otro vector `selected`.  
**[Impacto]:** Una asignación y un recorrido adicionales sobre una lista normalmente muy pequeña.  
**[Sugerencia de solución]:** Combinar ambos filtros en un solo bucle, conservando un booleano que distinga “la ranura no existe” de “existe, pero está vacía”. No hace falta un `HashMap`: deben preservarse el orden y las coincidencias duplicadas.

---

## Errores y diseño

### 12. Se pierde la causa original de varios errores de E/S

**[Archivo/Línea]:** `src/errors.rs:24-42`, `src/dmi.rs:94-105`  
**[Problema]:** La implementación manual de `std::error::Error` es correcta, pero `From<io::Error>` convierte varios errores a `String`. Solo la variante `Io` conserva `source()`. La lectura DMI también reemplaza el error original por mensajes contextuales.  
**[Impacto]:** Los mensajes son útiles para el usuario, pero se pierde la cadena de causas y el `io::Error` original para consumidores de la biblioteca o logging posterior.  
**[Sugerencia de solución]:** Conservar `source: io::Error` junto al contexto y la clasificación. `thiserror` reduciría boilerplate, pero **no es necesario añadir otra dependencia**: puede hacerse perfectamente con la implementación manual actual.

---

### 13. El parser CLI es correcto a pequeña escala, pero la validación quedará dispersa al crecer

**[Archivo/Línea]:** `src/cli.rs:13-49`  
**[Problema]:** Inicialización, consumo de valores y validación de incompatibilidades están en la misma función. Además, el token posterior a `--slot` siempre se acepta como valor, incluso si es otro flag; el test de `cli.rs:78-82` fija ese comportamiento para `-h`.  
**[Impacto]:** No es un bug actual, pero añadir modos y flags aumentará las combinaciones que hay que validar y probar.  
**[Sugerencia de solución]:** Sin añadir Clap:

- Derivar `Default` para `Options`.
- Separar `parse()` de `validate()`.
- Extraer un helper para consumir valores de opciones.
- Decidir y documentar si los tokens que empiezan por `-` pueden ser nombres de ranura.
- Mantener las pruebas de incompatibilidades en ambos órdenes.

Para las cuatro opciones actuales, el parser manual es suficientemente legible.

---

### 14. `memory_devices()` mezcla recorrido binario, asociación y numeración

**[Archivo/Línea]:** `src/dmi.rs:108-179`  
**[Problema]:** La función gestiona cabeceras, terminadores, tipos SMBIOS, strings, construcción de dispositivos, asociación con arrays y numeración. `parse_memory_device()`, en cambio, es principalmente una extracción lineal y no necesita dividirse solo por su longitud.  
**[Impacto]:** Las reglas de recorrido —como la interpretación errónea de `0xff`— quedan acopladas a la lógica de dominio y son más difíciles de probar aisladamente.  
**[Sugerencia de solución]:** Extraer un iterador interno `structures(table)` que produzca `Structure { kind, handle, formatted, strings }`. Dejar en `memory_devices()` únicamente asociación, filtrado y construcción del resultado. Es una refactorización de claridad, no una urgencia de rendimiento.

---

## Código heredado y dependencias

### 15. Dependencias de fuzzing declaradas pero no utilizadas

**[Archivo/Línea]:** `Cargo.toml:11-14`, `src/dmi.rs:495-524`  
**[Problema]:** `arbitrary` y `libfuzzer-sys` no se referencian en `src/` ni `tests/`, y no existe un target de fuzzing. Solo se usa `fastrand`.  
**[Impacto]:** Dependencias, compilación y mantenimiento innecesarios; `cargo test` efectivamente las compila. También da la impresión de que existe infraestructura de fuzzing real cuando no la hay.  
**[Sugerencia de solución]:** Eliminarlas si solo se quieren smoke tests aleatorios, o mover la infraestructura a un harness real de fuzzing y conservar los casos encontrados como regresiones.

---

# 🟡 Testing

### 16. El test de longitud extendida es una tautología

**[Archivo/Línea]:** `tests/integration.rs:99-116`  
**[Problema]:** `assert!(result.is_ok() || result.is_err())` es cierto para cualquier `Result`. Solo detectaría un panic.  
**[Impacto]:** Una regresión que devuelva siempre error seguiría pasando. Actualmente el test, además, protege una interpretación SMBIOS que no debería existir.  
**[Sugerencia de solución]:** Sustituirlo por una estructura válida de 255 bytes y afirmar dispositivos, orden y campos concretos. Añadir por separado longitudes menores de cuatro y buffers truncados, exigiendo `InvalidData`.

---

### 17. Algunos tests negativos fallan antes de llegar al caso que anuncian

**[Archivo/Línea]:** `tests/integration.rs:9-31`, `tests/integration.rs:119-130`  
**[Problema]:**

- `test_empty_smbios_table` no incluye el doble NUL posterior al End-of-Table; no representa una tabla vacía bien formada.
- Los registros type 16 inline contienen relleno que hace que el recorrido continúe en posiciones no previstas.
- Los tests aceptan cualquier error mediante `is_err()`.

**[Impacto]:** Pueden pasar por un encabezado truncado o una desincronización anterior, no por la condición que pretenden comprobar.  
**[Sugerencia de solución]:** Usar builders SMBIOS comunes y afirmar la variante exacta:

- `[127, 4, 0, 0, 0, 0]` → tabla válida sin dispositivos → `NotFound`.
- EOT sin terminador → `InvalidData`.
- Strings sin terminador en un dispositivo alcanzable → `InvalidData`.

---

### 18. Los fixtures tienen oráculos demasiado débiles

**[Archivo/Línea]:** `tests/integration.rs:34-96`, `tests/integration.rs:132-144`  
**[Problema]:** Se comprueba principalmente que haya resultados o que exista algún instalado/vacío. `multi_array.bin` solo debe producir una lista no vacía, y `empty_system_array.bin` admite cualquier error.  
**[Impacto]:** Podrían desaparecer dispositivos, intercambiarse campos o ignorarse arrays sin que las pruebas fallen.  
**[Sugerencia de solución]:** Documentar la composición de cada fixture y afirmar:

- Número exacto de dispositivos instalados y vacíos.
- Orden, índices y locators.
- Un módulo completo con valores exactos.
- Arrays incluidos y excluidos.
- `NotFound` específicamente para un array válido sin dispositivos.

---

### 19. Las pruebas de salida validan subcadenas, no el contrato JSON/texto

**[Archivo/Línea]:** `src/output.rs:258-328`, `tests/integration.rs:51-86`  
**[Problema]:** JSON se valida con `contains()`, incluida la condición alternativa `"installed": false || "slot_index": 2`, aunque el esquema actual no contiene `installed`. Texto solo comprueba algunas etiquetas.  
**[Impacto]:** Cambios de esquema, campos omitidos, valores intercambiados o módulos vacíos pueden conservar la suite verde.  
**[Sugerencia de solución]:**

- Deserializar JSON y comparar claves y valores estructuralmente.
- Verificar los renombres `slot`, `bank`, `type`, `model`, `capacity_bytes` y `max_speed_mt_s`.
- Comprobar el esquema reducido de ranuras vacías y los `null` de instalados.
- Usar una salida dorada pequeña para un módulo canónico y un informe de uso completo.

---

### 20. Los tests denominados fuzz no comprueban invariantes ni facilitan reproducción

**[Archivo/Línea]:** `src/dmi.rs:495-524`  
**[Problema]:** Varios tests descartan el resultado. `fuzz_random_bytes()` genera bytes completamente arbitrarios, sin reportar semilla/entrada y sin afirmar propiedades cuando el parseo tiene éxito. `fuzz_minimal_valid` no contiene una tabla mínima válida.  
**[Impacto]:** Muchas entradas mueren en las primeras validaciones y aportan poca cobertura profunda. Un fallo sería más difícil de reproducir.  
**[Sugerencia de solución]:** Mutar una tabla válida: truncarla en cada posición, alterar longitudes, handles, terminadores e índices de strings. Registrar semilla y entrada ante fallo. Para cada `Ok`, comprobar al menos que la lista es coherente y que los índices son `1..=len`.

---

### 21. Faltan fronteras importantes del parser SMBIOS

**[Archivo/Línea]:** `src/dmi.rs:108-179`, `src/dmi.rs:185-309`, `src/dmi_constants.rs:46-136`  
**[Problema]:** La cobertura actual no fija suficientes contratos en:

- `read_structure_length()` con 0/1 bytes y longitudes `< 4`.
- Estructuras válidas de 255 bytes.
- Type 17 corto pero completo y type 17 de longitud mínima.
- Dispositivos lógicos `0x1f` y numeración posterior.
- Registros posteriores a type 127 y tablas sin type 127.
- Strings con índice cero/fuera de rango, espacios, vacías y UTF-8 inválido.
- Tamaños normales MiB, unidad KiB, `0xffff` y `0x8000`.
- Velocidad máxima normal/extendida, no solo la configurada.
- Ranks enmascarados y valor cero.
- Tabla completa de tecnologías y factores de forma.

**[Impacto]:** Errores de offsets, marcadores o filtrado podrían pasar desapercibidos.  
**[Sugerencia de solución]:** Pruebas tabla-driven para helpers y pequeños builders para los recorridos estructurales. Priorizar las fronteras públicas y los valores definidos por SMBIOS.

---

### 22. Faltan errores de formato y valores exactos en `meminfo`

**[Archivo/Línea]:** `src/meminfo.rs:42-65`, `src/meminfo.rs:71-84`, `tests/integration.rs:75-86`  
**[Problema]:** No se prueban unidad ausente/incorrecta, cantidad negativa o no numérica, campos ausentes individualmente, overflow al multiplicar por 1024, duplicados, valores cero o uso exactamente cero. El fixture realista solo comprueba desigualdades generales.  
**[Impacto]:** Podrían romperse mensajes, validaciones o conversiones sin detectarlo.  
**[Sugerencia de solución]:** Tabla de entradas inválidas con variante/mensaje esperado. Para el fixture, afirmar las seis cantidades exactas: 8 GiB totales, 4 GiB disponibles, 4 GiB usados y los tres valores de swap.

---

### 23. No hay pruebas reales del ejecutable

**[Archivo/Línea]:** `src/main.rs:10-59`, `src/cli.rs:63-96`, `src/main.rs:138-181`  
**[Problema]:** No se comprueban stdout, stderr, códigos de salida, prefijo `Error:`, argumentos no UTF-8 ni la propiedad de que `--help` y `--usage` no necesitan SMBIOS. Tampoco se prueban ayuda, slot duplicado, `--all` global o locators duplicados.  
**[Impacto]:** El núcleo está probado, pero el contrato visible de la CLI puede romperse de forma independiente.  
**[Sugerencia de solución]:** Usar `std::process::Command` con el binario generado por Cargo para ayuda y argumentos inválidos. Para los demás flujos, introducir una costura interna de readers/writers o rutas que permita ejecutar `run()` con fixtures, sin depender del host.

---

# 🟢 Estilo e idioms de Rust

### 24. `HashMap` y `once_cell` son innecesarios para estas tablas

**[Archivo/Línea]:** `src/dmi_constants.rs:1`, `src/dmi_constants.rs:46-60`, `src/dmi_constants.rs:111-136`, `Cargo.toml:9`  
**[Problema]:** Se inicializan dos mapas heap y se realiza hashing para consultar tablas diminutas indexadas por un byte.  
**[Impacto]:** Más código y una dependencia sin beneficio apreciable. El coste de ejecución es pequeño.  
**[Sugerencia de solución]:** Preferir `match` o una tabla estática, que también elimina la duplicación de códigos. Si se conserva inicialización perezosa, `std::sync::LazyLock` es el reemplazo directo moderno; `OnceLock::get_or_init` es otra opción. Con `match` puede eliminarse completamente `once_cell`.

---

### 25. Los `unwrap()` de salida son mayoritariamente acotados, pero pueden expresarse mejor

**[Archivo/Línea]:** `src/output.rs:25-203`  
**[Problema]:** Escribir en un `String` mediante `writeln!()` es efectivamente infalible, por lo que esos `unwrap()` no constituyen abuso. Los dos `serde_json::to_string_pretty().unwrap()` ocultan un posible error de serialización. `unreachable!()` en `93-96` depende de una comprobación previa de `installed()`.  
**[Impacto]:** Riesgo bajo con los modelos actuales, pero las funciones públicas ofrecen una API que puede hacer panic si evoluciona la serialización.  
**[Sugerencia de solución]:** Hacer `match` directo sobre `Installed`/`Empty` para eliminar `unreachable!()`. Valorar devolver `Result<String>` en JSON si la biblioteca quiere una política uniforme de errores. Los `unwrap()` de `fmt::Write` pueden mantenerse o sustituirse por un `expect()` que documente el invariante.

---

### 26. Copias y repetición evitables en el formateo de texto

**[Archivo/Línea]:** `src/output.rs:75-195`, `src/output.rs:234-250`  
**[Problema]:** `display_text()` actualmente solo hace `to_owned()`, y `display_optional()` crea `String` incluso cuando podría devolver `&str`. `text_report()` repite muchos bloques de formato.  
**[Impacto]:** Allocations pequeñas y una función larga, aunque lineal y comprensible.  
**[Sugerencia de solución]:** Implementar el escape real en `display_text()` y hacer que los fallbacks puedan devolver referencias cuando no haya transformación. Extraer secciones como identificación, organización y operación solo si reduce repetición sin introducir una abstracción prematura.

---

### 27. Atributos `#[allow(dead_code)]` heredados y rutas de fixtures mejorables

**[Archivo/Línea]:** `src/dmi.rs:69`, `src/dmi_constants.rs:19-108`, `tests/integration.rs:4-7`  
**[Problema]:** Hay muchos `allow(dead_code)` sobre elementos públicos, donde resultan innecesarios y pueden ocultar avisos futuros. Los fixtures se cargan con rutas relativas al directorio de ejecución.  
**[Impacto]:** Ruido, menor protección frente a código muerto y pruebas menos robustas si el binario de tests se ejecuta desde otro directorio.  
**[Sugerencia de solución]:** Eliminar los atributos innecesarios y conservar solo los justificados. Usar `include_bytes!`/`include_str!` o `CARGO_MANIFEST_DIR` para fixtures.

---

# Valoración técnica general

El proyecto tiene una base razonablemente buena:

- No usa `unsafe`.
- El recorrido principal protege la mayoría de los accesos con slices y `get()`.
- Emplea `checked_sub` y `checked_mul` donde corresponde.
- No hay clones excesivos en el parser SMBIOS ni bucles cuadráticos.
- Los nombres son, en general, descriptivos.
- El manejo manual de errores implementa correctamente `Display` y `std::error::Error`.
- La separación entre parseo, dominio y presentación facilita las pruebas.

Los problemas más importantes no son de compilación ni de rendimiento extremo, sino de **conformidad SMBIOS y fiabilidad de las pruebas**.

## Veredicto final: las 3 prioridades para llevarlo al siguiente nivel

1. **Corregir la conformidad y robustez del parser.**  
   Eliminar la longitud extendida inexistente, evitar el panic público y corregir las tablas SMBIOS. Junto a ello, cumplir el contrato de escape de texto.

2. **Convertir la suite en un oráculo fiable.**  
   Eliminar tests tautológicos y fixtures que fallan por el motivo equivocado; exigir variantes de error concretas, valores dorados y JSON estructural. Añadir regresiones para longitud 255, buffers de 0/1 bytes, mappings y controles de terminal.

3. **Eliminar propiedad y allocations innecesarias sin complicar la API.**  
   Serializar módulos por referencia, sustituir los mapas `once_cell` por enums/`match`, evitar parsear dispositivos que se descartarán y simplificar el string-set. Después de esos cambios claros, medir antes de introducir lifetimes o `Cow` en todo el modelo.
