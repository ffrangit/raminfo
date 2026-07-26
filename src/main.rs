use std::fs;
use std::process::Command;

fn main() -> Result<(), Box<dyn std::error::Error>> {

    comprobar_root();

    fn comprobar_root() {
        let salida = Command::new("id")
            .arg("-u")
            .output()
            .expect("No se pudo comprobar permisos");

        let uid = String::from_utf8_lossy(&salida.stdout);

        if uid.trim() != "0" {
            eprintln!("Error: Ejecuta el programa como root.");
            eprintln!("Ejemplo: sudo ./raminfo");
            std::process::exit(1);
        }
    }

    let datos = fs::read("/sys/bus/i2c/devices/19-0050/eeprom")?;

    println!("=============== RAM INFO ===============");

    println!("Leidos {} bytes.", datos.len());

    tipo_memoria(&datos);
    fabricante(&datos);
    mostrar_modelo(&datos)?;
    capacidad()?;
    velocidad()?;

    println!("========================================");

    Ok(())
}
fn tipo_memoria(datos: &[u8]) {
    let tipo = datos[2];

    match tipo {
        0x12 => println!("Tipo de memoria: DDR5"),
        0x0C => println!("Tipo de memoria: DDR4"),
        _ => println!("Tipo de memoria desconocido"),
    }
}
fn mostrar_modelo(datos: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if datos.len() < 540 {
        println!("No hay suficientes datos para leer el modelo");
        return Ok(());
    }

    let modelo = &datos[521..540];
    let texto = String::from_utf8(modelo.to_vec())?;

    println!("Modelo: {}", texto.trim());

    Ok(())
}

fn fabricante(datos: &[u8]) {
    if datos.len() <= 513 {
        println!("No hay datos suficientes para leer el fabricante");
        return;
    }

    let codigo = datos[513];

    let nombre = match codigo {
        0xCE => "Samsung",
        0xAD => "SK Hynix",
        0x2C => "Micron",
        0x98 => "Kingston",
        _ => "Fabricante desconocido",
    };
    println!("Fabricante: {} ({:02X})", nombre, codigo);
}

fn capacidad() -> Result<(), Box<dyn std::error::Error>> {
    let memoria = fs::read_to_string("/proc/meminfo")?;

    for linea in memoria.lines() {
        if linea.starts_with("MemTotal") {
            let partes: Vec<&str> = linea.trim().split_whitespace().collect();

            let kb: u64 = partes[1].parse()?;

            let gb = kb / 1024 / 1024;

            println!("Capacidad : {}GB", gb);

            break;
        }
    }

    Ok(())
}
fn velocidad() -> Result<(), Box<dyn std::error::Error>> {

    let existe = Command::new("which")
        .arg("dmidecode")
        .output()?;

    if !existe.status.success() {
        println!("Velocidad: dmidecode no esta instalado");
        return Ok(());
    }

    let salida = Command::new("dmidecode")
        .args(["-t", "17"])
        .output()?;

    let texto = String::from_utf8(salida.stdout)?;

    for linea in texto.lines() {
        if linea.trim().starts_with("Speed:") {
            println!("{}", linea.trim());
            break;
        }
    }

    Ok(())
}


