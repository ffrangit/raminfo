#!/usr/bin/env bash

set -euo pipefail

PROJECT_DIR="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
BINARY="$PROJECT_DIR/target/release/raminfo"
INSTALL_DIR="/usr/local/bin"
DESTINATION="$INSTALL_DIR/raminfo"

if (( EUID == 0 )); then
    printf 'Error: ejecuta ./install.sh como usuario normal.\n' >&2
    printf 'El script solicitará sudo únicamente para instalar el binario si es necesario.\n' >&2
    exit 1
fi

missing_tools=0
for tool in rustc cargo; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Error: no se encontró %s.\n' "$tool" >&2
        missing_tools=1
    fi
done

if (( missing_tools )); then
    printf 'Instala Rust y Cargo siguiendo https://www.rust-lang.org/tools/install o mediante los paquetes de tu distribución.\n' >&2
    printf 'Después, vuelve a ejecutar ./install.sh.\n' >&2
    exit 1
fi

if [[ ! -d "$INSTALL_DIR" ]]; then
    printf 'Error: el directorio de instalación %s no existe.\n' "$INSTALL_DIR" >&2
    exit 1
fi

use_sudo=0
if [[ ! -w "$INSTALL_DIR" ]]; then
    if ! command -v sudo >/dev/null 2>&1; then
        printf 'Error: no tienes permisos para escribir en %s y sudo no está disponible.\n' "$INSTALL_DIR" >&2
        printf 'Pide a un administrador que instale %s como %s.\n' "$BINARY" "$DESTINATION" >&2
        exit 1
    fi
    use_sudo=1
fi

cd "$PROJECT_DIR"

printf 'Compilando raminfo en modo release...\n'
if ! cargo build --release; then
    printf 'Error: la compilación de raminfo falló.\n' >&2
    exit 1
fi

if [[ ! -f "$BINARY" ]]; then
    printf 'Error: la compilación terminó, pero no se encontró %s.\n' "$BINARY" >&2
    exit 1
fi

if [[ ! -x "$BINARY" ]]; then
    printf 'Error: el binario compilado %s no tiene permisos de ejecución.\n' "$BINARY" >&2
    exit 1
fi

install_binary() {
    if (( use_sudo )); then
        sudo -- install -m 755 -- "$BINARY" "$DESTINATION"
    else
        install -m 755 -- "$BINARY" "$DESTINATION"
    fi
}

printf 'Instalando raminfo en %s...\n' "$DESTINATION"
if (( use_sudo )); then
    printf 'Se utilizará sudo únicamente para copiar el binario.\n'
fi

if ! install_binary; then
    printf 'Error: no se pudo instalar raminfo en %s.\n' "$DESTINATION" >&2
    exit 1
fi

if [[ ! -f "$DESTINATION" || ! -x "$DESTINATION" ]]; then
    printf 'Error: no se pudo verificar el ejecutable instalado en %s.\n' "$DESTINATION" >&2
    exit 1
fi

printf 'Instalación completada: %s\n' "$DESTINATION"
printf 'Ejecuta raminfo --help para ver las opciones disponibles.\n'
printf 'También puedes ejecutar raminfo --usage sin privilegios.\n'
