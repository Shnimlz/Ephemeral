# Relevo de Ephemeral · carga del juego

## Punto de partida · 3 de diciembre de 2026

Ephemeral ya entra en la transición 3D con su propio ejecutable y backend. El usuario vio objetos iluminados y geometría parcial a 5,1 FPS. Falta comprobar una escena completa, con suelo, geometría y materiales visibles. Para preparar una sesión desde cero, sigue el [primer arranque](primer-arranque.md). Para retomar el diagnóstico, usa la última corrida y el recorrido de las vistas UAV de este relevo.

El código actual está en `0536b09`. Las mediciones de abajo se hicieron antes de ese commit, sobre `65a41c1` con los cambios locales de baricéntricas y direcciones de vistas. La máquina de referencia usó RX 5500M, RADV 26.3.1, Wine 11.22 y VKD3D-Proton `020fc9441762f67+` de GE-Proton 11-16, con perfil Series S a 720p y un overlay local de tres TTPF. El par de DLL D3D12 proviene de GE-Proton y el proceso se ejecutó con Wine del sistema.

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

Empieza por el aviso `placed unordered texture view not mirrored (null: writes through it are lost)`. En [descriptor/host.rs](../crates/gpu/src/descriptor/host.rs), `placed_texture` acepta texturas `View::Placed(false, …)` para lectura. En `make`, las texturas colocadas que no pasan por esa ruta ni son buffers se quedan sin una vista del host para las escrituras. En el registro se ven descriptores con dirección cero. Falta establecer cómo se identifica el recurso y qué trabajos consumen esas escrituras. El aviso por sí solo no explica toda la geometría ausente.

Corrida del 3 de diciembre de 2026 a las 12:08 (`local/runs/20261203-120842-3TVphd`, código actual `0536b09`, tres workers, sesión `local/amd-ge-live`): el vigilante la detuvo a los 194 s por temperatura (CPU 89,1 °C, `rc=-15`). Seguía en la ilustración de carga (`frames/frame-4784.png`, 30 FPS, 8–9 dibujos por fotograma) y nunca llegó al tramo 3D. Los pipelines pendientes bajaron de 2.571 a unos 808 «being made» y todos los que se compilaron al final eran compute. Así que lo que frena la transición es la cola de compilación y las paradas térmicas, y hasta entonces no se puede evaluar si faltan texturas o geometría. La caché de pipelines (`local/amd-ge-live/cache/pipelines`) existe, por lo que repetir la corrida con la misma sesión debería arrancar con menos pendientes. Una parada térmica previa fue causada por dos procesos `rg` del IDE que usaban la CPU: cerrar el IDE o esperar a que enfríe antes de lanzar.

Medición del 3 de diciembre sobre `local/runs/20261203-113947-BhPZaB/runtime.log`: el aviso aparece 13 veces y todas con `address=0x0` (palabras 10 y 11 de la vista en cero), así que `texture_at` no tiene dirección para identificar el recurso. Los formatos son BC1 (71), BC5 (83) y BC7 (99), con dimensión UAV 4 y 5 (2D y 2D array). Son vistas de escritura sobre texturas comprimidas, típicas de un paso de compresión por cómputo. D3D12 en PC no admite UAV directos sobre formatos BC, de modo que un arreglo necesitaría una vista de enteros por bloque (`R32G32_UINT` o `R32G32B32A32_UINT`) sobre el mismo recurso. Con tan pocas vistas y sin dirección, esto no explica por sí solo la geometría ausente: primero conviene averiguar qué descriptor las crea con dirección cero.

1. Repite el tramo 3D con la misma sesión y caché. Guarda una captura de esa fase y las muestras de FPS, dibujos por fotograma y comandos omitidos. En el registro, `being made` indica trabajo que sigue esperando compilación. Distingue esas omisiones de las escrituras UAV perdidas.
2. Sigue un solo descriptor desde su creación o copia hasta el despacho que lo escribe y la SRV o copia que lo consume. Registra el slot, el formato, el recurso o rango que lo respalda y el mip o subrecurso. Empieza en `View::Placed`, `placed_texture` y `make` en [descriptor/host.rs](../crates/gpu/src/descriptor/host.rs), y sigue la identidad y residencia en [resource.rs](../crates/gpu/src/resource.rs) y [draw.rs](../crates/gpu/src/draw.rs).
3. Antes de portar una ruta de otra implementación, comprueba con una prueba sintética que una escritura vuelve a observarse en el consumidor correcto. En la prueba de juego compara la misma fase, con y sin el cambio. Para DirectStorage registra por separado lectura, decodificación y disponibilidad en GPU. Para XDXR registra el rango de la asignación y el de su alias antes de escribir.

El otro coste medido en la transición es la preparación de cuadros, especialmente copias y subidas de texturas. La corrida de 155 s todavía omitía despachos indirectos mientras compilaba. Mantén la configuración fija al comparar. La captura parcial, los FPS de arranque y los PSO compilados comprueban avances distintos.

## Reproducir en la máquina de prueba

Desde la raíz, con la sesión existente en `local/amd-ge-live` y el vigilante local disponible:

```bash
EPHEMERAL_PIPELINE_WORKERS=3 PLAY_TIMEOUT=5m python3 local/thermal-rerun.py
```

Para repetir el diagnóstico con trazas de DirectStorage y capturas más frecuentes:

```bash
PLAY_TRACE=1 EPHEMERAL_PIPELINE_WORKERS=3 \
  EPHEMERAL_LOG=warn,ephemeral_gpu::host=info,ephemeral_gpu::pipeline::host=info,ephemeral_gpu::capture=info \
  PLAY_TIMEOUT=5m python3 local/thermal-rerun.py
```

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
