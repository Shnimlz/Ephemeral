# Ephemeral

Proyecto en Rust para investigar un runtime de Xbox Series en PC. El objetivo inicial es ejecutar de forma nativa en Windows con D3D12. VIctory sirve como referencia de arquitectura y Gaby aporta mediciones del arranque y un catálogo local de shaders.

Esta primera versión contiene la CLI y la lectura del catálogo. El cargador y el backend gráfico están pendientes.

## Usar

Compila con Rust estable y Cargo desde la raíz del proyecto.

```text
cargo build --release
cargo run --release -- catalog inspect <directorio>
cargo run --release -- catalog verify <directorio>
```

`inspect` lee los índices principal y de biblioteca y resume sus etapas, la ruta mesh por compute y la emulación wave64. `verify` comprueba además que cada módulo existe y que sus bytes empiezan por una cabecera SPIR-V con un tamaño alineado a palabra. La compilación y la validación del programa completo pertenecen al backend.

Pasa la ruta de tu catálogo local de Gaby. En el equipo de desarrollo está en `~/.cache/gaby-catalog-w64`. El catálogo, los archivos del juego y las capturas se mantienen fuera del repositorio.

[Decisiones y evidencia de arranque](docs/arranque.md)
