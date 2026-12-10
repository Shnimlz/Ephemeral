# Relevo de Ephemeral · carga del juego

## Estado y relevo · 8 de diciembre de 2026

**Prioridad: aislar el *compute* o *mesh shader* responsable de la deformación facial (boca/mandíbula) y mantener la estabilidad sin envíos adelantados.** Las texturas de escenario, vehículos, ropa y piel ya cargan nítidas al combinar `EPHEMERAL_AUTO_START_DELAY=60..120`, `EPHEMERAL_TEXTURE_STAGE_MB=64..512` y `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM=1` en caché limpia, y `EPHEMERAL_RT_MISS=1` elevó el rendimiento en escena 3D a **3,9–4,2 FPS** (`141–159 ms` en GPU). El síntoma visual pendiente en primeros planos es la boca/mandíbula estirada o deformada, presente tanto con `RT_MISS=1` como sin él y con `0` PSOs pendientes.

### Cambios y puertos aplicados (8 de diciembre)

Sobre `a7eb115`, portados desde `larp` (`bf53ca5..7e48417`) sin modificar `crates/shader/` para conservar intactas las cachés locales:

- **Descriptores (`c5afd02`)** en [descriptor/host.rs](../../crates/gpu/src/descriptor/host.rs): `sampler_in_views` evita llamar `CreateSampler` sobre heaps de vistas en `make_at`, `make_listed` y espejado de slots, colocando una vista nula.
- **Retención COM de fences (`6e1c82a`)** en [fence.rs](../../crates/gpu/src/fence.rs), [queue.rs](../../crates/gpu/src/queue.rs), [queue/behind.rs](../../crates/gpu/src/queue/behind.rs) y [host.rs](../../crates/gpu/src/host.rs): `FenceRef` retiene una referencia COM en `Held::Wait`, `Held::Signal`, `Late::Signal` y `late_signal`.
- **Audio XMA (`4869b47`)** en [xma.rs](../../crates/formats/src/xma.rs): `next_frame` detiene el recorrido ante el centinela `0x7fff`.
- **TLS estático (`5e6f497`)** en [tls.rs](../../crates/loader/src/tls.rs): `patch` valida `i32::try_from(rel)` antes de escribir y `redirect` restaura protección y vacía caché de instrucciones si falla.
- **Sonda por cuadro capturado (`EPHEMERAL_FRAME_SHADERS=1`)** en [draw.rs](../../crates/gpu/src/draw.rs#L5207-L5235): `note_frame_shader` registra una vez por cuadro capturado cada `dispatch`, `mesh-compute` e `indirect-*` con su `pipeline`.
- **Ruta experimental de shaders (`EPHEMERAL_SHADER_EXPERIMENTAL=1`)** en [crates/shader-exp](../../crates/shader-exp): incorpora `table_slot_words` (`victory-rx580` `e95a569`, control `EPHEMERAL_TABLE_SLOT_WORDS=0`), `pure_directory` (`victory-rx580` `4209798`, control `EPHEMERAL_PURE_DIRECTORY=0`) y redondeo de `v_rcp_f32` previo a cuantización (`rcp_quantized` / `rcp_rounded` de `larp` `9b3d8db`).
- **Reemplazos HLSL opt-in (`EPHEMERAL_SHADER_REPLACE=1`)** en [shader_replace.rs](../../crates/gpu/src/shader_replace.rs): carga `<hash>.<stage>.dxil` compilados con `/usr/bin/dxc` (`1.10.2611.19`) desde `<dir_exe>/shader-replace`; en Linux/RADV con `RADV_DEBUG=wave64` habilita `EPHEMERAL_SHADER_REPLACE_ANY_WAVE` automáticamente.
- **Dispersión de texturas vigiladas (`EPHEMERAL_TEX_TURN_SPREAD`)** en [texture.rs](../../crates/gpu/src/texture.rs) (`victory-rx580` `ef7507c`) y **retiro atómico de descriptores dinámicos (`give_back`)** en [descriptor/host.rs](../../crates/gpu/src/descriptor/host.rs) (`larp-amd` `c7d9aa1`).
- **Documentación de variables y referencias** en [variables-y-procesos.md](variables-y-procesos.md), [variables-and-processes.md](../en/variables-and-processes.md), [referencias.md](referencias.md) y [references.md](../en/references.md).

### Corridas del día (RX 5500, Wine 11.23 + VKD3D-Proton `020fc9441762f67+`, `mesh=false`)

| Corrida local (`local/runs/`) | Sesión / configuración clave | Resultado y mediciones |
| --- | --- | --- |
| `20261208-064409-F11zuC` | `amd-ge-live`, `EPHEMERAL_RELAY=1` | `rc=5` a los 48 s (`0x887A0005` / `VK_ERROR_DEVICE_LOST`) tras el frame 1024; sin avisos de `sampler_in_views`. |
| `20261208-064934-MIWDwu` | `amd-ge-live`, `RELAY=0`, `LATE_WAIT=0`, `AUTO_FRAME=1` | Estable >4 min; `frame-1131.png` limpio en escena 3D (`0,4 fps`, `4.539` dibujos/cuadro frenado por volcado continuo de ~325 render targets/s). |
| `20261208-071007-9kS4VK` | `amd-ge-nobloom`, `ZERO_COMPOSITE_BLOOM=1`, `STAGE_MB=64`, `AUTO_START_DELAY=60` | Estable >7 min; `frame-2048.png` y `frame-4096.png` nítidos sin halo de bloom; `170.984` texturas (`11.287 MB`); con `0 being made` se mantuvo en **2,7–2,9 FPS** (`339–380 ms/cuadro`, `4.015` dibujos/cuadro). |
| `20261208-073119-Y1utTZ` | `amd-ge-nobloom`, `LATE_WAIT=1`, `MESH_BATCHES=8` | `rc=5` a los 69 s por fallo de página en GPU (`GCVM_L2_PROTECTION_FAULT_STATUS: 0x601031`, `TCP`, `PERMISSION_FAULTS: 3`) → `VK_ERROR_DEVICE_LOST`. |
| `20261208-073349-FbGHyl` | `amd-ge-nobloom`, `LATE_WAIT=0`, `MESH_BATCHES=8`, `AUTO_START_DELAY=15` | Sin *page fault* (confirma que `LATE_WAIT=1` lo disparaba), pero `753` PSOs pendientes y mayor tiempo GPU (`318,9 ms`, `1,4–1,6 FPS`). |
| `20261208-073642-67ovNE` / `20261208-074541-weEHcZ` | `amd-ge-nobloom`, `LATE_WAIT=0`, `MESH_BATCHES=1`, `AUTO_START_DELAY=120` | Estable >12 min; `0 being made`, `0` dibujos descartados, **2,6–2,7 FPS** (`377,2 ms/cuadro`, `4.411` dibujos/cuadro), cola de texturas en `~585 waiting`. |
| `20261208-080447-NhTwIj` | `amd-ge-nobloom`, `TEXTURE_STAGE_MB=512` | Texturas nítidas (`100.853` subidas, `5.956 MB`); persiste la deformación en boca/mandíbula. |
| `20261208-081344-QnJTPy` | `amd-ge-rtmiss`, `RT_MISS=1`, `ZERO_COMPOSITE_BLOOM=1`, `STAGE_MB=512` | Omite ~382 *dispatches* `ray-traced skin`/cuadro; GPU baja a **`141–159 ms`** y sube a **3,9–4,2 FPS** (`238–253 ms/cuadro`); las bocas siguen igual, descartando relación con RT. |
| `20261208-114532-YtWetE` | `amd-ge-rtmiss`, `RADV_DEBUG=wave64`, `SHADER_EXPERIMENTAL=1`, `SHADER_REPLACE=1`, `TABLE_SLOT_WORDS=0` | `usable=21 refused=0` (18 reemplazos cargados); `frame-4595.png` limpio sin rayado `wave32`, **3,0 FPS** (`199,9 ms` GPU a `5.198` dibujos/cuadro, con volcados activos); la boca sigue deformada (son shaders de iluminación/RT). |
| `20261208-120704-eXO6oA` | `amd-ge-rtmiss`, `EPHEMERAL_MESH_INDEXED_EXP=1` (prueba y reversión) | **1,8 FPS** (`329,7–338,0 ms` GPU) y triángulos estirados en `frame-4512.png`; ruta experimental retirada del código tras la prueba. |

**Siguiente paso:** ejecutar `Ephemeral.exe play <exe-del-juego>` (o el lanzador local no versionado en `local/`) con `EPHEMERAL_RT_MISS=1`, `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM=1`, `EPHEMERAL_RELAY=0`, `EPHEMERAL_LATE_WAIT=0`, `EPHEMERAL_CAPTURE_ON=<ruta-a-capture-frame.request>` y `EPHEMERAL_FRAME_SHADERS=1`, y disparar una captura durante una cinemática con la boca deformada para revisar los hashes de *compute* y *mesh* registrados en el log. *(Nota: las carpetas `local/amd-ge-*` y `local/runs/` citadas arriba son sesiones y registros locales fuera de Git.)*

---

## Estado y relevo · 7 de diciembre de 2026

**Prioridad: recuperar los materiales del interior y medir cuándo quedan disponibles en GPU.** El fallback mesh llega al mundo y dibuja personajes. El usuario sigue viendo superficies interiores sin textura aparente tras una carga larga, y en primer plano, una boca irregular y brillos anómalos en los ojos. Son síntomas distintos; no se ha confirmado una causa común. La escena completa documentada el día 6 se conserva como referencia histórica, no como garantía para las corridas actuales.

### Entorno y corridas de referencia

Las pruebas fueron offline con archivos locales, RX 5500 (`Navi 14`), Wine y VKD3D-Proton `020fc9441762f67+`, `mesh=false` y un lote mesh. El árbol de trabajo parte de `e14759f` y contiene cambios locales. En `local/amd-ge-live`, `Ephemeral.exe` es el binario de control anterior a los cambios del día 7; `Ephemeral-texture.exe` es el binario de diagnóstico y se selecciona con `PLAY_TEXTURE_DIAGNOSTICS=1`. No atribuir diferencias entre ambos a un solo cambio sin una prueba aislada.

| Corrida local (`local/runs/`) | Evidencia y alcance |
| --- | --- |
| `20261207-092539-adrQZ3` | Binario de control: `rc=5` a los 49 s, al entrar al mundo. AMDGPU registró `gfxhub page fault` y un reinicio de la cola gráfica; VKD3D-Proton informó `VK_ERROR_DEVICE_LOST`. Última muestra: 3,7 FPS y 2.814 dibujos/cuadro. El relay tenía envíos adelantados, pero no se demostró que provocara el fallo. |
| `20261207-093317-EivpBJ` | Con el control y `EPHEMERAL_RELAY=0`, los personajes volvieron a verse según el usuario, aunque faltaban materiales y persistía la deformación facial. `frame-1205-ops.txt` registra seis `DROPPED being made`, el pase mesh de profundidad `30332cf87c4e0eae` y el compute de material `54bcc8478432ba15`. Hay volcados de profundidad y G-buffer, pero no PNG presentado del 1205. |
| `20261207-101145-G6cqZ9` | Binario de diagnóstico, autoarranque y capturas cada 20 s: `rc=124` (límite de 105 s). El cuadro 1141 conserva cara y ropa en el G-buffer (`frame-1141-21-0xe1a523ce0-1280x720-f27.png`), sin `DROPPED being made` en su traza. En la última muestra seguían omitiéndose 112 indirectos/cuadro (0,3 FPS, 890 dibujos/cuadro). Son mediciones distintas. |
| `20261207-105246-Hgx2RV` | Traza de materiales del escenario sin los controles de exposición ni bloom. Última muestra: 0,3 FPS, 2.560 dibujos/cuadro, 47 indirectos omitidos, 28.389 texturas en espera y 23.738 comprobaciones que encontraron recursos sin mapear. Los dos últimos son contadores globales, no texturas identificadas de una pared. |

### Qué prepara las texturas del interior

- En `frame-1109-ops.txt` de `20261207-105246-Hgx2RV`, `PS_DeferredTextured` (`89069e131eabee03`) y `PS_DeferredTextured_AlphaClip` (`b8e4a3f98d0d271e`) consumen materiales del escenario. De las 346 referencias trazadas a vistas colocadas candidatas, ninguna tenía `host_copy=false` ni `mapped=0/...`. No se registró `DROPPED being made` en ese cuadro. `EPHEMERAL_LIST_SLOTS` enumera candidatos extraídos de tablas y datos de material, **no** el descriptor ni el mip que el shader muestrea efectivamente.
- El dibujo 4199 de la variante *alpha clip* contiene en su registro de material el slot **77561**: BC7 sRGB 512×512, ocho mips, dirección `0x773b8a000`, 352.256 de 352.256 bytes mapeados. `recheck=true` indica que, tras registrar una subida completa, la cola volverá a comprobar si cambiaron los bytes; **no** indica una primera subida pendiente ni prueba que la copia haya llegado a GPU a tiempo. Repetir la traza con esa dirección (`20261207-105633-9qW0gh`) no produjo eventos para el rango. No asumir que la dirección identifica el mismo recurso en otra corrida.
- Para texturas colocadas seleccionadas por índice, [`draw.rs::heap_textures`](../../crates/gpu/src/draw.rs#L3131) atiende los slots, los reprograma tras cambios de mapeo y prepara su subida. [`texture.rs::record_upload`](../../crates/gpu/src/texture.rs#L978) graba las copias por mip. El shader de material consume la vista; no es el productor de esas copias.
- **Control de personaje, no del interior:** en `20261207-094000-gL0NGk`, `54bcc8478432ba15` declara la BC7 1024×1024 `s0+224` (`0x644e60000`); se leyó su mip 0 de GPU y los cuatro volcados (1089, 1093, 1117, 1167) fueron idénticos. En `20261207-094309-tJYfmk` quedaron registrados el mapeo de las 22 páginas del rango de staging y las copias de los 11 mips en los cuadros 84 y 1144. El cruce no encontró escrituras DirectStorage para esos respaldos ni para esa dirección. No se identificó quién llenó los bytes ni qué mip leyó el pase al dibujar.

**Siguiente prueba:** capturar **después de que abra el iris**, en el mismo plano, una pared, piso o mueble visiblemente sin material. En **una sola corrida**, identificar su dibujo y el índice efectivo del material; registrar slot, vista, recurso, mip y los tiempos de mapeo, lectura/decodificación, copia y disponibilidad en GPU antes del consumo. Guardar la imagen presentada, la traza de operaciones, profundidad y G-buffer. Repetir con el mismo perfil, backend y binario, y anotar FPS, dibujos y pases omitidos. Para la boca y los ojos, usar un primer plano aparte: comparar profundidad/G-buffer y los datos faciales de 16 bits antes de tocar posiciones o UV.

### Diagnósticos disponibles y límites

- `EPHEMERAL_SHADER_TRACE` acepta hashes de 16 dígitos separados por comas, tal como aparecen en `frame-*-ops.txt`. Registra `SHADER-TRACE` con firmas de entrada y salida (incluida la interpolación), origen y propiedades de descriptores, y layout mesh. Solo los shaders seleccionados omiten la caché persistente de traducción. Los cuatro hashes probados (`30332cf87c4e0eae,8f690b0f5dbbce02,271a87c54ac648a5,54bcc8478432ba15`) tradujeron sin error. En el par mesh/pixel, filas y máscaras coinciden; `TEXCOORD1` y `TEXCOORD4` se amplían de 16 a 32 bits en ambos lados. Eso no valida los valores recibidos en GPU.
- Los cambios locales de `emit` comparten el offset del scratch entre compute y vertex y copian palabras de 32 bits antes de reinterpretarlas según el atributo. También se valida el tamaño de registros y los terminadores de nombres en `ISG1`/`OSG1`. Son cambios probados en sintético; no hay corrección visual confirmada ni evidencia para cambiar los lectores `dxbc.rs` o `dxil.rs` por estos síntomas.
- `EPHEMERAL_COMPOSITE_PROBE=1` toma muestras 4×4 antes y después de `PS_CompositeNMB`. En el cuadro 1155 de `20261207-102953-BQwIof`, una posición con RGB de escena `(0, 0, 0)` y de bloom `(0,609; 1,203; 2,063)` salió del compositor como `(0,728; 0,744; 0,754)` en escala 0–1. La exposición original estaba activa. Ni forzar la ganancia a 1 (`20261207-102351-FN8wST`) ni anular solo `s1+288` (`20261207-104813-iD4jTg`) eliminó el velo en los tramos capturados. El usuario lo identifica con la apertura tipo iris de una cinemática: **no usar esa transición para diagnosticar pérdida de materiales ni salida HDR**. Dejar apagados `EPHEMERAL_TEST_UNITY_EXPOSURE` y `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM`.
- El lanzador local, fuera de Git, acepta `EPHEMERAL_AUTO_START=1` (un pulso de A tras la primera captura y un retraso de 8 s, configurable con `EPHEMERAL_AUTO_START_DELAY`) y `EPHEMERAL_AUTO_FRAME=20` (una solicitud de captura cada 20 s, sin acumular pendientes; `0` desactiva). Para una prueba corta de materiales, añadir al comando habitual `PLAY_TRACE=1 EPHEMERAL_LIST_SLOTS=89069e131eabee03,b8e4a3f98d0d271e EPHEMERAL_RELAY=0 EPHEMERAL_PIPELINE_COMPUTE_WAIT=1`. La espera reduce el riesgo de perder un compute de inicialización, pero no garantiza que no se omitan pases. `PLAY_TRACE=1` guarda también `storage.tsv`. Las capturas, los binarios y los logs permanecen en `local/`, fuera de Git.

## Referencia histórica · 6 de diciembre de 2026 (tarde)

**Resultado de esa corrida.** La geometría, los personajes, el suelo, la iluminación y las texturas 3D se renderizaron completos en RX 5500 (`Navi 14`, Wine + VKD3D-Proton, `mesh=false`). Falta reducir el tiempo por cuadro en escenas densas (~5.800 dibujos/cuadro) para sostener un piso mínimo estable de **>= 10 FPS**.

### Causa raíz resuelta en `mesh_as_compute` (`mesh=false`)

1. **Diagnóstico:** El desmontaje DXIL de `30332cf87c4e0eae` y `8f690b0f5dbbce02` más la sonda `EPHEMERAL_MESH_PROBE=1` ampliada con `g1_idx` ([draw.rs](../crates/gpu/src/draw.rs), `MESH_PROBE_LOGGED` en [host.rs](../crates/gpu/src/host.rs)) demostró que incluso con `dispatch=[2..7, 1, 1]`, la escritura incondicional inicial en `SLOT_MESH_INDICES` (`u251`) del grupo 1 nunca ocurría (`g1_idx=[0, 0, 0, 0]`).
2. **Causa y corrección:** En [`stays_root_descriptor`](../crates/gpu/src/pipeline/host.rs#L1287-L1297) ([pipeline/host.rs](../crates/gpu/src/pipeline/host.rs#L680-L685)), cuando `bounded_root_srvs()` estaba activo, `SLOT_MESH_VERTICES` (`u252`) y `SLOT_MESH_INDICES` (`u251`) se emitían como `D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE` en lugar de `D3D12_ROOT_PARAMETER_TYPE_UAV`, haciendo que `SetComputeRootUnorderedAccessView` y `SetGraphicsRootUnorderedAccessView` ([draw.rs](../crates/gpu/src/draw.rs#L2354-L2358)) fallaran silenciosamente. Al conservar ambos slots como descriptores raíz UAV se restauró toda la geometría 3D.
3. **Prueba sintética:** `pipeline::host::tests::mesh_scratch_uavs_stay_root_descriptors` (pasó bajo Wine en `0.00s`).

### Cambios y puertos aplicados

- **SRV/UAV colocadas (`larp` `a398502`):** Reconstrucción del slot cuando se recrea una vista con la misma descripción normalizada y dirección virtual ([descriptor.rs](../crates/gpu/src/descriptor.rs), [descriptor/host.rs](../crates/gpu/src/descriptor/host.rs); prueba `placed_srv_and_uav_remake_slot_when_recreated_with_same_record`).
- **Pool de snapshots (`larp` `ed3d31d`):** Límite de 64 MiB en `give_back` y descarte inmediato de búferes > 64 MiB ([shadow.rs](../crates/gpu/src/shadow.rs); prueba `snapshot_pool_caps_total_and_rejects_oversized_buffers`).
- **Caché `texture_at` (`larp` `1b3a83d`), presupuesto de texturas y reintentos:** Caché por hilo en `texture_at`, intervalo de reintento por cuadro (`1000 / took` en `4..=32`) y eliminación del tope de 4096 MiB en `shared_texture_headroom` ([resource.rs](../crates/gpu/src/resource.rs), [draw.rs](../crates/gpu/src/draw.rs); `refused_for_room` bajó de `1,025/pass` a `0`).
- **Compilación selectiva RT:** `ray_only_skipped` omite `make::early` en pipelines compute exclusivos de raytracing ([pipeline.rs](../crates/gpu/src/pipeline.rs)).
- **Ring de 4 búferes *scratch* y barreras UAV acotadas:** `shared_mesh_geometry_ring` (4 × 32 MiB) en [host.rs](../crates/gpu/src/host.rs#L1378-L1405), `uav_barrier_for(Some(scratch))` en [indirect.rs](../crates/gpu/src/indirect.rs#L758-L775) y rotación por draw sin barrera final en `with_mesh_output` ([draw.rs](../crates/gpu/src/draw.rs#L4607-L4652)). Se conserva `self.host_roots[1] = 0` porque `mesh_arguments` altera la firma raíz compute; no reiniciar `host_roots[1]` provoca `page fault` (`[gfxhub]`). `EPHEMERAL_CARD_REHASH_RUNS` queda activo por defecto (`=0` para desactivar).
- **Optimización de `mesh_vs`:** *Early-out* para triángulos degenerados (`i0 == i1 || i1 == i2 || i0 == i2`) sin cargar atributos de vértice, emitiendo `qNaN` (`0x7fc0_0000`) en `SV_Position` para descarte garantizado, y `rawBufferLoad` vectorizado (`mask = (1 << e.cols) - 1`) en [mesh_vs.rs](../crates/shader/src/emit/mesh_vs.rs#L73-L145).
- **Índices escalares de heap en AMD (`larp-amd` `f6954fc`, `96aa344`):** `heap_first_lane` (`EPHEMERAL_HEAP_FIRST_LANE=0|1`, activo por defecto en GPUs AMD `0x1002`) aplica `waveReadLaneFirst.i32` antes del *clamp* de `createHandleFromHeap` cuando el índice no está marcado como no uniforme ([shader.rs](../crates/shader/src/emit/shader.rs), [lower.rs](../crates/shader/src/emit/lower.rs), [mod.rs](../crates/shader/src/emit/mod.rs), [host.rs](../crates/gpu/src/host.rs)).
- **Streaming DirectStorage y asignaciones (`larp` `a9a94f5`):** `MAX_HOL_BYPASS = 4` en [dstorage.rs](../crates/hle/src/modules/dstorage.rs) evita bloqueo *head-of-line* de lecturas pequeñas tras peticiones grandes en *staging* y baja prioridad de *workers* (`THREAD_PRIORITY_BELOW_NORMAL`), más `Vec::new()` diferido en `State::tables` ([draw.rs](../crates/gpu/src/draw.rs)) para evitar asignaciones cuando no hay descriptores indexados/halves.
- **Iluminación y atómicos enteros (`larp-amd` `0184c6d`, `254533d`):** `image_load` / `image_load_mip` cuyo resultado se consume solo como entero (`image_load_read_as_int`) emite `ElementType::U32` (`0x405`) + `textureLoad.i32` para no corromper máscaras de sombras locales ni *tiled light grids*, y los atómicos de búfer elegidos por índice del heap usan vistas tipadas `R32_UINT` / `R32_SINT` (`0x105` / `0x104`) cuando la tabla de strides marca `VIEW_INTEGER` con stride 4 ([lower.rs](../crates/shader/src/emit/lower.rs)).

### Mediciones y verificaciones de la referencia

- **Corrida 9 min (`local/runs/20261206-164640-iM668W`):** RX 5500 (`Navi 14`), Wine + VKD3D-Proton, `mesh=false`, `EPHEMERAL_MESH_BATCHES=1`, `EPHEMERAL_CARD_PASS_TIME=0`.
  - **Visual:** Escena 3D de la prisión completa en `local/runs/20261206-164640-iM668W/frames/frame-6636.png`.
  - **Rendimiento:** 22.2–30.4 FPS en transición/video; **3.5–6.9 FPS** (típico **4.1–5.4 FPS**, `228.8 ms/frame`) en el tramo 3D denso de **5,816 draws/frame** y **25,347 grupos mesh/frame**.
  - **Desglose del cuello de botella:** GPU `162.9 ms` (con `26.9 ms` de GPU inactiva esperando CPU), CPU `preparing` `59.7 ms` (`30–31 ms` en *refreshes* de `46–47 flushes` de ~5,680 rangos con ~3,930 sin cambios, `236–254` *hash passes*, `77–79` *compare passes*), `copying back` `33.1 ms` (`47.1 MB`).
- **Verificación tras el último cambio:** `cargo +stable fmt --check`, `cargo +stable test --locked` (12 passed) y `cargo +stable clippy --locked --all-targets -- -D warnings` (Linux y `x86_64-pc-windows-msvc`) sin advertencias.

### Referencia para optimizar la prisión con `mesh=false`

En `20261206-164640-iM668W/runtime.log`, las ocho ventanas de telemetría entre 5.500 y 6.500 dibujos/cuadro dan medianas de 5.770 dibujos, 253,65 ms/cuadro (3,95 FPS), 185,25 ms en GPU, 62,45 ms preparando y 49,95 ms copiando de vuelta. Las fases pueden solaparse. El objetivo de 10 FPS exige 100 ms/cuadro. Comparar el mismo plano y la distribución de tiempos, además del promedio.

A las 16:55:35, la asignación `0x2b92990000+0x1412200` encabeza el tráfico con 21,05 MB enviados y 21,04 MB recuperados por cuadro. De 322 piezas enviadas, 321 viajaron en ambos sentidos. La intersección prueba que coinciden los rangos. Para decidir si puede omitirse una transferencia hay que identificar el último escritor y el siguiente lector y comprobar si los bytes cambiaron. La dirección corresponde a esta ejecución.

Para atribuir el coste, repetir el mismo plano con `EPHEMERAL_CARD_PASS_TIME=1` y `EPHEMERAL_CARD_PASS_SPLIT=1`, manteniendo el resto del perfil. Registrar por separado envíos, hashes y comparaciones, y cotejar con la corrida sin sondas para estimar su coste. Estas marcas miden las listas de sincronización de memoria. El coste del fallback mesh requiere su propia medición.

### Pruebas de estabilidad del fallback · 6 de diciembre de 2026

Dos listas de comandos independientes pueden usar el mismo slot del ring de geometría. `with_mesh_output` emite una barrera UAV sobre ese recurso antes de sobrescribirlo y otra entre el despacho y el dibujo. Esto cubre también el primer uso en una lista recién grabada. La cuenta local de slots usados se perdía al cambiar de lista. Esta corrección cubre las reutilizaciones en la cola gráfica.

Durante la expansión mesh, `roots_ref` consulta directamente los argumentos gráficos del juego. Antes clonaba el vector y las constantes por despacho. La prueba de regresión asigna constantes distintas a gráficos y cómputo y verifica ambos lados de una expansión. Para las capturas, el CRC de PNG usa la implementación de zlib-rs ya enlazada. En 128 repeticiones sobre el IDAT del cuadro 6636 (427.546 bytes incluidos los cuatro bytes del tipo), el cálculo en Linux release pasó de 1.570 a 28 µs con el mismo CRC. Esto mide únicamente el cálculo del checksum.

**Corrida de control `20261206-170227-iL60Jd`.** Base `805e0ca` con cambios locales, RX 5500, Wine y VKD3D-Proton `020fc9441762f67+`, `mesh=false`, un lote y las sondas de tiempo de memoria activas. Incluyó la corrección de barreras. En el objetivo «Consigue dinero ya», las 11 ventanas desde las 17:08 dieron 13,9–15,7 FPS y 429–488 dibujos/cuadro. Las sondas dieron medianas de 6,41 ms en copias y dispersión, 0,59 ms en la barrera y el hash posterior, y 5,47 ms en comparaciones. El operador terminó la corrida a los 387 s. Máximos de 85,5 °C en CPU y 49 °C en el sensor de borde de la GPU. Este plano tiene mucha menos geometría que el interior de la prisión.

## Encargo histórico de carga · 6 de diciembre de 2026

**Objetivo.** Recuperar el suelo y los materiales del personaje en la primera escena 3D. Entregar una comparación del mismo plano o identificar la primera operación donde se pierden vértices, cobertura o bytes de textura.

**Punto de partida.** La corrida local `20261205-040933-TiuZX3`, sobre `805e0ca` con cambios locales, usó la RX 5500M con Wine y VKD3D-Proton `020fc9441762f67+`. Registró `mesh=false`, una reserva compartida de 32 MiB y el primer cuadro con al menos 500 dibujos en el 4508. A las 04:16:25 registró 9,2 FPS, 2.314 dibujos por cuadro y 6.496 MB de uso local frente a 7.324 MB de presupuesto. El cuadro 7556 muestra pelo y siluetas parciales. La captura del cuadro 4538 incluye el despacho `54bcc8478432ba15`. El hash de `CS_UpdateIndirection` (`15830160012e9dc8`) no aparece en las capturas de operaciones de esta corrida.

### Referencias para este encargo

- **SRV/UAV colocadas · larp** (`~/Github/refs/larp`, `ed3d31d0a9971c0b06fc901f6d09ece6ad990ab6`). El commit `a398502` rehace un slot cuando el título vuelve a crear una vista con la misma descripción normalizada en la misma dirección. El respaldo anterior podía quedar en el slot y su liberación dejar la vista a cero. Ephemeral también normaliza la descripción y reutiliza el registro. Reproducir con respaldos A y B de la misma forma y dirección, recrear el slot y liberar A. La lectura debe devolver el patrón de B. Comprobar también la escritura por UAV. Empezar por `create_placed_srv`, `create_placed_uav` y `HostHeap::mirror`. [Cambio en larp](https://github.com/gamingwithhomie/larp/commit/a398502ab502bfc64f5fde4189023d30b8a3a9c4) · [Descriptores de Ephemeral](../crates/gpu/src/descriptor.rs) · [Vistas del host](../crates/gpu/src/descriptor/host.rs)
- **Snapshots · larp** (`ed3d31d`). El fork limita su pool de snapshots a 64 MiB y rechaza un buffer individual mayor. Ephemeral ya libera fuera del lock, pero su objetivo es 512 MiB y puede conservar un primer buffer mayor. Medir RAM retenida, asignaciones y preparación en CPU antes de aplicar el límite. Evaluar el consumo local de GPU por separado. [Cambio en larp](https://github.com/gamingwithhomie/larp/commit/ed3d31d0a9971c0b06fc901f6d09ece6ad990ab6) · [Pool de Ephemeral](../crates/gpu/src/shadow.rs)
- **Conteos mesh · larp-amd** (`~/Github/refs/larp-amd`, `a02f9164cf1fe0057e6bdf9096ea4060fd76dcab`). `91a0ffe` usa los conteos reales del shader tras una barrera uniforme en programas compatibles. Sirve para diseñar una prueba de conteos y exportaciones en nuestro fallback. Ambos forks requieren mesh nativo para esos PSO. Sus puntajes comunitarios dejan sin validar el fallback por cómputo de la RX 5500M. [Cambio en larp-amd](https://github.com/iceboerg00/larp-amd/commit/91a0ffeaecb673f79f0c5dd608ddd237ab309bbc)

### Qué hacer y qué entregar

1. **Repetir el mismo tramo.** Mantener perfil Series S, resolución, caché, overlay y backend del control. Consultar la [guía de arranque](primer-arranque.md#linux-con-wine) para preparar otra máquina. Registrar revisión y cambios locales, adaptador, Wine y VKD3D-Proton, fase, FPS, dibujos por cuadro y uso frente al presupuesto de VRAM.
2. **Seguir el terreno.** Guardar la imagen, profundidad y G-buffer del mismo plano. Registrar argumentos mesh solicitados y ejecutados, grupos recortados y PSO omitidos. Seguir la UAV R16_UINT de 256 × 256 y seis mips desde que se crea su vista hasta `CS_UpdateIndirection` y el consumidor. Registrar slot, identidad del respaldo y mip. Si el despacho falta, localizar el primer punto donde se omite.
3. **Aislar un material del personaje.** Usar `54bcc8478432ba15` y su SRV `s0+224`. Comparar la cobertura de profundidad con el UAV inmediatamente después del despacho. El mip 0 ya se leyó de la GPU en corridas anteriores. Identificar qué mip se lee en ese pase. Si una vista colocada conserva el respaldo anterior, reproducir primero el caso A → B de larp con una prueba sintética.
4. **Entregar el resultado.** Guardar una captura antes y después, la traza de la operación relevante y los contadores mesh. Si el suelo sigue ausente, identificar qué comprobaciones pasaron y dónde se pierde la cobertura o el contenido. Mantener capturas, logs y archivos del juego fuera de Git. Ejecutar `cargo fmt --check`, `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings` y compilar para Windows x64 si se cambia D3D12. Registrar procedencia, revisión y licencia de cualquier código reutilizado.

En el equipo con el lanzador local, desde la raíz:

```bash
PLAY_TRACE=1 PLAY_TIMEOUT=8m EPHEMERAL_MESH_CAP_TRACE=1 \
  EPHEMERAL_LOG=warn,ephemeral_gpu::host=info,ephemeral_gpu::descriptor=info,ephemeral_gpu::pipeline::host=info,ephemeral_gpu::capture=info \
  bash local/run3d.sh
```

## Punto de partida · 3 de diciembre de 2026

Ephemeral ya entra en la transición 3D con su propio ejecutable y backend. El usuario vio objetos iluminados y geometría parcial a 5,1 FPS. Falta comprobar una escena completa, con suelo, geometría y materiales visibles. Para preparar una sesión desde cero, sigue el [primer arranque](primer-arranque.md). Para retomar el diagnóstico, usa la última corrida y el recorrido de las vistas UAV de este relevo.

Las mediciones de esta sección se hicieron antes de `0536b09`, sobre `65a41c1` con los cambios locales de baricéntricas y direcciones de vistas. La máquina de referencia usó RX 5500M, RADV 26.3.1, Wine 11.22 y VKD3D-Proton `020fc9441762f67+` de GE-Proton 11-16, con perfil Series S a 720p y un overlay local de tres TTPF. El par de DLL D3D12 proviene de GE-Proton y el proceso se ejecutó con Wine del sistema.

| Corrida o prueba local                          | Qué confirmó                                                                                                                                                                                                                                                                                             |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `local/runs/20261203-112335-C96V25/runtime.log` | El vigilante detuvo la prueba a los 57,6 s por alcanzar 85 °C en CPU. `rc=-15` corresponde a su señal de terminación. La aplicación seguía presentando durante la carga.                                                                                                                                 |
| `local/runs/20261203-112637-XRzG64/runtime.log` | Alcanzó el límite de 300 s con el fallback de baricéntricas. En el tramo 3D hubo cientos y luego más de mil dibujos por fotograma. El registro mostró cuatro rechazos compute relacionados con la lectura de descriptores como datos.                                                                    |
| `local/runs/20261203-113947-BhPZaB/runtime.log` | Creó en vivo los cuatro pipelines compute corregidos. Con tres workers, al final de la transición 3D registró 6,7–7,5 FPS y 1.844–2.007 dibujos por fotograma. Alcanzó el límite de 155 s con `rc=124`, máximas de 83,9 °C en CPU y 43 °C en GPU. Sus capturas periódicas se tomaron antes de ese tramo. |
| `local/fallback-next-pso.log`                   | 39/39 PSO reproducidos en la RX 5500M. Incluye los 35 casos capturados de baricéntricas y los cuatro compute. La sonda de arranque en un prefijo Wine nuevo también confirmó la copia D3D12 de 4.096 bytes.                                                                                              |

### Qué se corrigió

- **18 pipelines y desbordamiento de pila.** El par de DLL de GE-Proton 11-16 compiló los 18 PSO que fallaban con la otra compilación de VKD3D-Proton. Los cambios de tamaño de pila y las pruebas de RT anteriores se documentan en las [referencias](referencias.md).
- **Baricéntricas en RDNA1.** Cuando `BarycentricsSupported` es falso, el traductor pasa pesos interpolados y componentes planos de las esquinas a través de un geometry shader. Funciona con triángulos, rectángulos y mesh por cómputo. Se conservan las filas y columnas del enlace y se compacta la firma de entrada si falta espacio. El par mesh `857b2e13c9cc107f` y pixel `63051e97862e7dad` volvió a compilar. [Detalle técnico](referencias.md#baricéntricas-para-adaptadores-sin-soporte-nativo)
- **Direcciones de vistas elegidas por índice.** El shader recupera la dirección del título desde la tabla de vistas del host cuando los dwords del descriptor se usan como puntero. Volvieron a compilar `96ccb14ef981fd85`, `0e64f14fae060d04`, `002e93a6cc2aa355` y `07c93bfb77fecebb`. [Detalle técnico](referencias.md#direcciones-de-vistas-elegidas-por-índice)

## Qué investigar ahora

El aviso antiguo `placed unordered texture view not mirrored` mezclaba SRV sin recurso y UAV sin soporte. En [descriptor/host.rs](../crates/gpu/src/descriptor/host.rs), `placed_texture` intenta resolver las vistas de lectura, pero si falla, tanto una SRV como una UAV colocada llegaban a la rama que imprimía el aviso. La rama ahora solo lo registra para UAV. Para investigar una escritura perdida, busca una advertencia nueva y enlázala al shader que pide ese UAV.

Prueba con `EPHEMERAL_NULL_MAGENTA=1` (`local/runs/20261203-122226-PSVIUm`, 300 s, `rc=124`, CPU máx. 85 °C): ninguna de las 100 capturas muestreadas contiene píxeles magenta. La falta de magenta solo indica que en esas capturas no se observó el marcador. El sentinel de `magenta_for` se instala al crear la vista nula de una SRV 2D colocada y de unos formatos de color concretos. Quedan fuera las SRV ordinarias, vistas de otras dimensiones, UAV nulas y las texturas con vista válida pero contenido incompleto. Un pase también puede descartar la muestra o transformarla antes del cuadro final.

Corrida del 3 de diciembre de 2026 a las 12:08 (`local/runs/20261203-120842-3TVphd`, código actual `0536b09`, tres workers, sesión `local/amd-ge-live`): el vigilante la detuvo a los 194 s por temperatura (CPU 89,1 °C, `rc=-15`). Seguía en la ilustración de carga (`frames/frame-4784.png`, 30 FPS, 8–9 dibujos por fotograma) y nunca llegó al tramo 3D. Los pipelines pendientes bajaron de 2.571 a unos 808 «being made» y todos los que se compilaron al final eran compute. Así que lo que frena la transición es la cola de compilación y las paradas térmicas, y hasta entonces no se puede evaluar si faltan texturas o geometría. La caché de pipelines (`local/amd-ge-live/cache/pipelines`) existe, por lo que repetir la corrida con la misma sesión debería arrancar con menos pendientes. Una parada térmica previa fue causada por dos procesos `rg` del IDE que usaban la CPU: cerrar el IDE o esperar a que enfríe antes de lanzar.

En las muestras de la corrida larga el aviso tiene `address=0x0` y la palabra 2 vale 5768, el mapeo de componentes por defecto de una SRV. Además, una UAV 2D con dimensión 4 tendría las palabras 4–9 en cero tras pasar por `normal_placed`. Los ejemplos tienen 15 en la palabra 5. En dimensión 5 también conservan un 4095 en la palabra 7 que la normalización UAV habría borrado. Con el perfil usado, los ejemplos impresos corresponden a vistas de lectura sin dirección. `times` cuenta los intentos de la rama antigua, aunque solo se impriman muestras.

1. Repite el tramo 3D con la misma sesión y caché. Guarda una captura de esa fase y las muestras de FPS, dibujos por fotograma y comandos omitidos. En el registro, `being made` indica trabajo que sigue esperando compilación. Distingue esas omisiones de las escrituras UAV perdidas.
2. Sigue un solo descriptor desde su creación o copia hasta el despacho que lo escribe y la SRV o copia que lo consume. Registra el slot, el formato, el recurso o rango que lo respalda y el mip o subrecurso. Empieza en `View::Placed`, `placed_texture` y `make` en [descriptor/host.rs](../crates/gpu/src/descriptor/host.rs), y sigue la identidad y residencia en [resource.rs](../crates/gpu/src/resource.rs) y [draw.rs](../crates/gpu/src/draw.rs).
3. Antes de portar una ruta de otra implementación, comprueba con una prueba sintética que una escritura vuelve a observarse en el consumidor correcto. En la prueba de juego compara la misma fase, con y sin el cambio. Para DirectStorage registra por separado lectura, decodificación y disponibilidad en GPU. Para XDXR registra el rango de la asignación y el de su alias antes de escribir.

El otro coste medido en la transición es la preparación de cuadros, especialmente copias y subidas de texturas. La corrida de 155 s todavía omitía despachos indirectos mientras compilaba. Mantén la configuración fija al comparar. La captura parcial, los FPS de arranque y los PSO compilados comprueban avances distintos.

## Rastreo de una textura 2D y una 3D

La corrida de diagnóstico `local/runs/20261203-123102-ytU1ye` usa la sesión RX 5500M y permite capturar recursos intermedios con `PLAY_TRACE=1`, `EPHEMERAL_DUMP_TARGETS=1`, `EPHEMERAL_DUMP_DEPTH_READ=1` y `EPHEMERAL_DUMP_PED_TEXTURES=1`. Los índices de cuadro se refieren a esta corrida.

- **2D · cuadro 512.** Las operaciones 16–18 de `frames/frame-512-ops.txt` registran la subida de tres planos R8. El pixel shader `3bfe730f7e24ee1a` lee los tres mismos recursos y escribe el target de color, que vuelve a leerse en la operación 21. Tanto el target como el cuadro final contienen color. En el cuadro 1024, el pixel shader 2D `82ba5eae46a856a4` enlaza seis SRV BC7 colocadas y escribe un target con contenido. Estos dos controles confirman rutas 2D funcionales. Para un elemento 2D que aparezca mal hay que capturar su cuadro y localizar su propio descriptor.
- **Atlas de texto · cuadros 2977 y 2981.** El cuadro 2977 todavía no registra el shader de texto y presenta prácticamente negro. En 2981 la operación 946 sube el atlas A8 de 2.048 × 2.048 `0xb0d334ebe0` y la 948 lo lee como SRV `s0+0` en `FText` (`fb0b42420f99e5e7`), con mezcla alfa, sobre `0xafbb14db10`. El PSO se creó al inicio de la corrida. El cuadro presentado ya contiene trazos claros, aunque comparte la composición con otros dos dibujos 2D. Esta secuencia distingue la ausencia del dibujo en el primer cuadro de un fallo al cargar el atlas cuando se registra el dibujo. El capturador de finales de cuadro no guarda por separado la máscara alfa de esta SRV ni el resultado exclusivo de `FText`.
- **Menú en espera de A · cuadro 1024 de `local/runs/20261203-125112-2zoFUK`.** La captura muestra el fondo liso y los controles. Los 11 dibujos registrados son un `PS_BlitColour` de pantalla completa y diez dibujos de `FVertexCxformEAlpha`. Sus tablas de pixel shader carecen de SRV de imagen. Para ese cuadro no hay una textura de fondo solicitada por esos dibujos. La segunda corrida pasó del menú al video tras enviar una pulsación de A y allí cambió el conjunto de shaders.
- **3D · cuadro 3055.** La vista colocada BC7 de 1.024 × 1.024 en la dirección `0x644e60000` tiene un respaldo del host, `0xb0d3219040`. El mip de GPU se leyó y se decodificó a RGB con canales no uniformes. El registro de operaciones la enlaza como SRV `s0+224` de ocho despachos indirectos, entre ellos `54bcc8478432ba15`, que declaran como salida el UAV de G-buffer de 1.280 × 720 en `0xb1903b1510`. Los PSO de los primeros despachos estaban compilados. La mitad inferior de la imagen final está casi negra incluso con esa entrada presente.
- **La primera diferencia medible en el tramo 3D aparece en los buffers intermedios.** En el cuadro 3055 el stencil principal conserva el valor 7 en 915.081 de 921.600 píxeles y marca 6.519 con 69. Una profundidad de 24 bits usada en el cuadro presenta una distribución de cobertura similar. Esto localiza una parte del diagnóstico en geometría, profundidad o clasificación de materiales antes de la composición. Para demostrar causalidad hay que contar los grupos reales de los indirectos y leer profundidad y G-buffer antes y después del despacho, porque el volcado disponible se toma al final del cuadro y una pasada posterior puede limpiar o sobrescribir el recurso.

Los avisos antiguos de vistas BC sin dirección se registran ya durante la carga. Los archivos de diagnóstico contienen datos del juego y se quedan en `local/`.

El cuadro 3055 también identifica al productor del indirecto de personaje. `CS_HairTileClassify` llena el búfer que lee `CS_ResolveToGBufferTiled_7`, y `CS_HairTileArgSetup` escribe el rango del argumento `0xaf5ec9f0e0`. La traza backend confirma el enlace y la grabación del indirecto. Los conteos de grupos que escribió la GPU siguen por medir.

El registro sí confirma un fallo de textura en iluminación. Los slots 328361 y 328427 retuvieron la vista anterior durante 120 cuadros, aunque el recurso nuevo ya poseía una copia del host. El barrido de `sweep_kept` recreó ambas vistas. Las operaciones de los cuadros 2977 y 2981 vinculan las direcciones nuevas a `CS_FinalGather`, al prefiltrado de radiancia de probes y a la integración de irradiancia. Este fallo puede afectar la iluminación durante la transición. Su contribución al negro persistente requiere una comparación en el mismo tramo.

El fallback mesh indirecto hace otro recorte después del presupuesto general. `mesh_arguments` toma el mínimo entre los grupos restantes y la capacidad del búfer temporal de vértices e índices. El registro de dibujos descartados no cuenta los grupos que se pierden ahí. Con `EPHEMERAL_MESH_CAP_TRACE=1` el conversor compara ambos valores en la GPU, solo para los registros activos, sin cambiar el despacho ni el dibujo generado. El resultado mide grupos de geometría que no llegan al rasterizador. El registro de los contadores puede retrasarse hasta la siguiente entrega de la lista. Relacionar esa pérdida con una superficie concreta requiere comparar su G-buffer en el mismo tramo.

Para comprobar causalidad, el experimento `EPHEMERAL_MESH_SCRATCH_4X=1` fijaba el espacio de vértices en 4 MiB y el de índices en 1 MiB por registro frente a los límites históricos de 1 MiB y 256 KiB, con los demás límites de ejecución en vigor. La comparación debe observar el contador de grupos recortados y el stencil del mismo pase. Un aumento puede consumir más VRAM.

**Traza mesh con el tamaño normal.** En `local/runs/20261203-130538-sAvCIW` el contador registró 522.942 grupos recortados en 9.734 registros, sobre muestras que abarcaron 660 cuadros. La mayor muestra individual registró 5.329 grupos. El pase principal registró un scissor de toda la pantalla al comienzo del tramo 3D, con actividad de culling y generación de argumentos. En el cuadro 11404 (+600), el stencil principal tenía 915.358 píxeles en el valor de limpieza y 6.242 marcados con 69. La corrida se terminó al guardar ese punto para probar el tamaño de scratch mayor.

**Control con scratch 4×.** En `local/runs/20261203-131559-5jaX5t`, las muestras con pérdidas registraron 435.564 grupos recortados en 1.417 registros y abarcaron 456 cuadros. Con el tamaño normal hubo unas 14,7 órdenes recortadas por cuadro en las muestras con pérdidas, frente a 3,1 con 4×. Las ventanas y los cuadros difieren entre corridas, así que los totales no miden una recuperación exacta. En +600, el stencil principal marcó 5.123 píxeles en el control y 6.242 con el tamaño normal. La mitad inferior tenía hasta 6 en los tres canales RGB en el 58,63 % y el 53,03 % de los píxeles, respectivamente. Aumentar la capacidad permitió conservar trabajo pero no restauró la imagen de forma consistente. La corrida mantuvo los límites originales como control.

El lanzador del control 4× informó `rc=137` a los 536 s. El último muestreo térmico fue a los 523,63 s y registró picos de 81,5 °C de CPU y 45 °C de GPU. El vigilante no dejó su JSON de cierre y los registros disponibles no identifican quién envió la señal. La última contabilidad DXGI marcó 11.185 MB de uso frente a 8.176 MB de presupuesto local. No atribuir el cierre a un OOM ni a temperatura con estos datos. En esa corrida ya no apareció el aviso de UAV para las SRV BC sin dirección.

El recorte mesh es una pérdida 3D confirmada. La siguiente prueba debe medir la salida por registro mesh y su cobertura con un conversor por lotes que conserve los grupos en exceso, y correlacionar esa salida con los pases de profundidad y G-buffer. El barrido de descriptores debe evaluarse por separado con un shader que lea el slot afectado. Para atribuir una textura concreta a DirectStorage falta enlazar la solicitud, las páginas mapeadas y el mip que lee el shader.

**Prueba de lotes en el fallback RDNA1.** `EPHEMERAL_MESH_BATCHES=8` admite hasta ocho lotes por registro indirecto y reutiliza la misma reserva de geometría para todos los lotes. La reserva predeterminada ahora comparte 32 MiB de geometría en la cola gráfica. `EPHEMERAL_MESH_SHARED=0` vuelve al control de 1 MiB de vértices y 256 KiB de índices por lista. `EPHEMERAL_MESH_SCRATCH_32M=1` selecciona el diagnóstico histórico de 32 MiB por lista y tiene prioridad sobre el ajuste 4×. `EPHEMERAL_MESH_SCRATCH_4X=1` selecciona los límites históricos de 4 MiB de vértices y 1 MiB de índices para repetir el control. El valor predeterminado es 1 y el máximo de diagnóstico es 16. Cada lote usa los IDs del grupo que habría recibido el shader del juego. El límite general de trabajo de la lista se cobra una vez por registro. El contador `batched_groups` indica grupos admitidos por los lotes extra y `groups` indica los que excedieron todos los lotes. Los contadores se leen en una entrega posterior de la lista. Los lotes reservados añaden comandos aunque sus argumentos queden en cero, por lo que conviene comparar también los FPS.

Para el control usa `EPHEMERAL_MESH_BATCHES=1 EPHEMERAL_MESH_CAP_TRACE=1`. Para la prueba usa `EPHEMERAL_MESH_BATCHES=8`. En ambos casos conserva `PLAY_CAPTURE_ON=1 PLAY_TRACE=0 sh run3d.sh` desde `local/` y compara el mismo punto de la escena en profundidad, G-buffer y la imagen final. La traza del cuadro indica el número de lotes y la capacidad por lote de los registros del fallback. La cobertura y la iluminación están pendientes de esa comparación en la GPU.

**Arranque con 32 MiB.** La corrida `local/runs/20261205-023856-E4q4Jc` usó la base `805e0ca` con los cambios locales y el presupuesto de victory-rx580. En la RX 5500M con Wine 11.23 y VKD3D-Proton `020fc9441762f67+` confirmó `mesh=false` y llegó a la carga ilustrada a unos 30 FPS y 8–10 dibujos por cuadro. La captura `frames/frame-3072.png` muestra esa fase. El límite de 135 s venció con 664 PSO todavía en preparación y ningún grupo mesh indirecto solicitado en las muestras. Queda pendiente medir el efecto del presupuesto en la escena 3D.

**Caída de sesión en el tramo 3D.** La corrida `local/runs/20261205-024823-6hjfFg` usó el binario de trabajo con 32 MiB predeterminados, RX 5500M, Wine y VKD3D-Proton. El primer cuadro con al menos 500 dibujos fue el 10419. Cerca del cierre hubo muestras de 0,2–0,9 FPS y 1.665–3.651 dibujos por cuadro. El cuadro 10459 muestra el horizonte 3D y geometría parcial. A las 02:55:00, DXGI reportó 19.881 MB de uso local frente a 8.176 MB de presupuesto. El kernel registró `amdgpu_vm_validate() failed` y `Not enough memory for command submission!`. Hyprland generó un volcado y Wine perdió la conexión con X11. El lanzador registró `rc=1` a los 400 s. El incidente confirma presión de memoria al enviar comandos y deja sin aislar el coste de los búferes mesh. Se restauraron los límites históricos como valor predeterminado.

La corrida de referencia duró 1.201 s, hasta la parada manual para iniciar los controles. DirectStorage marcó 232.447 solicitudes completadas con código cero, incluidas 210.160 con zlib y 7.805 con BCPack. La traza registra cuándo terminó la solicitud y el códec indicado. El respaldo GPU se verifica con los volcados de cada recurso. El contador de cambios de textura detectados por huella tras la subida llegó al menos a 200. Al final seguían 4.940 texturas en espera y la contabilidad de DXGI marcaba 10.194 MB de uso con 8.176 MB de presupuesto para memoria local.

**Control con barrido de 8 cuadros.** En `local/runs/20261203-125730-nuyY6F`, 19 avisos muestreados registran una vista anterior a dirección cero, un respaldo nuevo ya existente y una recreación a los 8 cuadros. El contador disperso de cambios perdidos llegó a 2.048. Los umbrales de 8 y 120 observan ventanas distintas y sus totales no son directamente comparables. En el cuadro 6483, a 600 cuadros del primer cuadro 3D, el 94,53 % de la mitad inferior tenía los tres canales RGB en 6 o menos y el stencil principal conservaba el valor de limpieza en 912.442 de 921.600 píxeles. Adelantar el barrido recuperó vistas pero no eliminó las superficies oscuras. El control se terminó por señal tras 424 s, con máximas de 84,125 °C en CPU y 45 °C en GPU.

## Referencias AMD para la primera cinemática

La transición tiene dos rutas. Los clips Bink usan planos que rellena la CPU. Ephemeral ya conserva un búfer de subida por lista hasta su fence y la captura del cuadro 512 confirma que los tres planos llegaron a la composición. La primera escena en motor usa texturas paginadas, despachos indirectos y G-buffer. En sus primeras cuatro muestras de la corrida base se omitieron 112–189 indirectos por cuadro mientras se preparaban PSO. Más tarde se midió el recorte mesh aun cuando la telemetría marcaba cero dibujos omitidos. Las dos pérdidas pueden coexistir en la transición.

| Referencia local | Mecanismo relevante para Ephemeral |
| --- | --- |
| `jaxe` **`amd`** `0902398` | En `crates/jaxe-gpu/src/draw.rs`, `look_ms` y `frame_ms` estiman a partir de 350 ms cuándo volver a mirar los slots sin páginas. Ephemeral todavía usa `(4000 / took).clamp(16, 256)` con el tiempo entre pasadas, que pueden ejecutarse varias veces por cuadro. A 2 FPS, 256 cuadros son 128 s. Es un límite por cuadros y el mapeo puede despertar el slot antes. En `texture.rs`, `PreludeUpload::finish_refresh` decide si copia después de refrescar el staging en la entrega. Ephemeral ya tiene una ruta dedicada para planos Bink, pero en una textura normal limpia el refresco puede detectar un cambio cuando la lista que la usa ya se grabó sin la copia. |
| `SlaktarnVI` `1afad58` | `descriptor.rs::wait_for` materializa al crear la vista las texturas pequeñas con solo acceso UAV. El caso documentado es la tabla de páginas del terreno, R16_UINT de 256 × 256 y seis mips, que los shaders leen y escriben por índice. En Ephemeral, `wait_for` materializa tras acumular más de 64 slots o cuando otro uso crea el respaldo. El PSO de `CS_UpdateIndirection` (`15830160012e9dc8`) se creó en vivo. No lo encontramos ejecutado en los cuadros 3D instrumentados, así que esta hipótesis del terreno sigue abierta. |
| `ReVIctoryRe` `f165475`, `0a8f734` y `Valhalla-xmem` `5698f54` | La arena negra por argumentos mesh `(n,0,0)` se corrigió interpretando solo X. Ephemeral ya lo hace tanto en el clamp individual como en el batched. El recorte posterior por capacidad del fallback mesh sigue siendo independiente. ReVIctory también muestra al instante una textura completa y vigente y da hasta 500 ms para que lleguen sus mips. Valhalla evita que una subida anterior pise un subrecurso escrito por una copia GPU. |
| `foxhound` `ef0b06b`, `vesper` `eeb066d` y `victory-bogdy` `experiment/amd-preload` `0dc2483` | Foxhound prioriza los PSO productores de la primera escena y limita la espera acumulada. Vesper precalienta los realmente usados y deja la precarga especulativa desactivada. Bogdy registra dos pruebas sin texturas negras con un presupuesto de subida de 16 ms y dos cambios de copia/decodificación activos a la vez. Esas pruebas no aíslan un único arreglo y se hicieron en una RX 9060 XT. |

Jaxe/AMD documenta RX 6000 o superior en Windows, Vesper exige mesh shaders de hardware en RDNA2+ y ReVictory-RDNA3 se dirige a RX 7000. Sus resultados no validan el fallback mesh de la RX 5500M. En los presets de Jaxe revisados se activa un sustituto de luz ambiental. Foxhound también tiene un ajuste experimental para estabilizar ese sustituto. La iluminación se compara después de obtener cobertura en profundidad y G-buffer.

Para aislar la primera cinemática, el primer control es conservar misma caché y captura y cambiar solo el reintento de texturas sin páginas, sin elevar el presupuesto de subidas ni el scratch mesh. Se necesita un slot representativo con el instante de mapeo, el mip subido, el fence y el shader que lo lee para comprobar la mejora. En el control siguiente se mide cuándo se grabó por primera vez el productor compute que el consumidor necesita. El orden de llegada de páginas y el de compilación pueden cambiar entre arranques incluso con las mismas opciones.

## Cruce de textura, profundidad y G-buffer fuera del juego

La copia de diagnóstico en `local/texture-sandbox.C5dfK8/` usa los volcados de `20261203-123102-ytU1ye`, tomados con RX 5500M, Wine y VKD3D-Proton. Contiene el mip 0 BC7, su previsualización, las ocho operaciones consumidoras por cuadro y una superposición de los PNG de profundidad y G-buffer. La comparación se hizo sobre las capturas existentes.

| Cuadro | Profundidad principal con RGB distinto de cero | G-buffer con RGB distinto de cero | Píxeles compartidos |
| --- | ---: | ---: | ---: |
| 3005 | 11.245 | 11.245 | 11.245 |
| 3055 | 1.609 | 1.609 | 1.609 |
| 3095 | 1.598 | 1.598 | 1.598 |
| 3215 | 7.635 | 7.635 | 7.635 |
| 3575 | 8.091 | 411 | 411 |

El recurso BC7 `0xb0d3219040` contiene exactamente los mismos 1.048.576 bytes en los cinco cuadros. Los 65.536 bloques tienen prefijo de modo definido. En el cuadro 3055, la operación 664 declara ese recurso en `s0+224`, la profundidad principal `0xb0dd611aa0` en `s1+16` y el UAV de G-buffer `0xb1903b1510` en `s1+96`. La coincidencia espacial muestra la silueta parcial del personaje. En el cuadro 3575, los 7.680 píxeles exclusivos de profundidad forman una franja uniforme de 12 filas en el borde inferior de la captura. El stencil del mismo recurso solo registra 1.634 píxeles marcados con 69 a resolución completa. Los cuadros 3215 y 3575 tienen cero operaciones `DROPPED being made` en la traza capturada.

Los conteos de la tabla corresponden a los PNG de 640 × 360 al final del cuadro. La evidencia permite seguir el recurso hasta el pase y localizar la cobertura visible. La correspondencia con triángulos concretos requiere los argumentos indirectos que escribió la GPU y las salidas de vértices e índices del mesh. Para comprobar si ese consumidor usa los bytes correctos, el control es sustituir solo `s0+224` por un patrón BC7 compatible, conservar la profundidad y leer el UAV inmediatamente después de la operación 664. El mip 0 volcado comprueba presencia y estabilidad al final de cuadro. El contenido esperado, el mip que se muestreó y las escrituras de esa operación siguen por verificar.

El PNG del recurso D24 `0xb1905414f0` sale negro en el cuadro 3055 aunque el histograma crudo distingue 6.519 texels a 1.536 y 915.081 a 16.777.215. El capturador entrega el formato 39 del footprint a `to_rgba`, que interpreta esas palabras como flotantes. Para ese recurso se debe usar el histograma de 24 bits hasta corregir la visualización.

### Trazar la formación de la textura por páginas

Compila Ephemeral para Windows x64 con diagnósticos y usa ese ejecutable en la sesión. En Linux, el lanzador del relevo activa el TSV con `PLAY_TRACE=1`.

```bash
EPHEMERAL_TEXTURE_TRACE=0x644e60000+0x200000 \
  EPHEMERAL_LOG=warn,ephemeral_gpu::host=info,ephemeral_texture_trace=info,ephemeral_gpu::capture=info \
  EPHEMERAL_DUMP_TARGETS=1 PLAY_TRACE=1 PLAY_TIMEOUT=5m \
  python3 local/thermal-rerun.py
```

El valor es `dirección+longitud`, ambas en hexadecimal. La dirección del ejemplo viene del cuadro 3055 y puede cambiar al reiniciar. La traza sigue páginas XMem de 64 KiB. El bloque BC7 de 4 × 4 texels es la unidad de compresión dentro del mip.

| Registro | Campos después de la letra |
| --- | --- |
| `F` | Identidad del archivo y ruta solicitada |
| `R` | Cola, secuencia, archivo o fuente en memoria, offset, bytes de entrada, bytes solicitados, opciones, tiempos de solicitud y resultado |
| `D` | Cola, secuencia, tiempo, etapa terminada y bytes. `raw_read` indica una lectura directa al destino. |
| `W` | Cola, secuencia, tiempo, destino virtual hexadecimal o cero, desplazamiento en la primera página, bytes escritos, números de página solicitados e identificadores de respaldo en decimal |
| `V` | Tiempo, dirección virtual hexadecimal, bytes, identificador del primer respaldo en decimal y resultado del mapeo. En mapeos consecutivos el identificador avanza de 16 en 16. |

Para seguir un bloque, toma su identificador de respaldo del registro `V` y busca un `W` que escribiera en él dentro del intervalo de bytes marcado. Une `W`, `D` y `R` por cola y secuencia. Compara las marcas de tiempo, porque la escritura puede preceder al mapeo y una página puede recibir varias escrituras. Se registran las escrituras a páginas físicas aunque aún carezcan de alias dentro del rango seleccionado. Para destinos virtuales directos, `W` registra la dirección si intersecta el intervalo pedido.

En `runtime.log`, `ephemeral_texture_trace` indica la entrada al staging, la copia por mip grabada y la preparación de la SRV, con tiempo en milisegundos desde el epoch. El respaldo y la dirección enlazan esos eventos con el shader de `frame-*-ops.txt`. Para comprobar disponibilidad en GPU, cruza el respaldo con el volcado del cuadro seleccionado con `EPHEMERAL_CAPTURE_FRAMES`. En una textura BC, ese volcado conserva los bloques del nivel 0 del respaldo. El offset de layout es un campo del mip y los mips de la cola pueden compartir regiones. El registro de una copia por sí solo indica que se grabó en la lista.

**Prueba del 3 de diciembre.** La corrida `local/runs/20261203-202449-IBSN9x` usó la base `a357637` con la instrumentación local, RX 5500M, Wine 11.22 y VKD3D-Proton `020fc9441762f67+`. En el primer tramo 3D hubo muestras de 1,3–4,4 FPS y 2.877–4.088 dibujos por fotograma. El cuadro 3748 muestra iluminación y una silueta parcial con el suelo oscuro. El mip 0 del respaldo `0xdb4629b8f0` se leyó de la GPU en los cuadros 3590, 3594, 3618 y 3668, con los mismos bytes que en el cuadro 3055 del diagnóstico anterior. El shader `54bcc8478432ba15` volvió a declarar la vista `s0+224`. El intervalo vigilado mostró 32 páginas mapeadas. Los registros de escritura física de DirectStorage de la corrida no coinciden con esos respaldos, por lo que queda pendiente identificar quién llenó esa textura en CPU. La corrida terminó por tiempo a los 235 s.

En la prueba sintética `physical_page_destinations` bajo Wine, `V` y `W` coincidieron en dos respaldos consecutivos. Una solicitud escribió 100 bytes desde el desplazamiento 65.496, 40 bytes en la primera página y 60 en la segunda. La prueba también leyó los 100 bytes desde el alias virtual.

## Medir el arranque y probar contenedores locales

Para medir el tiempo real de carga, registra desde el inicio de la corrida hasta `the first frame of 500 draws or more` con `PLAY_TRACE=1`. Ese marcador identifica la entrada al tramo 3D. La captura de ese tramo sirve para comprobar la escena por separado. En el control de tres workers, la pantalla seguía en carga al llegar al límite de 201 s. `levels.rpf`, alojado en un disco mecánico, concentró 14.356 solicitudes de DirectStorage por unos 419 MB de entrada y 11.670 offsets distintos. La mediana de espera entre envío e inicio de la solicitud fue de 3,08 s. Quedaban 644 pipelines pendientes en la última muestra.

En la RX 5500M, seis workers alcanzaron el marcador 3D a los **118 s** y el cuadro 3350 mostró iluminación y geometría parcial. Las dos sesiones partieron de copias de la misma caché de pipelines y usaron el mismo overlay, Wine 11.22 y VKD3D-Proton `020fc9441762f67+`, con base `a357637` e instrumentación local. La caché de archivos del sistema pudo favorecer la segunda corrida. Los logs están en `local/runs/20261203-203337-sLsQGN` (tres workers) y `local/runs/20261203-203703-LhJvKt` (seis). El perfil de seis workers alcanzó 84,5 °C de CPU y 45 °C de GPU.

El [reempacador local](../local/startup-ab.5w22XB/repack-zlib.py) generó tres RDS5/TTPF desde los archivos originales de la instalación. Conserva ETPF, los identificadores y rangos virtuales, y pasa a bruto los bloques zlib. Verificó cada bloque reabriendo el resultado y comparándolo con los bytes originales ya decodificados. Las cargas BCPack conservan sus bytes y siguen usando el decodificador de Ephemeral. La variante ocupa unos 901 MB en conjunto, frente a unos 277 MB de los tres originales. Se monta con `EPHEMERAL_TTPF_OVERLAY` en una sesión local y los originales se abren en solo lectura.

Con el overlay propio y seis workers, `local/runs/20261203-204129-H3f5Xj` alcanzó el primer tramo 3D a los **105 s**. Las primeras muestras fueron de 3,3–3,4 FPS y 1.318–4.894 dibujos por fotograma. El cuadro 2612 muestra iluminación y geometría parcial con la superficie inferior oscura. La traza confirmó lecturas en bruto y BCPack de los archivos montados, incluidas 128 solicitudes BCPack del TTPF de gráficos que terminaron con código cero. La corrida acabó por tiempo a los 201 s, con picos de 84,25 °C de CPU y 45 °C de GPU. El control con el overlay de Gaby llegó a los 118 s. La caché de archivos del sistema ya tenía datos de las corridas anteriores, así que los 13 s de diferencia quedan como observación.

```bash
EPHEMERAL_SESSION="$PWD/local/startup-ab.5w22XB/own" \
  EPHEMERAL_TTPF_OVERLAY="$PWD/local/startup-ab.5w22XB/overlay-ephemeral" \
  EPHEMERAL_PIPELINE_WORKERS=6 PLAY_TRACE=1 PLAY_TIMEOUT=200s \
  python3 local/thermal-rerun.py
```

La precarga experimental de `levels.rpf` leyó 888 MB de rangos ordenados en 19 s. La corrida posterior fue interrumpida antes del marcador 3D, por lo que queda pendiente medir su efecto en el tiempo total.

## Créditos en la corrida de diez minutos

La corrida del 3 de diciembre `local/runs/20261203-210401-KojI5V` alcanzó el marcador 3D en el cuadro 3077 a los 121 s. El vigilante registró 600,79 s con `reason=elapsed` y `rc=124`. Los picos fueron 88,5 °C en CPU y 51 °C en GPU. La sesión usó la configuración Wine/VKD3D-Proton de la RX 5500M y el registro identifica VKD3D-Proton `020fc9441762f67+`.

- La captura del usuario muestra 9,4 FPS y corresponde al plano guardado cerca del cuadro 6077, con la misma tarjeta de créditos. En los cuadros 6069, 6077 y 6085 aparecen cabello y fragmentos del personaje sobre el fondo. La cara y el cuerpo carecen de cobertura visible en ese plano. El cuadro 6421 ya muestra la panorámica nocturna con nubes, iluminación urbana y otra tarjeta de créditos. El 6469 muestra una transición posterior.
- Desde el marcador 3D, la mediana de las 88 muestras periódicas fue de 6,35 FPS. Las 23 muestras de los últimos dos minutos tuvieron una mediana de 7,7 FPS y cero omisiones registradas por PSO y por indirectos. Cerca del cuadro 6077 hubo muestras de 1.286 y 1.050 dibujos por fotograma con cero omisiones en esos contadores.
- DirectStorage publicó 137.144 resultados con código cero. El registro también contiene avisos de texturas resubidas después de detectar cambios. Los datos de esta corrida dejan abierta la atribución de las superficies del personaje al contenido de un mip, a la salida mesh indirecta o a la cobertura de profundidad y G-buffer. Se guardaron operaciones de los primeros cuadros 3D y capturas presentadas de los créditos. Para localizar el defecto hace falta el mismo plano con argumentos indirectos, profundidad y G-buffer del cuerpo y del cabello.

### Capturar el plano mientras se reproduce

Inicia la sesión con captura manual. `PLAY_TRACE=0` evita los volcados automáticos de los primeros cuadros 3D.

```bash
PLAY_CAPTURE_ON=1 PLAY_TRACE=0 ./local/run3d.sh
```

Cuando aparezcan los personajes incompletos, ejecuta desde otra terminal en la raíz del repositorio:

```bash
touch local/amd-ge-live/capture-frame.request
```

Con `EPHEMERAL_SESSION` personalizada, crea el archivo en esa carpeta. Ephemeral consume el disparador y selecciona el cuadro dos cuadros después de detectarlo. En `local/runs/<corrida>/frames/` quedan la imagen presentada, `frame-<n>-ops.txt`, los targets de fin de cuadro y los mips BC que el capturador recoge del pase de personaje. `runtime.log` registra el cuadro seleccionado y los histogramas de profundidad y stencil. Este modo deja registrada la operación indirecta. La lectura de los valores del búfer de argumentos en el momento del despacho requiere instrumentación adicional.

### Resultado de las capturas manuales

La corrida `local/runs/20261203-212113-1jltoW` guardó los cuadros 7429, 7618 y 8693, con 250, 188 y 278 volcados y archivos de operaciones, respectivamente. Los tres planos muestran la silueta parcial. La corrida duró 601 s hasta el límite, con picos de 86,125 °C de CPU y 48 °C de GPU. Usó la sesión local de RX 5500M con Wine y VKD3D-Proton `020fc9441762f67+`. Cerca de los disparos se muestrearon 3,6 FPS y 4.151 dibujos por fotograma, 7,7 FPS y 936 dibujos, y 4,7 FPS y 1.442 dibujos, respectivamente.

| Cuadro | Stencil principal con valor 69 a 1.280 × 720 | Profundidad y G-buffer con RGB distinto de cero a 640 × 360 | Operaciones `DROPPED being made` |
| --- | ---: | --- | ---: |
| 7429 | 6.745 | Coinciden los 1.684 píxeles de ambas máscaras | 100 |
| 7618 | 7.087 | Coinciden 1.766 píxeles. Hay una franja de 12 filas solo en profundidad y 7 píxeles solo en G-buffer. | 0 |
| 8693 | 6.444 | Coinciden los 1.613 píxeles de ambas máscaras | 0 |

En el cuadro 8693, la operación 570 vuelve a enlazar `54bcc8478432ba15` con la profundidad `0xa4fb321030` y el UAV `0xa53b4e75e0`. Los dos PNG muestran únicamente la silueta parcial en la misma posición. El mip 0 de la BC7 enlazada en `s0+224` y volcada desde `0xa52f246110` conserva exactamente los bytes de la muestra anterior en los tres cuadros. La pérdida de cobertura se ve ya en los buffers intermedios de fin de cuadro. Falta observarlos por pase y leer los argumentos indirectos de esos despachos para distinguir entre poca geometría emitida, descarte en rasterización y una modificación posterior de los buffers.

## Reproducir en la máquina de prueba

Desde la raíz, con la sesión existente en `local/amd-ge-live` y el vigilante local disponible:

```bash
EPHEMERAL_PIPELINE_WORKERS=6 PLAY_TIMEOUT=5m python3 local/thermal-rerun.py
```

Para repetir el diagnóstico con trazas de DirectStorage y capturas más frecuentes:

```bash
PLAY_TRACE=1 EPHEMERAL_PIPELINE_WORKERS=3 \
  EPHEMERAL_LOG=warn,ephemeral_gpu::host=info,ephemeral_gpu::pipeline::host=info,ephemeral_gpu::capture=info \
  PLAY_TIMEOUT=5m python3 local/thermal-rerun.py
```

Para reproducir el conteo de grupos mesh recortados, recompila el binario de la sesión y añade `EPHEMERAL_MESH_CAP_TRACE=1`. La línea `indirect mesh groups cut or batched by the scratch capacity` indica los registros recortados, cuántos grupos se perdieron, cuántos entraron en lotes extra y cuántos cuadros cubre la muestra. Para correlacionarlo con profundidad, añade `EPHEMERAL_WALLS_TRACE=1`, `ephemeral_gpu::draw=info` al filtro y `EPHEMERAL_DUMP_TARGETS=1`. Pulsa A si el menú queda en espera. La versión anterior de la prueba sintética comprobó en la RX 5500M, bajo Wine y VKD3D-Proton, que el límite de cuatro grupos con un solo lote pierde cinco de los nueve grupos de un registro activo. El registro inactivo queda fuera del conteo. La prueba actual añade un segundo lote y comprueba que recupera cuatro grupos, cobra ambos registros activos una sola vez y vacía los lotes de los registros inactivos al reutilizar el búfer.

### Control de un lote y shader de sombras

La corrida `local/runs/20261203-232509-lKymeB` usó el binario de trabajo anterior a la corrección, Wine y VKD3D-Proton `020fc9441762f67+`. El cuadro 21238 muestra el horizonte del mundo, con el primer plano casi negro. Se registraron 426 operaciones de dibujo, 200 del fallback mesh de un lote. El filtro del control omitió la línea de FPS. La corrida alcanzó el límite de 20 minutos con máximas de 85,5 °C de CPU y 47 °C de GPU.

El contenedor local `dbdbf36298727135.compute.cdxil` identifica `CS_TraceShadowRays_FullAdaptive_ae7b9cf0_Wrapped`, en wave32 con grupos 4 × 8 × 1. El traductor anterior falla en `0xae80`. El reintento escalar produce 235.952 bytes de DXIL con ese mismo contenedor. En el lote de 2.680 descripciones `0x218`, el barrido offline subió de 466 a 468 traducciones. La evaluación de `0x1c8` de la referencia tradujo 539 de 11.034 descripciones. Para aislar el efecto de `dbdbf36298727135`, el control visual debe repetir el mismo punto con `EPHEMERAL_MESH_BATCHES=1`, `EPHEMERAL_NATIVE_COMPUTE=0` y el filtro `ephemeral_gpu::host=info` junto a los de pipeline y captura. La prueba de `0x218` se hace con la misma escena y solo ese interruptor activado.

La corrida de 155 s usó además `taskset -c 0-5` en esa máquina y mantuvo `EPHEMERAL_PIPELINE_COMPUTE_WAIT=0`. El vigilante imprime el archivo del lanzador y el TSV de temperaturas. La ruta del `runtime.log` queda dentro del registro del lanzador. Revisa los límites del vigilante local antes de usarlo. El tiempo de prueba y el límite térmico son condiciones independientes.

Para una máquina distinta, usa los comandos de la [guía de arranque](primer-arranque.md#linux-con-wine). Git ignora `local/play.sh`, `local/thermal-rerun.py`, los binarios y las sesiones. El overlay de referencia está en el equipo de prueba. Un clon limpio puede ejecutar la sonda y probar el paquete original. La llegada al mismo tramo con el paquete original y un perfil nuevo sigue por verificar.

## Historial del arranque

El bloqueo `0x80000003` en `game_scarlett_master.exe+0x3e42541` quedó resuelto con la corrección de rutas que se describe abajo. La corrida inicial de 120 s (`local/runs/20261202-220909-Y18Y96`) verificó la pantalla de carga y terminó por tiempo.

### Primeras corridas con el overlay de Gaby

El usuario observó en dos corridas una escena 3D con audio y unos 2 FPS. Las capturas automáticas de esas corridas corresponden a la carga ilustrada, como `frame-4096.png` de la segunda corrida.

- `local/runs/20261202-221933-SLpwfe/runtime.log:1898`: código 5 a los 172 s.
- `local/runs/20261202-222242-FI4rIC/runtime.log:1854`: código 5 a los 229 s.

Ambas pilas terminan en `+0x23cf683` desde `+0x2215c35` y `+0x2215eca`. El desensamblado de `+0x23cf683` confirma una escritura explícita a la dirección cero. Coincide con el cierre deliberado del watchdog descrito por Mandy y con la pila vista antes en Gaby. La pila del cierre pertenece al watchdog y queda por medir qué espera detuvo el avance. Los avisos de desbordamiento de hilos, compilación en curso y fallback de FSR4 son pistas independientes que todavía no identifican esa espera.

### Espera observada antes del watchdog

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
`EPHEMERAL_PIPELINE_COMPUTE_WAIT=0`, llegó al límite de 330 s (331 s, código 124) sin el cierre del watchdog. En la transición hubo muestras de 1.2 a
24.2 FPS y cientos de draws omitidos por pipelines pendientes. Esto valida
una mitigación en esa corrida. La compilación y la integridad visual siguen
abiertas.

### Causa del bloqueo de rutas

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

La [guía de arranque para Linux](primer-arranque.md#linux-con-wine) tiene el comando de compilación cruzada con xwin y LLVM y la instalación del ejecutable en una sesión.

Los tests del crate `hle` no compilan en Linux (el crate gpu es de Windows). Compilar con `cargo test --release --target x86_64-pc-windows-msvc -p ephemeral-hle --lib --no-run` y ejecutar el `.exe` resultante con `wine <exe> files::`. Esa medición pasó por Wine.

## Antecedente de las texturas de carga

Gaby observó atlas BC7 negros cuando los descriptores apuntaban a la reserva GPU y los datos habían llegado a la reserva CPU. Su backend empareja las ventanas y sube los mips residentes desde la vista CPU cuando falta respaldo GPU. La corrida a color también usó un overlay de tres TTPF preparados. Son dos cambios que deben medirse por separado. [Estado de Gaby](../../Gaby/ESTADO.md) · [Contrato de texturas XMem](../../Gaby/docs/d3d12_vulkan.md#L1562)

El lanzador local de Ephemeral admite este control:

```bash
EPHEMERAL_TTPF_OVERLAY="$HOME/.cache/gaby-live-runs/run25-1080p-1h/overlay" \
  PLAY_TIMEOUT=125s ./local/play.sh
```

El sandbox monta en solo lectura solo los tres TTPF de gráficos y VFX. Se verificaron los bytes de los tres archivos vistos dentro del sandbox y que el TTPF original conserva su tamaño. La entrada 887 conserva su clave y sus 12 KiB virtuales. En el overlay su bloque es en bruto, mientras que el original usa zlib.

Comparar capturas del mismo tramo con el overlay y con el paquete original. Si ambos siguen negros, medir para el atlas BC7 las direcciones CPU y GPU, el estado de residencia y el origen de los bytes que alimentan la subida. Ephemeral ya tiene un mapeador para `CopyPageMappingsBatchX`, pero la ruta revisada no muestra el emparejamiento de reservas que Gaby aplica. Los avisos de alineación de 4 KiB tampoco establecen por sí solos un fallo de creación: el pool de texturas de Ephemeral ya reintenta esa consulta con la alineación por defecto.

## Rutas para retomar el trabajo

| Ruta                                                 | Qué buscar                                                                      |
| ---------------------------------------------------- | ------------------------------------------------------------------------------- |
| [src/boot.rs](../src/boot.rs)                        | Perfil Series S, montajes `G:` y `T:`, sesión de guardado y arranque del título |
| [files.rs](../crates/hle/src/modules/files.rs)       | `mount_at`, `translate`, `verbatim`, enumeración y APIs de apertura             |
| [dstorage.rs](../crates/hle/src/modules/dstorage.rs) | `open_file`, `stream_log`, publicación de estados y destinos físicos            |
| [crash.rs](../crates/loader/src/crash.rs)            | Registros, pila y continuación diagnóstica restringida                          |
| [Gaby/runtime/shims](../../Gaby/runtime/shims)       | `file_system.cpp` y `dstorage.cpp`; referencia para rutas, aperturas y texturas |
| `~/Github/refs/`                                     | GTA-67, XCL, jaxe, ReVIctoryRe y VIctory-xmem                                   |
| `/mnt/hdd1tb/SCARLET`                                | Paquete local de prueba, fuera de Git                                           |
| `local/amd-ge-live`                                  | Sesión actual: `Ephemeral.exe`, prefijo Wine, DLL x64, caché y datos privados   |

## Registros históricos

| Evidencia local                                     | Resultado                                                                                      |
| --------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| `local/runs/20261202-220719-kfWWZQ/runtime.log:103` | Primera traza de `G:\.\data\ttdb\graphics\ttdb_graphics.ttpf` con la ruta del host mal formada |
| `local/runs/20261202-220909-Y18Y96/`                | Tras la corrección: 120 s sin excepción, pantalla de carga en `frames/frame-512.png`           |
| `local/runs/20261202-185159-0fegiB/runtime.log:536` | Con `EPHEMERAL_SKIP_INT3=1`, el resultado nulo seguía siendo fatal (antes de la corrección)    |

Mantener binarios, guardados, capturas, catálogos y logs fuera de Git. Respetar los requisitos de integridad del ejecutable.
