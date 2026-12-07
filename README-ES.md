[English](README.md) | **Español**

# Ephemeral

Proyecto en Rust para investigar un runtime de Xbox Series en PC. El objetivo inicial es ejecutar de forma nativa en Windows con D3D12. VIctory-xmem y victory-low-end son las fuentes de código de referencia. Gaby aporta mediciones del arranque y un catálogo local de shaders.

La aplicación se llama **Ephemeral** y su ejecutable es `Ephemeral`. Incluye un inspector PE32+ x64 propio, una sonda D3D12 y lectura del catálogo. El comando `play` ejecuta el título en el proceso de Ephemeral con el motor Rust integrado. Usa una carpeta local del juego ya extraída y ejecuta con la red aislada.

## Usar

Para una primera corrida, sigue la [guía de arranque en Windows y Linux](docs/es/primer-arranque.md). Incluye la configuración probada en la RX 5500M, cómo preparar una sesión desde cero y cómo reconocer la transición 3D en el registro.

Compila con Rust estable y Cargo desde la raíz del proyecto.

```text
cargo build --release
cargo run --release -- catalog inspect <directorio>
cargo run --release -- catalog verify <directorio>
cargo run --release -- image inspect <exe>
cargo run --release -- image stage <exe>
cargo run --release -- image prepare <exe>
cargo run --release -- image link-check <exe>
cargo run --release -- backend probe
cargo run --release -- backend copy-test
cargo run --release -- play <exe-del-juego>
cargo run --release -- memory xmem-layout 1024 0x0c000000
cargo run --release -- memory copy-capacity 65280 65536
```

`inspect` lee los índices principal y de biblioteca y resume sus etapas, la ruta mesh por compute y la emulación wave64. `verify` comprueba además que cada módulo existe y que sus bytes empiezan por una cabecera SPIR-V con un tamaño alineado a palabra. La compilación y la validación del programa completo pertenecen al backend.

Los comandos `catalog` inspeccionan un catálogo SPIR-V externo. `play` traduce shaders a DXIL y mantiene su propia caché. Consulta el [arranque desde una copia nueva](docs/es/primer-arranque.md) para Windows y Wine.

En Windows, Cargo genera `target/release/Ephemeral.exe`. La sonda D3D12 comprueba el nivel 12_0 en el adaptador predeterminado. Las tablas BCPack pueden indicarse con `EPHEMERAL_BCPACK_TABLES` desde una ubicación local externa; la compilación no las incorpora.

`image stage` coloca cabeceras y secciones en sus desplazamientos virtuales y deja a cero los bytes sin respaldo de archivo. Acepta imágenes de hasta 512 MiB. Esta fase prepara un búfer de datos. Con `image prepare`, Ephemeral aplica las reubicaciones DIR64 a una base de prueba y enumera los imports con sus posiciones en la IAT. El resultado sigue en un búfer local. También inspecciona la plantilla TLS y sus callbacks. En Windows, `image link-check` resuelve imports del sistema y enlaza la IAT en memoria únicamente si todos los imports se resuelven. La ruta de diagnóstico inspecciona esos datos por separado. La ruta `play` usa el cargador, el enlace de shims y el arranque de hilo del motor integrado.

`backend copy-test` usa una cola D3D12 de copia, espera una fence y compara 4,096 bytes entre un búfer de subida y uno de lectura. Es una prueba sintética del backend propio.

## Documentación

- [Arranque desde una copia nueva](docs/es/primer-arranque.md)
- [Decisiones y evidencia de arranque](docs/es/arranque.md)
- [Relevo para investigar el bloqueo de carga](docs/es/relevo-carga.md)
- [Referencias locales del motor](docs/es/referencias.md)
- [Procesos y variables de entorno](docs/es/variables-y-procesos.md)
- [Guía para agentes](AGENTS.md)

Ephemeral se distribuye bajo [GPL-3.0-or-later](LICENSE).
