# Guía para agentes de Ephemeral

Ephemeral es el ejecutable Rust de este repositorio. La ruta principal pertenece a Ephemeral. VIctory-xmem y victory-low-end son las referencias para portar código. Gaby aporta mediciones y el catálogo. Las ejecuciones de Ephemeral usan su propio backend.

## Dónde trabajar

| Archivo | Responsabilidad actual | Primera comprobación |
| --- | --- | --- |
| `src/main.rs` | CLI y códigos de salida | `cargo run -- --help` |
| `src/image.rs` | Validación y preparación en memoria de imágenes PE32+ x64 | `cargo test image` |
| `src/imports.rs` | Lectura de imports por nombre y ordinal, con posiciones IAT | `cargo test imports` |
| `src/link.rs` | Plan de enlace IAT, resolución System32 y contabilidad de pendientes | `cargo test link` |
| `src/tls.rs` | Plan de plantilla, índice y callbacks TLS | `cargo test tls` |
| `src/reloc.rs` | Validación y aplicación de reubicaciones DIR64 | `cargo test reloc` |
| `src/memory.rs` | Alineación XMem y política de capacidad de copia | `cargo test memory` |
| `src/boot.rs` | Orquestación de arranque, enlace de DLL y ejecución dentro de Ephemeral | `Ephemeral.exe play <exe-del-juego>` |
| `crates/` | Motor GPL integrado desde victory-low-end | `cargo build -p ephemeral --release` |
| `src/backend.rs` | Dispositivo y cola de copia D3D12 en Windows | `Ephemeral.exe backend copy-test` |
| `src/catalog.rs` | Inventario de shaders, rutas mesh y verificación de cabeceras SPIR-V | `cargo run -- catalog verify <catálogo>` |
| `docs/arranque.md` | Evidencia y secuencia de trabajo del motor | Consultar antes de cambiar un contrato observado |
| `docs/relevo-carga.md` | Bloqueo actual, archivo identificado, logs y pasos de diagnóstico | Leer antes de investigar la carga del juego |
| `docs/referencias.md` | Revisiones y rutas de los proyectos locales | Identificar archivo, función y revisión antes de portar |

## Cómo reutilizar las referencias

1. Ubica la implementación relevante en VIctory-xmem o victory-low-end. Contrasta el resultado con las mediciones y pruebas de Gaby.
2. Escribe el contrato que necesita Ephemeral antes de modificar el motor. Indica qué está medido, qué depende del backend y qué sigue por verificar.
3. Porta la pieza útil con las interfaces de Ephemeral. Si se reutiliza código, registra ruta y revisión y conserva los avisos y las condiciones de su licencia. Los cambios de nombre y de CLI no eliminan esas obligaciones.
4. Añade una prueba sintética para el comportamiento nuevo o corregido. La prueba con el juego confirma integración y debe conservarse fuera de Git.

Conserva los nombres y comandos de Ephemeral. No portes variables de entorno, lanzadores ni perfiles de los forks. Si una optimización entra en una ruta caliente, mide el cambio y valida que el resultado sea equivalente con una carga reproducible.

## Verificación

Ejecuta `cargo fmt --check`, `cargo test --locked` y `cargo clippy --locked --all-targets -- -D warnings`. Cambios de D3D12 también requieren compilar para Windows x64. Si se prueba con Wine, informa que esa medición pasó por Wine y registra el adaptador y backend.

En una corrida con el juego registra la revisión, fase alcanzada, FPS y dibujos por fotograma. Confirma el mundo con una captura que muestre la escena. Para DirectStorage separa lectura, decodificación y disponibilidad en GPU. Para XDXR registra el rango de la asignación y el rango de su alias antes de escribir. Las pruebas de juego se ejecutan offline y desde archivos locales.

Mantén fuera del repositorio los archivos del juego, catálogos generados, binarios, perfiles, logs y capturas. La CLI es el punto de entrada para las operaciones del proyecto. Mantén las pruebas y las instrucciones reproducibles con comandos Cargo.
