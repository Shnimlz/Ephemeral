mod backend;
mod boot;
mod catalog;
mod image;
mod imports;
mod link;
mod memory;
mod reloc;
mod tls;

use std::ffi::OsStr;
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "Ephemeral — herramientas para el runtime\n\nUso:\n  Ephemeral play <exe-del-juego>\n  Ephemeral catalog inspect <directorio>\n  Ephemeral catalog verify <directorio>\n  Ephemeral backend probe\n  Ephemeral backend copy-test\n  Ephemeral image stage <exe>\n  Ephemeral image prepare <exe>\n  Ephemeral image link-check <exe>\n  Ephemeral image inspect <exe>\n  Ephemeral memory xmem-layout <bytes> <atributos-hex>\n  Ephemeral memory copy-capacity <bytes-usados> <bytes-redondeados> [--trim-64k]";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        [arg] if arg == "--help" || arg == "-h" => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        [command, action, size, attributes] if command == "memory" && action == "xmem-layout" => {
            let layout =
                size.to_str()
                    .and_then(|s| s.parse().ok())
                    .zip(attributes.to_str().and_then(|s| {
                        u64::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).ok()
                    }))
                    .and_then(|(size, attributes)| memory::xmem_layout(size, attributes));
            match layout {
                Some(layout) => {
                    println!(
                        "Reserva XMem: {} bytes, alineación {}.",
                        layout.size(),
                        layout.align()
                    );
                    ExitCode::SUCCESS
                }
                None => memory_error(),
            }
        }
        [command, action, used, rounded, options @ ..]
            if command == "memory" && action == "copy-capacity" =>
        {
            let trim = match options {
                [] => false,
                [flag] if flag == "--trim-64k" => true,
                _ => return usage_error(),
            };
            let capacity = used
                .to_str()
                .and_then(|s| s.parse().ok())
                .zip(rounded.to_str().and_then(|s| s.parse().ok()))
                .and_then(|(used, rounded)| memory::copy_capacity(used, rounded, trim));
            match capacity {
                Some(bytes) => {
                    println!("Capacidad de copia: {bytes} bytes.");
                    ExitCode::SUCCESS
                }
                None => memory_error(),
            }
        }
        [command, exe] if command == "play" => match boot::play(Path::new(exe)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Ephemeral: {error}");
                ExitCode::FAILURE
            }
        },
        [command, action, root] if command == "catalog" => {
            let verify_files = match action.to_str() {
                Some("inspect") => false,
                Some("verify") => true,
                _ => return usage_error(),
            };
            match catalog::inspect(Path::new(root), verify_files) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Ephemeral: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [command, action, exe] if command == "image" && action == "link-check" => {
            match link::check(Path::new(exe)) {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(error) => {
                    eprintln!("Ephemeral: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [command, action, exe] if command == "image" && action == "prepare" => {
            match prepare(Path::new(exe)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Ephemeral: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [command, action, exe] if command == "image" && action == "stage" => {
            match image::stage(Path::new(exe)) {
                Ok((image, bytes)) => {
                    println!(
                        "Imagen preparada en memoria: {} bytes, entrada RVA 0x{:x}.",
                        bytes.len(),
                        image.entry
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Ephemeral: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [command, action, exe] if command == "image" && action == "inspect" => {
            match image::inspect(Path::new(exe)) {
                Ok(image) => {
                    println!(
                        "PE32+ x64 · base 0x{:x} · entrada RVA 0x{:x} · tamaño {} · {} secciones",
                        image.base, image.entry, image.size, image.sections
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Ephemeral: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [command, action] if command == "backend" && action == "copy-test" => {
            match backend::copy_test() {
                Ok(bytes) => {
                    println!("Cola D3D12: {bytes} bytes copiados y comprobados.");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Ephemeral: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        [command, action] if command == "backend" && action == "probe" => match backend::probe() {
            Ok(()) => {
                println!("D3D12 nativo: nivel de funcionalidad 12_0 disponible.");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Ephemeral: {error}");
                ExitCode::FAILURE
            }
        },
        [arg] if arg == OsStr::new("--version") => {
            println!("Ephemeral {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => usage_error(),
    }
}

fn prepare(path: &Path) -> std::io::Result<()> {
    let (image, mut bytes) = image::stage(path)?;
    let new_base = if image.relocations.is_absent() {
        image.base
    } else {
        image
            .base
            .checked_add(65536)
            .ok_or_else(|| std::io::Error::other("base PE inválida"))?
    };
    let relocated = reloc::apply(&mut bytes, image.relocations, image.base, new_base)?;
    if let Some(tls) = tls::inspect(&bytes, image.tls, new_base)? {
        println!(
            "TLS: {} bytes iniciales, {} a cero, índice RVA 0x{:x}, {} callbacks",
            tls.initial_bytes.len(),
            tls.zero_fill,
            tls.index_slot,
            tls.callbacks.len()
        );
    }
    let modules = imports::read(&bytes, image.imports)?;
    println!(
        "Imagen preparada en memoria: {} bytes · base de prueba 0x{new_base:x} · {relocated} reubicaciones DIR64",
        bytes.len()
    );
    let mut symbols = 0;
    for module in &modules {
        let ordinal = module
            .imports
            .iter()
            .filter(|item| matches!(item.symbol, imports::Symbol::Ordinal(_)))
            .count();
        symbols += module.imports.len();
        if let (Some(first), Some(last)) = (module.imports.first(), module.imports.last()) {
            println!(
                "{}: {} imports ({ordinal} por ordinal), IAT 0x{:x}–0x{:x}",
                module.name,
                module.imports.len(),
                first.slot,
                last.slot
            );
        }
    }
    println!(
        "{} módulos, {symbols} imports pendientes de enlace.",
        modules.len()
    );
    Ok(())
}

fn usage_error() -> ExitCode {
    eprintln!("{HELP}");
    ExitCode::from(2)
}

fn memory_error() -> ExitCode {
    eprintln!("Ephemeral: tamaño o atributos de memoria inválidos");
    ExitCode::FAILURE
}
