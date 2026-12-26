#!/usr/bin/env bash

if [ -z "${BASH_VERSION:-}" ]; then
    printf 'Error: este instalador requiere Bash. Ejecuta ./install.sh.\n' >&2
    exit 1
fi

set -euo pipefail

INSTALL_PARENT="/usr/local"
INSTALL_DIR="$INSTALL_PARENT/bin"
DESTINATION="$INSTALL_DIR/raminfo"
TEMP_BINARY=""
RUSTUP_INSTALLER=""
use_sudo=0
MINIMUM_RUST_VERSION=1.85 # Keep in sync with Cargo.toml.

run_privileged() {
    if (( use_sudo )); then
        sudo -- "$@"
    else
        "$@"
    fi
}

cleanup() {
    local status=$?

    if [[ -n "$TEMP_BINARY" ]]; then
        run_privileged rm -f -- "$TEMP_BINARY" >/dev/null 2>&1 || true
    fi
    if [[ -n "$RUSTUP_INSTALLER" ]]; then
        rm -f -- "$RUSTUP_INSTALLER" >/dev/null 2>&1 || true
    fi

    return "$status"
}

trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

missing_tools=0
for tool in uname realpath mktemp install mv rm mkdir jq; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Error: no se encontró la herramienta necesaria %s.\n' "$tool" >&2
        missing_tools=1
    fi
done
if (( missing_tools )); then
    printf 'Instala las utilidades básicas del sistema y vuelve a ejecutar el instalador.\n' >&2
    exit 1
fi

if ! mv -T --help >/dev/null 2>&1; then
    printf 'Error: el instalador necesita una versión de mv que admita -T.\n' >&2
    exit 1
fi

if [[ "$(uname -s)" != "Linux" ]]; then
    printf 'Error: raminfo y este instalador solo son compatibles con Linux.\n' >&2
    exit 1
fi

if (( EUID == 0 )); then
    printf 'Error: ejecuta ./install.sh como usuario normal, no como root.\n' >&2
    printf 'El script solicitará sudo únicamente para instalar el binario si es necesario.\n' >&2
    exit 1
fi

if ! SCRIPT_PATH="$(realpath -e -- "${BASH_SOURCE[0]}")" ||
    ! CDPATH= cd -P -- "${SCRIPT_PATH%/*}/"; then
    printf 'Error: no se pudo localizar el directorio de install.sh.\n' >&2
    exit 1
fi
PROJECT_DIR="$PWD"
if [[ ! -f "$PROJECT_DIR/Cargo.toml" ]]; then
    printf 'Error: no existe Cargo.toml junto a install.sh en %s.\n' "$PROJECT_DIR" >&2
    exit 1
fi

check_destination() {
    if [[ ! -d "$INSTALL_PARENT" ]]; then
        printf 'Error: no existe el directorio padre %s.\n' "$INSTALL_PARENT" >&2
        return 1
    fi
    if [[ ( -e "$INSTALL_DIR" || -L "$INSTALL_DIR" ) && ! -d "$INSTALL_DIR" ]]; then
        printf 'Error: %s existe y no es un directorio accesible.\n' "$INSTALL_DIR" >&2
        return 1
    fi
    if [[ -L "$DESTINATION" ]]; then
        printf 'Error: %s es un enlace simbólico. No se actualizará automáticamente.\n' "$DESTINATION" >&2
        return 1
    fi
    if [[ -e "$DESTINATION" && ! -f "$DESTINATION" ]]; then
        printf 'Error: %s existe y no es un archivo regular. No se modificará.\n' "$DESTINATION" >&2
        return 1
    fi
}

select_install_privileges() {
    local directory=$INSTALL_PARENT
    if [[ -d "$INSTALL_DIR" ]]; then
        directory=$INSTALL_DIR
    fi
    use_sudo=0
    if [[ ! -w "$directory" || ! -x "$directory" ]]; then
        if ! command -v sudo >/dev/null 2>&1; then
            printf 'Error: faltan permisos para escribir en %s y sudo no está disponible.\n' "$directory" >&2
            return 1
        fi
        use_sudo=1
    fi
}

check_destination || exit 1
select_install_privileges || exit 1

if [[ -f "$DESTINATION" ]]; then
    printf 'Se detectó una instalación previa en %s; se actualizará al finalizar la compilación.\n' "$DESTINATION"
elif command -v raminfo >/dev/null 2>&1; then
    printf 'Se detectó otro raminfo en %s; esa copia no se modificará.\n' "$(command -v raminfo)"
fi

if [[ -n "${CARGO_HOME:-}" ]]; then
    CARGO_BIN_DIR="$CARGO_HOME/bin"
elif [[ -n "${HOME:-}" ]]; then
    CARGO_BIN_DIR="$HOME/.cargo/bin"
else
    CARGO_BIN_DIR=""
fi

RUSTC_COMMAND=(rustc)
CARGO_COMMAND=(cargo)

rust_version_supported() {
    local version_pattern='^[^[:space:]]+[[:space:]]+([0-9]+)\.([0-9]+)\.[0-9]+'
    [[ "$1" =~ $version_pattern ]] &&
        (( 10#${BASH_REMATCH[1]} > ${MINIMUM_RUST_VERSION%.*} ||
            (10#${BASH_REMATCH[1]} == ${MINIMUM_RUST_VERSION%.*} &&
                10#${BASH_REMATCH[2]} >= ${MINIMUM_RUST_VERSION#*.}) ))
}

rust_available() {
    local rustc_info cargo_version
    local host_pattern=$'\nhost: ([^[:space:]]+)'

    rustc_info="$(RUSTUP_AUTO_INSTALL_TOOLCHAIN=0 "${RUSTC_COMMAND[@]}" -vV 2>/dev/null)" &&
        cargo_version="$(RUSTUP_AUTO_INSTALL_TOOLCHAIN=0 "${CARGO_COMMAND[@]}" --version 2>/dev/null)" &&
        rust_version_supported "$rustc_info" &&
        rust_version_supported "$cargo_version" &&
        [[ "$rustc_info" =~ $host_pattern ]] || return 1

    RUST_HOST="${BASH_REMATCH[1]}"
    RUST_VERSION="${rustc_info%%$'\n'*}"
}

activate_rust() {
    if rust_available; then
        return 0
    fi

    if [[ -n "$CARGO_BIN_DIR" && -x "$CARGO_BIN_DIR/rustc" && -x "$CARGO_BIN_DIR/cargo" ]]; then
        export PATH="$CARGO_BIN_DIR${PATH:+:$PATH}"
    fi

    rust_available
}

download_rustup() {
    if [[ -z "$CARGO_BIN_DIR" ]]; then
        printf 'Error: HOME y CARGO_HOME no están definidos; no se puede localizar ni instalar rustup.\n' >&2
        return 1
    fi
    if ! command -v curl >/dev/null 2>&1 || ! command -v sh >/dev/null 2>&1; then
        printf 'Error: se necesitan curl y sh para instalar rustup.\n' >&2
        return 1
    fi

    if ! RUSTUP_INSTALLER="$(mktemp "${TMPDIR:-/tmp}/raminfo-rustup.XXXXXX")"; then
        printf 'Error: no se pudo crear un archivo temporal para el instalador de rustup.\n' >&2
        return 1
    fi

    printf 'Descargando el instalador oficial de rustup mediante HTTPS...\n'
    if ! curl -q --proto '=https' --tlsv1.2 --fail --location --silent --show-error \
        --connect-timeout 15 --max-time 120 --output "$RUSTUP_INSTALLER" https://sh.rustup.rs; then
        printf 'Error: no se pudo descargar rustup. Comprueba tu conexión y vuelve a intentarlo.\n' >&2
        return 1
    fi
    if [[ ! -s "$RUSTUP_INSTALLER" ]]; then
        printf 'Error: la descarga del instalador de rustup está vacía.\n' >&2
        return 1
    fi

    printf 'Instalando Rust con el perfil mínimo y sin modificar la configuración del shell...\n'
    if ! sh "$RUSTUP_INSTALLER" -y --no-modify-path --profile minimal --default-toolchain stable; then
        printf 'Error: el instalador de rustup no pudo completar la instalación.\n' >&2
        return 1
    fi
}

ensure_rust() {
    if activate_rust; then
        return 0
    fi

    local rustup_command response read_prompt
    rustup_command="$(command -v rustup || true)"
    if [[ -n "$CARGO_BIN_DIR" && -z "$rustup_command" && -x "$CARGO_BIN_DIR/rustup" ]]; then
        rustup_command="$CARGO_BIN_DIR/rustup"
    fi
    if [[ -n "$rustup_command" ]]; then
        RUSTC_COMMAND=("$rustup_command" run stable rustc)
        CARGO_COMMAND=("$rustup_command" run stable cargo)
        if rust_available; then
            return 0
        fi
    fi

    printf 'Para compilar raminfo se necesitan Rust y Cargo %s o posteriores.\n' "$MINIMUM_RUST_VERSION"
    if [[ -n "$rustup_command" ]]; then
        read_prompt='¿Deseas instalar el toolchain estable necesario mediante rustup? [s/N] '
    else
        read_prompt='¿Deseas descargar e instalar Rust mediante el instalador oficial de rustup? [s/N] '
    fi

    if ! read -r -p "$read_prompt" response; then
        printf '\nError: no se pudo leer la confirmación. Instalación cancelada.\n' >&2
        return 1
    fi

    case "${response,,}" in
        s|si|sí)
            ;;
        *)
            printf 'Instalación cancelada; no se realizaron cambios.\n'
            exit 0
            ;;
    esac

    if [[ -n "$rustup_command" ]]; then
        printf 'Instalando el toolchain estable con el perfil mínimo...\n'
        if ! "$rustup_command" toolchain install stable --profile minimal; then
            printf 'Error: rustup no pudo instalar el toolchain estable. Comprueba tu conexión y vuelve a intentarlo.\n' >&2
            return 1
        fi
    else
        download_rustup || return 1
        rustup_command="$CARGO_BIN_DIR/rustup"
        RUSTC_COMMAND=("$rustup_command" run stable rustc)
        CARGO_COMMAND=("$rustup_command" run stable cargo)
    fi

    if ! rust_available; then
        printf 'Error: el toolchain stable de rustup no proporciona Rust y Cargo %s o posteriores.\n' "$MINIMUM_RUST_VERSION" >&2
        return 1
    fi
}

ensure_rust || exit 1

printf 'Usando %s.\n' "$RUST_VERSION"
printf 'Compilando raminfo en modo release...\n'
if ! BINARY="$(
    "${CARGO_COMMAND[@]}" build --release --locked --target "$RUST_HOST" \
        --package raminfo --bin raminfo --message-format=json-render-diagnostics |
        jq -nRer --arg manifest "$PROJECT_DIR/Cargo.toml" '
            [inputs | fromjson? | objects
                | select(.reason == "compiler-artifact" and .manifest_path == $manifest)
                | select(.target.name == "raminfo" and .target.kind == ["bin"])
                | .executable | strings | select(startswith("/"))]
            | select(length == 1) | .[0]
        '
)"; then
    printf 'Error: falló la compilación o Cargo no informó un único ejecutable de raminfo. No se modificó la instalación existente.\n' >&2
    exit 1
fi

if [[ ! -f "$BINARY" || ! -x "$BINARY" ]]; then
    printf 'Error: no se encontró un binario ejecutable en %s.\n' "$BINARY" >&2
    exit 1
fi
if ! "$BINARY" --help >/dev/null; then
    printf 'Error: el binario compilado no pudo arrancar. No se modificó la instalación existente.\n' >&2
    exit 1
fi

check_destination || exit 1
select_install_privileges || exit 1
if [[ ! -d "$INSTALL_DIR" ]]; then
    printf 'Creando el directorio de instalación %s...\n' "$INSTALL_DIR"
    if ! run_privileged mkdir -p -- "$INSTALL_DIR"; then
        printf 'Error: no se pudo crear el directorio de instalación %s.\n' "$INSTALL_DIR" >&2
        exit 1
    fi
    select_install_privileges || exit 1
fi

printf 'Preparando la instalación en %s...\n' "$DESTINATION"
if (( use_sudo )); then
    printf 'Se utilizará sudo únicamente para crear el temporal e instalar el binario.\n'
fi

if ! TEMP_BINARY="$(run_privileged mktemp "$INSTALL_DIR/.raminfo.install.XXXXXX")"; then
    TEMP_BINARY=""
    printf 'Error: no se pudo crear un archivo temporal en %s.\n' "$INSTALL_DIR" >&2
    exit 1
fi

if ! run_privileged install -m 755 -- "$BINARY" "$TEMP_BINARY"; then
    printf 'Error: no se pudo preparar el binario de instalación. La versión anterior permanece intacta.\n' >&2
    exit 1
fi

if [[ ! -f "$TEMP_BINARY" || ! -x "$TEMP_BINARY" ]] || ! "$TEMP_BINARY" --help >/dev/null; then
    printf 'Error: el binario temporal no pudo arrancar. La versión anterior permanece intacta.\n' >&2
    exit 1
fi

check_destination || exit 1
if ! run_privileged mv -fT -- "$TEMP_BINARY" "$DESTINATION"; then
    printf 'Error: no se pudo completar la instalación. La versión anterior permanece intacta.\n' >&2
    exit 1
fi
TEMP_BINARY=""

if [[ ! -f "$DESTINATION" || ! -x "$DESTINATION" ]]; then
    printf 'Error: no se pudo verificar el ejecutable instalado en %s.\n' "$DESTINATION" >&2
    exit 1
fi

printf 'Instalación completada: %s\n' "$DESTINATION"
printf 'Ejecuta raminfo --help para ver las opciones disponibles.\n'
printf 'También puedes ejecutar raminfo --usage sin privilegios.\n'
