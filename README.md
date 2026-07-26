## raminfo

Herramienta escrita en Rust para mostrar información de la memoria RAM en sistemas Linux.

## Características:

- Detecta el tipo de memoria (DDR4/DDR5)
- Muestra fabricante del módulo RAM
- Muestra modelo del módulo
- Obtiene la capacidad total de memoria
- Muestra la velocidad de la RAM

## Requisitos:

- Linux
- Rust para compilar
- dmidecode instalado

Instalación de dmidecode:

Arch Linux:

```sudo pacman -S dmidecode```

Debian/Ubuntu:

```sudo apt install dmidecode```

Compilación:

Clonar el repositorio:

``git clone https://github.com/ffrangit/raminfo.git

cd raminfo```


Compilar:

```cargo build --release```

Ejecución:

El programa necesita permisos de administrador porque accede a información del hardware.

Ejecutar:

```sudo ./target/release/raminfo```

## Instalación opcional:

Para ejecutar el programa desde cualquier ubicación:

sudo cp target/release/raminfo /usr/local/bin/

Luego:

sudo raminfo

## Notas:

- La información del módulo RAM se obtiene desde la interfaz SPD disponible en Linux.
- La velocidad de memoria se obtiene mediante dmidecode.
- El programa debe ejecutarse como root usando sudo.
- Diseñado para sistemas Linux.
