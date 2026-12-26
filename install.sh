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
WORK_DIR=""
SPINNER_PID=""
SPINNER_COLOR=""
SPINNER_RESET=""
show_spinner=0
use_sudo=0
MINIMUM_RUST_VERSION=1.85 # Keep in sync with Cargo.toml.
UPSTREAM_URL=https://github.com/ffrangit/raminfo.git
offline=0
update_source=0

case "${1:-}" in
    --offline) offline=1 ;;
    --update) update_source=1 ;;
    -h|--help)
        printf '%s\n' 'Uso: ./install.sh [--update | --offline]' \
            '  --update   Trae los cambios de main desde GitHub antes de instalar.' \
            '  --offline  Instala desde la copia local y la caché, sin actualizar Rust.'
        exit 0
        ;;
    '') ;;
    *) printf 'Error: opción desconocida. Usa ./install.sh --help.\n' >&2; exit 1 ;;
esac
if (( $# > 1 )); then
    printf 'Error: elige una sola opción. Usa ./install.sh --help.\n' >&2
    exit 1
fi

run_privileged() {
    if (( use_sudo )); then
        sudo -- "$@"
    else
        "$@"
    fi
}

animate_step() {
    local label=$1 frame
    while kill -0 "$$" 2>/dev/null; do
        for frame in '■  ' ' ■ ' '  ■' ' ■ '; do
            printf '\r\033[2K  %s%s%s  %s…' \
                "$SPINNER_COLOR" "$frame" "$SPINNER_RESET" "$label" >&2
            sleep 0.14
        done
    done
}

stop_spinner() {
    if [[ -n "$SPINNER_PID" ]]; then
        kill "$SPINNER_PID" 2>/dev/null || true
        wait "$SPINNER_PID" 2>/dev/null || true
        SPINNER_PID=""
        printf '\r\033[2K' >&2
    fi
}

run_step() {
    local label=$1 status=0
    shift

    if (( show_spinner )); then
        animate_step "$label" &
        SPINNER_PID=$!
    else
        printf '%s...\n' "$label" >&2
    fi

    "$@" >"$WORK_DIR/step.log" 2>&1 || status=$?
    stop_spinner

    if (( status )); then
        printf 'Error durante la etapa «%s».\n' "$label" >&2
        cat -- "$WORK_DIR/step.log" >&2 || true
    elif (( show_spinner )); then
        printf '  ✓  %s\n' "$label" >&2
    fi
    return "$status"
}

cleanup() {
    local status=$?

    stop_spinner
    if [[ -n "$TEMP_BINARY" ]]; then
        run_privileged rm -f -- "$TEMP_BINARY" >/dev/null 2>&1 || true
    fi
    if [[ -n "$WORK_DIR" ]]; then
        rm -rf -- "$WORK_DIR" >/dev/null 2>&1 || true
    fi

    return "$status"
}

trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

missing_tools=0
for tool in uname realpath mktemp install mv rm mkdir cat cmp stat jq; do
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

installation_is_current() {
    [[ ! -L "$DESTINATION" && -f "$DESTINATION" && -x "$DESTINATION" ]] &&
        [[ "$(stat -c '%a' -- "$DESTINATION" 2>/dev/null)" == 755 ]] &&
        cmp -s -- "$1" "$DESTINATION" &&
        "$DESTINATION" --help >/dev/null 2>&1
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

if ! WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/raminfo-install.XXXXXX")"; then
    printf 'Error: no se pudo crear el directorio temporal del instalador.\n' >&2
    exit 1
fi

if [[ -t 2 && ${TERM:-dumb} != dumb ]] && command -v sleep >/dev/null 2>&1; then
    show_spinner=1
    if [[ -z ${NO_COLOR:-} ]]; then
        SPINNER_COLOR=$'\033[38;5;208m'
        SPINNER_RESET=$'\033[0m'
    fi
fi

official_checkout() {
    command -v git >/dev/null 2>&1 &&
        [[ "$(git rev-parse --show-toplevel 2>/dev/null)" == "$PROJECT_DIR" ]] || return 1
    case "$(git config --get-all remote.origin.url)" in
        https://github.com/ffrangit/raminfo|"$UPSTREAM_URL"|git@github.com:ffrangit/raminfo.git|ssh://git@github.com/ffrangit/raminfo.git) ;;
        *) return 1 ;;
    esac
}

clean_checkout() {
    local changes
    changes="$(git --no-optional-locks status --porcelain --untracked-files=normal)" &&
        [[ -z "$changes" ]]
}

update_checkout() {
    if ! official_checkout || [[ "$(git symbolic-ref --quiet --short HEAD)" != main ]]; then
        printf 'Error: --update requiere la rama main del repositorio oficial de raminfo.\n' >&2
        return 1
    fi
    if ! clean_checkout; then
        printf 'Error: guarda los cambios locales antes de usar --update.\n' >&2
        return 1
    fi

    local current latest current_script latest_script
    current="$(git rev-parse --verify HEAD)" || return 1
    run_step 'Buscando cambios de raminfo en GitHub' env GIT_TERMINAL_PROMPT=0 \
        git fetch --no-tags "$UPSTREAM_URL" refs/heads/main:refs/remotes/origin/main || return 1
    latest="$(git rev-parse --verify 'refs/remotes/origin/main^{commit}')" || return 1
    if [[ "$(git symbolic-ref --quiet --short HEAD)" != main || "$(git rev-parse --verify HEAD)" != "$current" ]] ||
        ! clean_checkout; then
        printf 'Error: la copia local cambió durante la consulta. Vuelve a ejecutar --update.\n' >&2
        return 1
    fi
    if [[ "$current" == "$latest" ]]; then
        return 0
    fi
    if ! git merge-base --is-ancestor "$current" "$latest"; then
        printf 'Error: la rama local tiene commits que no están en main de GitHub.\n' >&2
        return 1
    fi

    current_script="$(git rev-parse "$current:install.sh")" || return 1
    latest_script="$(git rev-parse "$latest:install.sh")" || return 1
    run_step 'Actualizando la copia local de raminfo' git merge --ff-only --no-autostash \
        --no-overwrite-ignore "$latest" || return 1
    if [[ "$current_script" != "$latest_script" ]]; then
        rm -rf -- "$WORK_DIR" || return 1
        WORK_DIR=""
        exec "$BASH" "$PROJECT_DIR/install.sh"
    fi
}

if (( update_source )); then
    update_checkout || exit 1
fi

if [[ -f "$DESTINATION" ]]; then
    printf 'Se detectó una instalación previa en %s.\n' "$DESTINATION"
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
    local installer="$WORK_DIR/rustup-init.sh"
    if [[ -z "$CARGO_BIN_DIR" ]]; then
        printf 'Error: HOME y CARGO_HOME no están definidos; no se puede localizar ni instalar rustup.\n' >&2
        return 1
    fi
    if ! command -v curl >/dev/null 2>&1 || ! command -v sh >/dev/null 2>&1; then
        printf 'Error: se necesitan curl y sh para instalar rustup.\n' >&2
        return 1
    fi

    if ! run_step 'Obteniendo rustup' curl -q --proto '=https' --tlsv1.2 --fail --location \
        --silent --show-error --connect-timeout 15 --max-time 120 --output "$installer" https://sh.rustup.rs; then
        printf 'Error: no se pudo descargar rustup. Comprueba tu conexión y vuelve a intentarlo.\n' >&2
        return 1
    fi
    if [[ ! -s "$installer" ]]; then
        printf 'Error: la descarga del instalador de rustup está vacía.\n' >&2
        return 1
    fi

    if ! run_step 'Instalando Rust y Cargo' sh "$installer" -y --no-modify-path \
        --profile minimal --default-toolchain stable; then
        printf 'Error: el instalador de rustup no pudo completar la instalación.\n' >&2
        return 1
    fi
}

rustup_manages_rust() {
    local rustup_command=$1 compiler builder managed_compiler managed_builder
    compiler="$(type -P rustc)" && builder="$(type -P cargo)" || return 1
    if [[ "$compiler" -ef "$rustup_command" && "$builder" -ef "$rustup_command" ]]; then
        return 0
    fi
    managed_compiler="$(RUSTUP_AUTO_INSTALL_TOOLCHAIN=0 "$rustup_command" which rustc 2>/dev/null)" &&
        managed_builder="$(RUSTUP_AUTO_INSTALL_TOOLCHAIN=0 "$rustup_command" which cargo 2>/dev/null)" &&
        [[ ( "$compiler" -ef "$rustup_command" || "$compiler" -ef "$managed_compiler" ) &&
           ( "$builder" -ef "$rustup_command" || "$builder" -ef "$managed_builder" ) ]]
}

ensure_rust() {
    local rustup_command response read_prompt active_rust=0
    activate_rust && active_rust=1
    rustup_command="$(command -v rustup || true)"
    if [[ -n "$CARGO_BIN_DIR" && -z "$rustup_command" && -x "$CARGO_BIN_DIR/rustup" ]]; then
        rustup_command="$CARGO_BIN_DIR/rustup"
    fi
    if (( active_rust )) &&
        { (( offline )) || [[ -z "$rustup_command" ]] || ! rustup_manages_rust "$rustup_command"; }; then
        return 0
    fi

    if [[ -n "$rustup_command" ]]; then
        RUSTC_COMMAND=("$rustup_command" run stable rustc)
        CARGO_COMMAND=("$rustup_command" run stable cargo)
        if rust_available; then
            if (( ! offline )); then
                if ! run_step 'Buscando actualizaciones de Rust y Cargo' "$rustup_command" \
                    update stable --no-self-update; then
                    printf 'Aviso: se usará el toolchain estable disponible localmente.\n' >&2
                fi
                rust_available || return 1
            fi
            return 0
        fi
    fi
    if (( offline )); then
        printf 'Error: --offline requiere un toolchain compatible ya instalado.\n' >&2
        return 1
    fi

    if (( ! active_rust )); then
        printf 'Para compilar raminfo se necesitan Rust y Cargo %s o posteriores.\n' "$MINIMUM_RUST_VERSION"
    fi
    if [[ -n "$rustup_command" ]]; then
        read_prompt='¿Deseas instalar el toolchain estable necesario mediante rustup? [s/N] '
    else
        read_prompt='¿Deseas descargar e instalar Rust mediante el instalador oficial de rustup? [s/N] '
    fi

    if ! read -r -p "$read_prompt" response && (( ! active_rust )); then
        printf '\nError: no se pudo leer la confirmación. Instalación cancelada.\n' >&2
        return 1
    fi

    case "${response,,}" in
        s|si|sí)
            ;;
        *)
            if (( active_rust )); then
                RUSTC_COMMAND=(rustc)
                CARGO_COMMAND=(cargo)
                rust_available
                return $?
            fi
            printf 'Instalación cancelada; no se realizaron cambios.\n'
            exit 0
            ;;
    esac

    if [[ -n "$rustup_command" ]]; then
        if ! run_step 'Descargando el toolchain estable' "$rustup_command" \
            toolchain install stable --profile minimal --no-self-update; then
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

RAMINFO_BUILD_COMMIT=""
if official_checkout && clean_checkout &&
    git merge-base --is-ancestor HEAD refs/remotes/origin/main 2>/dev/null; then
    RAMINFO_BUILD_COMMIT="$(git rev-parse --verify HEAD 2>/dev/null || true)"
fi

compile_raminfo() {
    local flags=()
    if (( offline )); then
        flags+=(--offline)
    fi
    RAMINFO_BUILD_COMMIT="$RAMINFO_BUILD_COMMIT" RUSTUP_AUTO_INSTALL_TOOLCHAIN=0 \
        "${CARGO_COMMAND[@]}" build --release --locked "${flags[@]}" --target "$RUST_HOST" \
        --package raminfo --bin raminfo --message-format=json-render-diagnostics |
        jq -nRer --arg manifest "$PROJECT_DIR/Cargo.toml" '
            [inputs | fromjson? | objects
                | select(.reason == "compiler-artifact" and .manifest_path == $manifest)
                | select(.target.name == "raminfo" and .target.kind == ["bin"])
                | .executable | strings | select(startswith("/"))]
            | select(length == 1) | .[0]
        ' >"$WORK_DIR/executable"
}

ensure_rust || exit 1

printf 'Usando %s.\n' "$RUST_VERSION"
if ! run_step 'Preparando dependencias y compilando raminfo' compile_raminfo; then
    printf 'Error: falló la compilación o Cargo no informó un único ejecutable de raminfo. No se modificó la instalación existente.\n' >&2
    exit 1
fi
BINARY="$(<"$WORK_DIR/executable")"

if [[ ! -f "$BINARY" || ! -x "$BINARY" ]]; then
    printf 'Error: no se encontró un binario ejecutable en %s.\n' "$BINARY" >&2
    exit 1
fi
if ! run_step 'Verificando el ejecutable' "$BINARY" --help; then
    printf 'Error: el binario compilado no pudo arrancar. No se modificó la instalación existente.\n' >&2
    exit 1
fi

check_destination || exit 1
if installation_is_current "$BINARY"; then
    printf 'Raminfo ya está actualizado en %s.\n' "$DESTINATION"
    exit 0
fi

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

if [[ ! -f "$TEMP_BINARY" || ! -x "$TEMP_BINARY" ]] ||
    ! run_step 'Verificando la copia de instalación' "$TEMP_BINARY" --help; then
    printf 'Error: el binario temporal no pudo arrancar. La versión anterior permanece intacta.\n' >&2
    exit 1
fi

check_destination || exit 1
if installation_is_current "$TEMP_BINARY"; then
    printf 'Raminfo ya está actualizado en %s.\n' "$DESTINATION"
    exit 0
fi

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
