# Arranque de Ephemeral

## Decisiones iniciales

Ephemeral tendrá una CLI propia en Rust. Las acciones de preparación, diagnóstico y ejecución se implementarán como subcomandos. D3D12 nativo en Windows es el primer backend objetivo. VIctory-xmem y victory-low-end son las fuentes de código que se portan bajo GPL-3.0-or-later. Ephemeral mantiene su CLI y sus interfaces. Cada port registra procedencia y cambios en `docs/referencias.md`.

El catálogo local de Gaby reúne metadatos y módulos SPIR-V. En Ephemeral sirve para inventario, identificación y comparación de shaders. D3D12 necesitará bytecode que acepte, como DXIL. La traducción a ese formato es trabajo pendiente.

## Qué se observó en Gaby

| Área | Evidencia | Consecuencia para Ephemeral |
| --- | --- | --- |
| Mesh shaders | La RX 5500M carecía de la extensión mesh de Vulkan. Gaby registró dispatches directos e indirectos por su ruta compute y siguió preparando geometría durante la carga. | Separar la capacidad mesh del adaptador de la ruta de compatibilidad. Probar la salida de malla y los argumentos indirectos con geometría sintética. |
| DirectStorage | La prueba a 720p continuó completando lecturas y llegó a 79,200 operaciones registradas con cero errores, aunque el mundo no apareció en las capturas. | Instrumentar lectura, decodificación, copia y visibilidad en GPU por separado. Medir la latencia y el progreso además del código de error. |
| XDXR | En una construcción de BLAS, el rango del alias disponible fue 30,976 bytes y el constructor pidió 1,275,840. Una repetición encontró la misma clase de rechazo con otra BLAS. | Registrar el tamaño de la asignación original y el del mapeo GPU. La salida requiere respaldo contiguo comprobado y un ciclo de vida compatible con sus consumidores. |
| Presentación | En Gaby, la última captura antes de perder el dispositivo seguía mostrando la carga. En GTA-67 con VKD3D-Proton hubo actividad gráfica y el compositor de planos falló. | Medir FPS del mundo con una captura de la escena y el conteo de dibujos de ese intervalo. Los FPS del arranque sirven para diagnosticar el arranque. |

## Primeras pruebas del runtime

1. Implementar una prueba D3D12 nativa con un shader sintético, un triángulo y lectura de píxeles para verificar la presentación.
2. Probar una malla pequeña y un dispatch indirecto con resultados comparables entre las rutas que soporte el adaptador.
3. Enviar una lectura sintética por la ruta de almacenamiento hasta un búfer comprobado por la GPU. Registrar I/O, decodificación y copia.
4. Medir el primer fotograma confirmado del mundo con el catálogo y los archivos locales del usuario.

## Continuación diagnóstica de un breakpoint

`EPHEMERAL_SKIP_INT3=1 ./local/play.sh` permite continuar una vez tras el
`int3` de la búsqueda en RVA `0x3e42541`, únicamente para la revisión
verificada del ejecutable. El runtime registra `int3_skipped` con la clave
buscada. Se conserva el resultado nulo de la búsqueda y el juego recibe
los breakpoints posteriores. El modo está desactivado por omisión.
