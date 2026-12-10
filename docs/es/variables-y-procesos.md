# Procesos del Runtime y Variables de Entorno

Este documento describe los procesos principales que ejecuta **Ephemeral** al lanzar un título con `Ephemeral play` (y `./local/play.sh`), junto con las variables de entorno que controlan cada subsistema.

---

## 1. Arquitectura de Procesos y Hilos

Cuando se ejecuta `Ephemeral.exe play <exe-del-juego>`, el runtime corre el título dentro del mismo proceso de Ephemeral (en Linux bajo Wine + VKD3D-Proton dentro de un sandbox `bwrap` sin red):

1. **Cargador PE32+ y Enlace (`src/boot.rs`, `crates/loader`)**
   - Mapea la imagen PE32+ x64 del juego, aplica reubicaciones `DIR64`, configura TLS y enlaza la IAT hacia los *shims* HLE y librerías de sistema.
   - Aplica parches de compatibilidad de consola (por ejemplo, manejo de `CLZERO`, esperas y *hooks* de reescalado/watchdog).
   - Opcionalmente captura pilas y volcados ante excepciones o breakpoints diagnósticos.

2. **Subsistema HLE: Archivos, DirectStorage y Mando (`crates/hle`)**
   - **Sistema de archivos (`files.rs`):** Traduce rutas de consola (`G:\`, `T:\`, etc.) a rutas del host con limpieza de segmentos `.` y `..` mediante `verbatim()`.
   - **DirectStorage (`dstorage.rs`):** Cola de lectura asíncrona con hilos *workers* (`THREAD_PRIORITY_BELOW_NORMAL`), buffer de *staging* de 32 MiB, descompresión `zlib` / `BCPack`, equidad *head-of-line* (`MAX_HOL_BYPASS = 4`) y mapeo hacia páginas físicas/virtuales XMem.
   - **GameInput / XInput:** Expone mandos detectados en el host al juego.

3. **Traductor de Shaders a DXIL (`crates/shader`)**
   - Traduce shaders de Xbox Series a DXIL compatible con D3D12 en tiempo de ejecución.
   - En GPUs sin *mesh shaders* nativos (como RDNA1 / RX 5500), convierte *mesh shaders* de triángulos a *compute* (`mesh_as_compute`) y genera un *vertex shader* (`mesh_vs.rs`) con descarte temprano `qNaN` para triángulos degenerados.
   - En adaptadores sin soporte nativo de baricéntricas (`D3D12_OPTIONS3.BarycentricsSupported = false`), inserta un *geometry shader* emulado (`bary_gs.rs`).
   - En GPUs AMD (`0x1002`), aplica `heap_first_lane` (`waveReadLaneFirst.i32`) para evitar lecturas divergentes de índices de heap no marcados como no uniformes, y usa cargas/atómicos enteros tipados (`0x405`, `0x105`/`0x104`).

4. **Host GPU D3D12, Memoria y Compilación de PSO (`crates/gpu`)**
   - **Workers de Pipelines (`pipeline/make.rs`):** Compilan PSOs en paralelo en segundo plano, priorizando los pedidos por el cuadro actual/anterior (`now_first`) y recuperando hilos si el driver/compilador termina inesperadamente.
   - **Sincronización de Memoria XMem (`watch.rs`, `host.rs`, `shadow.rs`):** Vigila escrituras del título mediante guardas/bits de página, sincroniza rangos modificados hacia la GPU (`EPHEMERAL_RELAY`, `EPHEMERAL_CARD_REHASH_RUNS`) y gestiona *readbacks* y *snapshots*.
   - **Gestor de Texturas y Descriptores (`descriptor/host.rs`, `resource.rs`, `draw.rs`):** Administra vistas colocadas (SRV/UAV), sube texturas indexadas por heap respetando el presupuesto VRAM (`room`, desbordamiento a heap compartido L0) y ejecuta el anillo de 4 búferes *scratch* de 32 MiB (`shared_mesh_geometry_ring`) para `mesh_as_compute`.

5. **Capturador y Lanzador (`capture.rs`, `local/play.sh`)**
   - `local/play.sh` crea una sesión aislada con `bubblewrap` (`--unshare-net`), monta `/dev/dri` y mandos, opcionalmente aplica overlays TTPF y registra `runtime.log` en `local/runs/<corrida>/`.
   - `capture.rs` permite tomar capturas automáticas o bajo demanda al crear `capture-frame.request` dentro de `EPHEMERAL_SESSION`.

---

## 2. Variables de Entorno

### Sesión, Rutas y Registro
| Variable | Qué hace |
| --- | --- |
| `EPHEMERAL_SESSION` | Carpeta de sesión usada por `./local/play.sh` (contiene `Ephemeral.exe`, prefijo `wine/`, `cache/`, `data/` y `capture-frame.request`). |
| `EPHEMERAL_CACHE_DIR` | Directorio donde se guarda la caché de shaders/DXIL y pipelines compilados entre corridas. |
| `EPHEMERAL_DATA_DIR` | Directorio para guardados y configuración del título. |
| `EPHEMERAL_GAME_DIR` / `EPHEMERAL_CONFIG` | Ruta raíz alternativa del juego o archivo de configuración. |
| `EPHEMERAL_LOG` | Filtro de logging estilo `tracing` (ej. `warn,ephemeral_gpu::host=info,ephemeral_gpu::capture=info`). |
| `EPHEMERAL_BCPACK_TABLES` | Ruta al archivo externo de tablas BCPack (no se incluye en el binario). |
| `EPHEMERAL_TTPF_OVERLAY` | Carpeta con archivos `.ttpf` descomprimidos/parcheados que `play.sh` monta en solo lectura sobre los del juego. |
| `EPHEMERAL_TRACE_ALL_PATHS` | Con `=1`, registra todas las traducciones de rutas del título en `files.rs`. |

### Presentación, FPS y Captura
| Variable | Qué hace |
| --- | --- |
| `EPHEMERAL_DISPLAY_MODE` | Resolución de salida solicitada (ej. `1280x720`). |
| `EPHEMERAL_FPS` | Con `=1`, muestra el contador de FPS en pantalla. |
| `EPHEMERAL_UNLIMITED_FPS` | Con `=1`, desactiva las esperas de ritmo de cuadros emuladas; con `=0` respeta el intervalo pedido por el título. |
| `EPHEMERAL_CAPTURE` | Carpeta de salida para capturas PNG y volcados de cuadro. |
| `EPHEMERAL_CAPTURE_ON` | Con `=1`, habilita la captura bajo demanda mediante `capture-frame.request`. |
| `EPHEMERAL_CAPTURE_FRAMES` | Lista o intervalo específico de números de cuadro a capturar automáticamente. |
| `EPHEMERAL_CAPTURE_WORLD` / `EPHEMERAL_CAPTURE_WORLD_ALSO` | Captura automáticamente al entrar en la escena 3D del mundo. |
| `EPHEMERAL_DUMP_TARGETS` / `EPHEMERAL_DUMP_DEPTH_READ` / `EPHEMERAL_DUMP_PED_TEXTURES` / `EPHEMERAL_DUMP_RAW` | Activan volcados diagnósticos de render targets, profundidad, texturas de personajes o búferes crudos en el cuadro capturado. |

### Pipelines y Compilación
| Variable | Qué hace |
| --- | --- |
| `EPHEMERAL_PIPELINE_WORKERS` | Número de hilos *workers* para compilar PSOs en paralelo. |
| `EPHEMERAL_PIPELINE_COMPUTE_WAIT` | Con `=0`, permite omitir despachos *compute* cuyo PSO aún está compilando en vez de bloquear el hilo principal. |
| `EPHEMERAL_PIPELINE_NOW_FIRST` | Con `=0`, ordena los PSO por llegada estricta en lugar de priorizar los pedidos por el cuadro actual. |
| `EPHEMERAL_PIPELINE_STACK_MIB` | Tamaño de pila en MiB para los hilos compiladores de pipelines (por defecto `64`, o `32` con `< 20 GiB` de RAM). |
| `EPHEMERAL_NATIVE_COMPUTE` | Con `=1`, habilita decodificación de pipelines nativos `0x218` (`ACCC/FSPX`). |
| `EPHEMERAL_SHADER_OPT` | Controla pases de optimización DXIL (`=0` los desactiva para diagnóstico). |
| `EPHEMERAL_SHADER_TRACE` | Lista de hashes hexadecimales de 16 caracteres separados por coma para trazar la traducción DXIL de shaders concretos. |
| `EPHEMERAL_SHADER_EXPERIMENTAL` | Con `=1`, enruta la traducción de shaders a `crates/shader-exp` (`ephemeral-shader-exp`, incluyendo `table_slot_words`, `pure_directory` y `rcp_rounded`) con clave de caché aislada para no alterar las cachés estables de `crates/shader/`. |
| `EPHEMERAL_PURE_DIRECTORY` | Con `EPHEMERAL_SHADER_EXPERIMENTAL=1`, habilita `pure_directory` en `crates/shader-exp`; `=0` lo desactiva como control. |
| `EPHEMERAL_SHADER_REPLACE` | Con `=1` (o ruta a carpeta), carga reemplazos HLSL compilados (`<hash>.<stage>.dxil`) desde `<dir_exe>/shader-replace` (apagado por defecto). |
| `EPHEMERAL_SHADER_REPLACE_ANY_WAVE` | Con `=1`, permite cargar reemplazos `wave64` en GPUs con soporte `wave32` (también se habilita automáticamente si `RADV_DEBUG=wave64` está activo en Linux). |
| `EPHEMERAL_TABLE_SLOT_WORDS` | Con `EPHEMERAL_SHADER_EXPERIMENTAL=1`, habilita palabras de formato en `SLOT_STRIDES` para vistas tipadas de 16 bits leídas por tablas (`RootType::Table`); `=0` lo desactiva como control. |
| `EPHEMERAL_TEST_UNITY_EXPOSURE` / `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM` | Con `=1`, fuerzan exposición unitaria o *bloom* cero en el shader composite `6318f669e4f17d65` para diagnóstico. |

### Fallback Mesh (`mesh=false`), AMD y Iluminación
| Variable | Qué hace |
| --- | --- |
| `EPHEMERAL_MESH_BATCHES` | Lotes por registro indirecto en el fallback `mesh_as_compute` (por defecto `1`, máximo diagnóstico `16`). |
| `EPHEMERAL_MESH_SHARED` | Con `=0`, desactiva el anillo compartido de 32 MiB y vuelve al control histórico por lista (1 MiB vértices / 256 KiB índices). |
| `EPHEMERAL_MESH_SCRATCH_4X` / `EPHEMERAL_MESH_SCRATCH_32M` | Ajustes diagnósticos de tamaño *scratch* por lista (4× o 32 MiB). |
| `EPHEMERAL_MESH_CAP_TRACE` / `EPHEMERAL_MESH_PROBE` | Instrumentación GPU para contar grupos recortados por capacidad o sondear escrituras *scratch*. |
| `EPHEMERAL_HEAP_FIRST_LANE` | Con `=1` (activo por defecto en AMD `0x1002`) aplica `waveReadLaneFirst.i32` a índices de heap; `=0` lo desactiva. |
| `EPHEMERAL_BARYCENTRICS` | Controla la ruta de baricéntricas emulada por *geometry shader*. |
| `EPHEMERAL_RT_MISS` / `EPHEMERAL_ACTIVATE_RAYS` | Controles de diagnóstico para shaders/despachos de raytracing. |
| `EPHEMERAL_AMBIENT_CHROMA_SCRUB` | Con `=1` (activo por defecto) filtra picos verde ácido/cian eléctrico y acota el tinte de *probes* en `ambient.rs` (`=0` lo desactiva). |
| `EPHEMERAL_MESH_VS` | Con `=1` (activo por defecto bajo `EPHEMERAL_SHADER_EXPERIMENTAL=1`) baja los mesh shaders sin LDS/barreras/ops entre lanes/almacenes directamente como VS y evita escribir vértices en el pase compute (`=0` lo desactiva). |
| `EPHEMERAL_LASTING_LIVE_WAIT_MS` | Tope en ms (por defecto `50`) para esperar pases de pantalla nuevos en el mundo tras `WARMUP_FRAMES` (`Pending::culls()` siempre espera completo). |
| `EPHEMERAL_OWN_UPSCALER` / `EPHEMERAL_RENDER_SCALE` | Con `EPHEMERAL_OWN_UPSCALER=1` fuerza el escalador temporal propio del título y `EPHEMERAL_RENDER_SCALE` fija la escala interna (`0.2..=1.0`, solo 1.0.2.1). |
| `EPHEMERAL_CROWD_SCALE` / `EPHEMERAL_TRAFFIC_SCALE` | Escalan en vivo la densidad de peatones y tráfico/vehículos estacionados (`0.0..=1.5`, solo 1.0.2.1; ej. `0.2` o `0.0` para reducir dibujos/CPU en escena densa). |
| `EPHEMERAL_LOW_GRAPHICS` / `EPHEMERAL_DRAW_SCALE` | Con `EPHEMERAL_LOW_GRAPHICS=1` fuerza a `Low` (`0`) los ajustes de calidad (sombras, GI, reflejos, volumétricos, partículas, agua, pelo, SSS, tessellation); `EPHEMERAL_DRAW_SCALE` (`0.2..=1.5`) recorta distancia de detalle/hierba y sube el culling de objetos pequeños por debajo de `1.0` (solo 1.0.2.1). |

### Memoria, Texturas y DirectStorage
| Variable | Qué hace |
| --- | --- |
| `EPHEMERAL_DSTORAGE_IO` | Modo de lectura de archivos en DirectStorage: `handles` (por defecto, un handle por worker), `one` (un solo handle compartido), `overlapped` o `direct`. |
| `EPHEMERAL_DSTORAGE_LOG` | Activa traza detallada de operaciones DirectStorage (`F`, `R`, `D`, `W`, `V`). |
| `EPHEMERAL_HEAP_TEXTURES` | Con `=0`, desactiva la subida anticipada de texturas elegidas por índice en el heap. |
| `EPHEMERAL_TEXTURE_STAGE_MB` | Límite manual en MiB por cuadro para subir texturas del heap. |
| `EPHEMERAL_TEX_TURN_SPREAD` | Con `=1` (activo por defecto) reparte los turnos de hashing de texturas vigiladas entre los 8 cuadros; `=0` restaura el turno heredado `(start >> 16) % 8`. |
| `EPHEMERAL_BAKE_TEXTURES_MS` / `EPHEMERAL_BAKE_SOURCES_ONLY` | Controlan el presupuesto de tiempo y preparación previa de fuentes en pases *bake*. |
| `EPHEMERAL_VRAM_MARGIN_MB` | Margen de reserva en VRAM local (por defecto `300` MiB en GPUs discretas <= 10 GiB; `0` restaura la política previa). |
| `EPHEMERAL_SHARED_TEXTURE_CAP_MB` | Tope manual en MiB para el uso compartido L0 (RAM del host) al desbordar texturas fuera de VRAM (por defecto escala según la RAM física total: `0` en `<= 10 GiB`, hasta `3 GiB` en `<= 14 GiB`, hasta `5 GiB` en `< 20 GiB`). |
| `EPHEMERAL_CARD_REHASH_RUNS` | Con `=1` (activo por defecto) re-hashea bloques enviados para omitir reenvíos sin cambios; `=0` lo desactiva. |
| `EPHEMERAL_CARD_PASS_TIME` / `EPHEMERAL_CARD_PASS_SPLIT` | Activan sondas de tiempo para medir copias, hashes y comparaciones de memoria en CPU. |
| `EPHEMERAL_IDLE_LISTS` | Límite de listas de comandos inactivas retenidas (por defecto `512`, o `256`/`128` con `< 20 GiB`/`<= 10 GiB` de RAM). |
| `EPHEMERAL_NULL_MAGENTA` | Con `=1`, rellena con magenta ciertas vistas SRV 2D nulas para diagnóstico visual. |
| `EPHEMERAL_TEXTURE_TRACE` | Traza eventos de página y mip para un rango `dirección+longitud` en hexadecimal. |

### Depuración y Lanzador (`local/play.sh`)
| Variable | Qué hace |
| --- | --- |
| `EPHEMERAL_SKIP_INT3` | Con `=1`, omite el `int3` diagnóstico en RVA `0x3e42541` (desactivado por defecto). |
| `EPHEMERAL_STACKS` | Lista de segundos separados por coma (ej. `130,155,180`) para volcar pilas de hilos al log. |
| `EPHEMERAL_D3D12_DEBUG` / `EPHEMERAL_D3D12_DRED` | Activan capa de validación D3D12 o DRED en el host. |
| `EPHEMERAL_COMPOSITE_PROBE` | Con `=1` (en compilación con `--features diagnostics`), sondea hasta 24 *draws* del shader composite `6318f669e4f17d65` en cuadros capturados. |
| `EPHEMERAL_AUTO_START` | Con `=1` en `local/play.sh`, envía un pulso de A después de la primera captura. |
| `EPHEMERAL_AUTO_START_DELAY` | Segundos de espera tras la primera captura antes del pulso de A (`8` por defecto). |
| `EPHEMERAL_AUTO_FRAME` | Segundos entre solicitudes automáticas de captura en `local/play.sh` (`0`: desactivado). |
| `PLAY_TIMEOUT` | Límite de tiempo pasado a `timeout` en `local/play.sh` (ej. `4h`, `5m`). |
| `PLAY_TRACE` | Con `=1`, habilita trazas extendidas en `local/play.sh` (DirectStorage y primeros cuadros 3D). |
| `PLAY_CAPTURE_ON` | Pasa `EPHEMERAL_CAPTURE_ON=1` desde `local/play.sh`. |

### Notas para usuarios de Linux (AMD RDNA + Wine / VKD3D-Proton)

- **Reemplazos HLSL (`EPHEMERAL_SHADER_REPLACE=1`) en GPUs RDNA (`min=32, max=64`):** los reemplazos *compute* de `shaders/replace/*.compute.hlsl` están escritos para ejecución `wave64`. En Linux con Mesa RADV, instala `directx-shader-compiler` (`dxc`), compila cada `<hash>.compute.hlsl` con `dxc -T cs_6_6 -E main -O3 <entrada>.hlsl -Fo <sesión>/shader-replace/<hash>.compute.dxil` y ejecuta con `RADV_DEBUG=wave64 EPHEMERAL_SHADER_REPLACE=1` para que RADV ejecute en `wave64` sin artefactos de `wave32`.
- **Verificación en RX 5500 (`Navi 14`, `20261208-114532-YtWetE`):** con `RADV_DEBUG=wave64` y `EPHEMERAL_SHADER_REPLACE=1` cargaron 18/21 reemplazos validados (`usable=21 refused=0`), sin rayado de imagen (`frame-4595.png`) y con `3,0 FPS` (`199,9 ms` GPU a `5.198` dibujos/cuadro, con volcados activos).
