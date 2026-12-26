#!/usr/bin/env bash

if [ -z "${BASH_VERSION:-}" ]; then
    printf 'Error: este instalador requiere Bash. Ejecuta ./install.sh.\n' >&2
    exit 1
fi

set -euo pipefail

PROJECT_DIR="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
INSTALL_PARENT="/usr/local"
INSTALL_DIR="$INSTALL_PARENT/bin"
DESTINATION="$INSTALL_DIR/raminfo"
TEMP_BINARY=""
RUSTUP_INSTALLER=""
use_sudo=0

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
for tool in uname dirname mktemp install mv rm mkdir jq; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        printf 'Error: no se encontró la herramienta necesaria %s.\n' "$tool" >&2
        missing_tools=1
    fi
done
if (( missing_tools )); then
    printf 'Instala las utilidades básicas del sistema y vuelve a ejecutar el instalador.\n' >&2
    exit 1
fi

mv_supports_t=0
if [[ "$(mv --help 2>&1 || true)" == *"--no-target-directory"* ]]; then
    mv_supports_t=1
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

if [[ ! -e "$INSTALL_DIR" ]]; then
    if [[ ! -d "$INSTALL_PARENT" ]]; then
        printf 'Error: no existe el directorio padre %s; no se creará ninguna otra ruta.\n' "$INSTALL_PARENT" >&2
        exit 1
    fi

    if [[ ! -w "$INSTALL_PARENT" || ! -x "$INSTALL_PARENT" ]]; then
        if ! command -v sudo >/dev/null 2>&1; then
            printf 'Error: se necesita crear %s, pero no tienes permisos y sudo no está disponible.\n' "$INSTALL_DIR" >&2
            exit 1
        fi
        use_sudo=1
    fi

    printf 'Creando el directorio de instalación %s...\n' "$INSTALL_DIR"
    if ! run_privileged mkdir -- "$INSTALL_DIR"; then
        printf 'Error: no se pudo crear el directorio de instalación %s.\n' "$INSTALL_DIR" >&2
        exit 1
    fi
elif [[ ! -d "$INSTALL_DIR" ]]; then
    printf 'Error: %s existe y no es un directorio.\n' "$INSTALL_DIR" >&2
    exit 1
fi

if [[ -L "$DESTINATION" ]]; then
    printf 'Error: %s es un enlace simbólico. No se actualizará automáticamente.\n' "$DESTINATION" >&2
    printf 'Revisa el destino del enlace y retíralo manualmente si deseas instalar ahí.\n' >&2
    exit 1
fi

if [[ -e "$DESTINATION" && ! -f "$DESTINATION" ]]; then
    printf 'Error: %s existe y no es un archivo regular. No se modificará.\n' "$DESTINATION" >&2
    exit 1
fi

if [[ -f "$DESTINATION" ]]; then
    printf 'Se detectó una instalación previa en %s; se actualizará al finalizar la compilación.\n' "$DESTINATION"
elif command -v raminfo >/dev/null 2>&1; then
    printf 'Se detectó otro raminfo en %s; esa copia no se modificará.\n' "$(command -v raminfo)"
fi

if [[ ! -w "$INSTALL_DIR" || ! -x "$INSTALL_DIR" ]]; then
    if ! command -v sudo >/dev/null 2>&1; then
        printf 'Error: no tienes permisos para escribir en %s y sudo no está disponible.\n' "$INSTALL_DIR" >&2
        printf 'Pide a un administrador que instale el ejecutable de raminfo en %s.\n' "$DESTINATION" >&2
        exit 1
    fi
    use_sudo=1
fi

if [[ -n "${CARGO_HOME:-}" ]]; then
    CARGO_BIN_DIR="$CARGO_HOME/bin"
elif [[ -n "${HOME:-}" ]]; then
    CARGO_BIN_DIR="$HOME/.cargo/bin"
else
    CARGO_BIN_DIR=""
fi

rust_available() {
    command -v rustc >/dev/null 2>&1 &&
        command -v cargo >/dev/null 2>&1 &&
        rustc --version >/dev/null 2>&1 &&
        cargo --version >/dev/null 2>&1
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

if ! activate_rust; then
    rustup_available=0
    if command -v rustup >/dev/null 2>&1; then
        rustup_available=1
    elif [[ -n "$CARGO_BIN_DIR" && -x "$CARGO_BIN_DIR/rustup" ]]; then
        export PATH="$CARGO_BIN_DIR${PATH:+:$PATH}"
        rustup_available=1
    fi

    if [[ -z "$CARGO_BIN_DIR" ]]; then
        printf 'Error: HOME y CARGO_HOME no están definidos; no se puede localizar ni instalar rustup.\n' >&2
        exit 1
    fi

    printf 'Rust y Cargo son necesarios para compilar raminfo, pero no hay una instalación utilizable.\n'
    if (( rustup_available )); then
        printf 'Se detectó una instalación existente de rustup; no se reinstalará.\n'
        read_prompt='¿Deseas instalar el toolchain estable necesario mediante rustup? [s/N] '
    else
        read_prompt='¿Deseas descargar e instalar Rust mediante el instalador oficial de rustup? [s/N] '
    fi

    if ! read -r -p "$read_prompt" response; then
        printf '\nError: no se pudo leer la confirmación. Instalación cancelada.\n' >&2
        exit 1
    fi

    case "${response,,}" in
        s|si|sí)
            ;;
        *)
            printf 'Instalación cancelada; no se realizaron cambios.\n'
            exit 0
            ;;
    esac

    if (( rustup_available )); then
        printf 'Instalando el toolchain estable con el perfil mínimo...\n'
        if ! rustup toolchain install stable --profile minimal; then
            printf 'Error: rustup no pudo instalar el toolchain estable. Comprueba tu conexión y vuelve a intentarlo.\n' >&2
            exit 1
        fi
        # Activa stable solo en este proceso y conserva el toolchain predeterminado del usuario.
        export RUSTUP_TOOLCHAIN=stable
    else
        if ! command -v curl >/dev/null 2>&1; then
            printf 'Error: se necesita curl para descargar rustup. Instala curl y vuelve a ejecutar este script.\n' >&2
            exit 1
        fi
        if ! command -v sh >/dev/null 2>&1; then
            printf 'Error: no se encontró sh para ejecutar el instalador oficial de rustup.\n' >&2
            exit 1
        fi

        if ! RUSTUP_INSTALLER="$(mktemp "${TMPDIR:-/tmp}/raminfo-rustup.XXXXXX")"; then
            RUSTUP_INSTALLER=""
            printf 'Error: no se pudo crear un archivo temporal para el instalador de rustup.\n' >&2
            exit 1
        fi

        printf 'Descargando el instalador oficial de rustup mediante HTTPS...\n'
        if ! curl --proto '=https' --tlsv1.2 --fail --location --silent --show-error \
            --output "$RUSTUP_INSTALLER" https://sh.rustup.rs; then
            printf 'Error: no se pudo descargar rustup. Comprueba tu conexión y vuelve a intentarlo.\n' >&2
            exit 1
        fi
        if [[ ! -s "$RUSTUP_INSTALLER" ]]; then
            printf 'Error: la descarga del instalador de rustup está vacía.\n' >&2
            exit 1
        fi

        printf 'Instalando Rust con el perfil mínimo y sin modificar la configuración del shell...\n'
        if ! sh "$RUSTUP_INSTALLER" -y --no-modify-path --profile minimal --default-toolchain stable; then
            printf 'Error: el instalador de rustup no pudo completar la instalación.\n' >&2
            exit 1
        fi

        rm -f -- "$RUSTUP_INSTALLER"
        RUSTUP_INSTALLER=""
    fi

    if ! activate_rust; then
        printf 'Error: la instalación terminó, pero Rust y Cargo no están disponibles para este proceso.\n' >&2
        exit 1
    fi
fi

printf 'Usando %s.\n' "$(rustc --version)"
printf 'Compilando raminfo en modo release...\n'
cd "$PROJECT_DIR"
if ! BINARY="$(
    cargo build --release --locked --package raminfo --bin raminfo --message-format=json-render-diagnostics |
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

if [[ ! -f "$TEMP_BINARY" || ! -x "$TEMP_BINARY" ]]; then
    printf 'Error: el binario temporal no es ejecutable. La versión anterior permanece intacta.\n' >&2
    exit 1
fi

replace_binary() {
    if (( mv_supports_t )); then
        run_privileged mv -fT -- "$TEMP_BINARY" "$DESTINATION"
        return
    fi

    if [[ -d "$DESTINATION" ]]; then
        printf 'Error: el destino %s se convirtió en un directorio; no se reemplazará.\n' "$DESTINATION" >&2
        return 1
    fi
    run_privileged mv -f -- "$TEMP_BINARY" "$DESTINATION"
}

if ! replace_binary; then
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
