# Relevo de Ephemeral · carga del juego

## Estado al 2 de diciembre de 2026

Ephemeral arranca el juego con su propio ejecutable Rust bajo Wine y VKD3D-Proton en una RX 5500M. **El bloqueo `0x80000003` en `game_scarlett_master.exe+0x3e42541` está resuelto.** La corrida de 120 s (`local/runs/20261202-220909-Y18Y96`) termina por límite de tiempo (rc=124), sin excepciones. La captura `frame-512.png` muestra la ilustración de carga, así que el juego todavía no entra al mundo.

Pendiente: que las texturas de la pantalla de carga se carguen (Gaby ya lo resolvió; ver más abajo), confirmar la entrada al mundo con una captura y sostener el juego más de cinco minutos.

## Avance con el overlay de Gaby

El usuario observó en dos corridas la escena «Vice City, dos años atrás» con audio y unos 2 FPS. Las capturas automáticas disponibles confirman la carga ilustrada (Lucía en `frame-4096.png` de la segunda corrida). Queda por capturar la escena 3D para documentarla.

- `local/runs/20261202-221933-SLpwfe/runtime.log:1898`: código 5 a los 172 s.
- `local/runs/20261202-222242-FI4rIC/runtime.log:1854`: código 5 a los 229 s.

Ambas pilas terminan en `+0x23cf683` desde `+0x2215c35` y `+0x2215eca`. El desensamblado de `+0x23cf683` confirma una escritura explícita a la dirección cero. Coincide con el cierre deliberado del watchdog descrito por Mandy y con la pila vista antes en Gaby. La pila del cierre pertenece al watchdog y queda por medir qué espera detuvo el avance. Los avisos de desbordamiento de hilos, compilación en curso y fallback de FSR4 son pistas independientes que todavía no identifican esa espera.

## Espera observada antes del watchdog

La corrida `local/runs/20261202-223718-qGxgwL` con el overlay reprodujo 0.3 FPS
y el cierre a los 145 s. Los cuadros 2650 a 2654 acumularon entre 3.0 y
4.6 s de espera por pipelines compute en los cuadros con medición. La segunda
muestra, unos seis segundos antes del cierre, capturó un hilo del título en
`execute_indirect → pipeline::make::ready → Pending::make → OnceLock::initialize`.
Las pilas con símbolos están en `stacks-symbolized.txt` dentro de esa corrida.
Seis hilos de pipelines habían reportado desbordamientos de pila y dos hilos
dedicados a pases de pantalla estaban inactivos en `make::next`. Falta vincular
el pipeline de la espera con su compilador y determinar si ese hilo terminó.

Mandy documenta la misma instrucción del watchdog y un caso atribuido a una
espera excesiva de pipelines. Ephemeral ya tenía un presupuesto de compute por
cuadro, pero la rama síncrona registra el tiempo después de finalizar
`Pending::make`, así que una compilación individual puede superar el presupuesto.
`EPHEMERAL_STACKS=130,155,180,210` activa las muestras desde el arranque.
Un control con `EPHEMERAL_PIPELINE_COMPUTE_WAIT=0` usa el presupuesto ordinario.
Puede omitir despachos compute aún sin pipeline. Validar la imagen por separado.

El control `local/runs/20261202-224028-ZRDHi6`, con el mismo overlay y
`EPHEMERAL_PIPELINE_COMPUTE_WAIT=0`, llegó al límite de 330 s (331 s, código
124) sin el cierre del watchdog. En la transición hubo muestras de 1.2 a
24.2 FPS y cientos de draws omitidos por pipelines pendientes. Esto valida
una mitigación en esa corrida. La compilación y la integridad visual siguen
abiertas.

## Causa del bloqueo

El juego abre su paquete como `G:\.\data\ttdb\graphics\ttdb_graphics.ttpf`, con un segmento `.`. `translate` de [files.rs](../crates/hle/src/modules/files.rs) montaba `G:` sobre una raíz con prefijo `\\?\` y producía `\\?\Z:\mnt\hdd1tb\SCARLET\.\data\ttdb\graphics\ttdb_graphics.ttpf`. El host no limpia las rutas `\\?\`, por lo que `.` y `..` se quedan en la ruta y el archivo no se encuentra. El catálogo base de gráficos no se registraba, la búsqueda de la clave `0xf98c39ca2f0cd62a` (textura BC1 128 × 128, índice ETPF 887) devolvía cero y el juego ejecutaba `int3`.

Las rutas `G:\pack\core_restofworld\...` no llevaban `.\`, por eso esos catálogos sí cargaban y el fallo parecía selectivo.

**Corrección:** si la raíz ya es `\\?\`, `translate` resuelve `.` y `..` con `verbatim()`, igual que en la rama de rutas largas. Prueba: `a_verbatim_root_resolves_dot_segments`.

Verificación adicional: `a_verbatim_root_resolves_dot_segments` pasó bajo Wine con el binario de pruebas `x86_64-pc-windows-msvc`. El registro local está en `local/path-test.log`.

### Por qué tardó en verse

- Las trazas de rutas son de nivel debug, que solo existe con la feature `diagnostics` de `ephemeral-core`. Nada la activaba: `EPHEMERAL_LOG=...=debug` no producía líneas y parecía que el juego no tocaba `ttdb`. Ahora está activa en [Cargo.toml](../Cargo.toml).
- Las trazas muestran la ruta pedida y la del host, pero no el resultado de `CreateFileW`. Añadirlo ayudaría en el próximo diagnóstico.
- Las trazas de DirectStorage y `strace` filtrado por ruta no servían para este fallo: el archivo nunca se abría por la ruta mal formada.

## Cómo diagnosticar problemas de archivos

```bash
EPHEMERAL_LOG="warn,ephemeral_hle::modules::files=debug" PLAY_TIMEOUT=60s ./local/play.sh
grep "title path" local/runs/<corrida>/runtime.log
```

Cada línea `title path` indica la ruta del título y la del host. Revisar que la ruta del host no conserve `.`, `..` ni separadores mezclados. `EPHEMERAL_TRACE_ALL_PATHS=1` registra todas las rutas.

## Compilar para Windows desde Linux

No hay `link.exe`. Con el SDK de xwin en `~/.local/share/xwin-sdk`:

```bash
S=$HOME/.local/share/xwin-sdk
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link
export LIB="$S/VC/Tools/MSVC/14.44.17.14/lib/x64;$S/Windows Kits/10/Lib/10.0.26100/um/x64;$S/Windows Kits/10/Lib/10.0.26100/ucrt/x64"
cargo build --release --locked --target x86_64-pc-windows-msvc
cp target/x86_64-pc-windows-msvc/release/Ephemeral.exe /tmp/ephemeral-menu-YUx1iQ/
```

Los tests del crate `hle` no compilan en Linux (el crate gpu es de Windows). Compilar con `cargo test --release --target x86_64-pc-windows-msvc -p ephemeral-hle --lib --no-run` y ejecutar el `.exe` resultante con `wine <exe> files::`. Esa medición pasó por Wine.

## Siguiente: texturas de la pantalla de carga

Gaby observó atlas BC7 negros cuando los descriptores apuntaban a la reserva GPU y los datos habían llegado a la reserva CPU. Su backend empareja las ventanas y sube los mips residentes desde la vista CPU cuando falta respaldo GPU. La corrida a color también usó un overlay de tres TTPF preparados. Son dos cambios que deben medirse por separado. [Estado de Gaby](../../Gaby/ESTADO.md) · [Contrato de texturas XMem](../../Gaby/docs/d3d12_vulkan.md#L1562)

El lanzador local de Ephemeral admite este control:

```bash
EPHEMERAL_TTPF_OVERLAY="$HOME/.cache/gaby-live-runs/run25-1080p-1h/overlay" \
  PLAY_TIMEOUT=125s ./local/play.sh
```

El sandbox monta en solo lectura solo los tres TTPF de gráficos y VFX. Se verificaron los bytes de los tres archivos vistos dentro del sandbox y que el TTPF original conserva su tamaño. La entrada 887 conserva su clave y sus 12 KiB virtuales. En el overlay su bloque es en bruto, mientras que el original usa zlib.

Comparar capturas del mismo tramo con el overlay y con el paquete original. Si ambos siguen negros, medir para el atlas BC7 las direcciones CPU y GPU, el estado de residencia y el origen de los bytes que alimentan la subida. Ephemeral ya tiene un mapeador para `CopyPageMappingsBatchX`, pero la ruta revisada no muestra el emparejamiento de reservas que Gaby aplica. Los avisos de alineación de 4 KiB tampoco establecen por sí solos un fallo de creación: el pool de texturas de Ephemeral ya reintenta esa consulta con la alineación por defecto.

## Rutas para retomar el trabajo

| Ruta | Qué buscar |
| --- | --- |
| [src/boot.rs](../src/boot.rs) | Perfil Series S, montajes `G:` y `T:`, sesión de guardado y arranque del título |
| [files.rs](../crates/hle/src/modules/files.rs) | `mount_at`, `translate`, `verbatim`, enumeración y APIs de apertura |
| [dstorage.rs](../crates/hle/src/modules/dstorage.rs) | `open_file`, `stream_log`, publicación de estados y destinos físicos |
| [crash.rs](../crates/loader/src/crash.rs) | Registros, pila y continuación diagnóstica restringida |
| [Gaby/runtime/shims](../../Gaby/runtime/shims) | `file_system.cpp` y `dstorage.cpp`; referencia para rutas, aperturas y texturas |
| `~/Github/refs/` | GTA-67, XCL, jaxe, ReVIctoryRe y VIctory-xmem |
| `/mnt/hdd1tb/SCARLET` | Paquete local de prueba, fuera de Git |
| `/tmp/ephemeral-menu-YUx1iQ` | Sesión del lanzador: `Ephemeral.exe`, prefijo Wine y perfil de Gaby migrado |

## Reproducción y registros

```bash
PLAY_TIMEOUT=360s ./local/play.sh
PLAY_TRACE=1 PLAY_TIMEOUT=90s ./local/play.sh
```

El script local e ignorado escribe en `local/runs/`. `PLAY_TRACE=1` añade el TSV de DirectStorage y aumenta la frecuencia de capturas.

| Evidencia local | Resultado |
| --- | --- |
| `local/runs/20261202-220719-kfWWZQ/runtime.log:103` | Primera traza de `G:\.\data\ttdb\graphics\ttdb_graphics.ttpf` con la ruta del host mal formada |
| `local/runs/20261202-220909-Y18Y96/` | Tras la corrección: 120 s sin excepción, pantalla de carga en `frames/frame-512.png` |
| `local/runs/20261202-185159-0fegiB/runtime.log:536` | Con `EPHEMERAL_SKIP_INT3=1`, el resultado nulo seguía siendo fatal (antes de la corrección) |

Mantener binarios, guardados, capturas, catálogos y logs fuera de Git. Respetar los requisitos de integridad del ejecutable.
