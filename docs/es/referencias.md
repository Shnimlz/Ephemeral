# Referencias de código

Las referencias de código de Ephemeral son VIctory-xmem, victory-low-end y victory-rx580. victory-rx580 es la referencia para compatibilidad sin mesh shaders nativos. Gaby sigue aportando el catálogo WoW64 y evidencia local de las corridas. Las notas de Gaby se usan para verificar hipótesis y resultados.

| Fuente | Revisión | Código incorporado |
| --- | --- | --- |
| VIctory-xmem, copia local en `~/Github/refs/VIctory-xmem` | `241c79e303e197dc0184323fbf0cd8dc82a3eb6e` | Cálculo de `layout` de `crates/victory-hle/src/modules/xmem.rs`. Conserva la codificación de alineación y la detección de desbordamiento bajo `xmem_layout`. Despacho nombre/ordinal y búsqueda restringida a System32 de `crates/victory-hle/src/host.rs`, con una caché local al diagnóstico y liberación de cada referencia cargada. |
| [victory-low-end](https://github.com/caiocpl/victory-low-end) | `738b5f9cc39e2fb17dcf92494efc1ef430f03ba3` | Regla de `card_bytes` de `crates/victory-gpu/src/shadow.rs`. En `copy_capacity`, el llamador decide la política y un tamaño que no contiene los datos produce error. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `ef7507c0ca2a18300cad3386d7b6c605e6863c93` | Dispersión de turnos de hashing para texturas vigiladas (`turn_bucket` / `tex_turn_spread`) en `crates/victory-gpu/src/texture.rs`, adaptada a `crates/gpu/src/texture.rs` con `EPHEMERAL_TEX_TURN_SPREAD`. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `e95a569f6c000d419bdb9824be1f1f43d1588648` | Palabras de formato para vistas tipadas de 16 bits en tablas (`table_slot_words` en `lower.rs`, `slot_word` / `table_word` en `descriptor/host.rs`; origen `VIctory-Drumroll` `9577fe7` + `1a41ae0`), portadas solo a `crates/shader-exp` + `crates/gpu/src/descriptor/host.rs` bajo `EPHEMERAL_SHADER_EXPERIMENTAL=1`. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `27342e9d2a6c15b3b67c615aa28876ea08becd4e` | Reemplazo opt-in de shaders compilados (`shader_replace.rs` + `pipeline/host.rs`; origen `larp` / `larp-gtx-edition`) detrás de `EPHEMERAL_SHADER_REPLACE=1` (apagado por defecto) y `EPHEMERAL_SHADER_REPLACE_ANY_WAVE=1` / `RADV_DEBUG=wave64`. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `4209798270b5525a00cccdd7ab7b33767864ea13` | `pure_directory` (`bitcode.rs`, `bitcode/opt.rs`, `lower.rs`, `mod.rs`) portado a `crates/shader-exp` bajo `EPHEMERAL_SHADER_EXPERIMENTAL=1` (`EPHEMERAL_PURE_DIRECTORY=0` para desactivar). |
| [larp-amd](https://github.com/iceboerg00/larp-amd) | `c7d9aa1640d7f0ac264919f18aa59187740f61d1` | Retiro atómico del recurso guardado en `self.kept` bajo el lock de `self.next` antes de liberar slots dinámicos (`give_back` en `crates/gpu/src/descriptor/host.rs`, PR #726). |
| [larp](https://github.com/gamingwithhomie/larp) | `9b3d8db98e5dfaf9c646808f9e05158765c2f9dc` | Redondeo al recíproco más cercano para `v_rcp_f32` cuando alimenta una operación de redondeo (`rcp_quantized` / `rcp_rounded` en `crates/shader-exp/src/emit/lower.rs`, PR #3251), activo bajo `EPHEMERAL_SHADER_EXPERIMENTAL=1`. |
| [larp](https://github.com/gamingwithhomie/larp) | `origin/zeref/feat-crowd-traffic-draw-sliders` (`0debf8369332ace48d219093925bf92dfdb1bc3c`) | Infraestructura `detour.rs` y escalado en vivo de densidad de peatones y tráfico (`EPHEMERAL_CROWD_SCALE`, `EPHEMERAL_TRAFFIC_SCALE` en `crates/loader/src/hooks.rs` para Series X 1.0.2.1 `b99f876b74d4a77f`). |
| [LMScenova-Larp](https://github.com/mateuspserra/LMScenova-Larp) | `v1.2.0` (`larp-rx580.patch` en `codigo/`) | Limpieza cromática de *probes* en `ambient.rs` (`EPHEMERAL_AMBIENT_CHROMA_SCRUB`: elimina picos verde ácido/cian eléctrico y acota mezcla de canales a `0.6x..1.6x` de `found` contra chuvisco colorido). |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `84b3f22a89535d6eab09f2cdc632f886029e07a2` | *Mesh as vertex shader* (`EPHEMERAL_MESH_VS`, activo por defecto bajo `EPHEMERAL_SHADER_EXPERIMENTAL=1`): los shaders mesh sin LDS/barreras/ops entre lanes/almacenes se bajan como VS directo (`crates/shader-exp`) y su pase compute solo escribe índices y el `gid` de cada grupo (`4` bytes/grupo). |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `533901a4adc77b69e80072069e4e6e82f380f445` | `Pending::culls()` (espera completa en culling/HiZ/ResetCount) y `EPHEMERAL_LASTING_LIVE_WAIT_MS` (por defecto `50` ms para pases de pantalla nuevos en el mundo tras `WARMUP_FRAMES`) en `crates/gpu/src/pipeline/make.rs`. |

Las tres fuentes declaran GPL-3.0-or-later. Ephemeral distribuye el código derivado bajo esa licencia y conserva el texto en `LICENSE`. Conserva los avisos de cada archivo y registra aquí la revisión, la ruta y los cambios en cada port.

El umbral de 65,280 bytes de victory-low-end procede de una medición en una RX 7600. `--trim-64k` permite examinar esa regla en la CLI. El valor por defecto conserva el tamaño completo y el diagnóstico no crea un búfer GPU.

En rutas por fotograma o por lote, comprueba cuánto trabajo añade cada port. Configura las decisiones por adaptador fuera del bucle. Mide tiempo de CPU, bytes copiados y contención con la misma carga antes de activar una optimización.

## Integración de arranque

Se incorporaron los crates Rust GPL de victory-low-end de la revisión indicada arriba. `src/boot.rs` adapta el flujo de `apps/victory/src/run.rs` al comando `Ephemeral play`. Ephemeral arranca el juego dentro de su propio proceso. Las carpetas locales usan nombres cortos, como `crates/loader` y `crates/gpu`. Los paquetes Cargo y los destinos de registro usan el prefijo `ephemeral`. No se incorporaron lanzadores, ejecutables ni la tabla binaria BCPack. Se mantienen los requisitos de integridad de la imagen; la preparación rechaza imágenes con `FORCE_INTEGRITY`.

Prueba inicial en la RX 5500M con Wine y VKD3D-Proton: el título mostró el aviso «Finish Setup?» y la opción A para continuar. El proceso terminó después con una excepción `0x80000003` del título. La captura y el registro se mantienen fuera del repositorio.

En la repetición con entrada de prueba, el título mostró las pantallas de navegación y brillo. Una corrida con traza de DirectStorage registró 17,869 solicitudes terminadas con resultado 0. En las repeticiones, el título disparó el mismo breakpoint antes de una carga posterior comprobable. Que las solicitudes registradas terminaran bien no identifica de por sí la causa del breakpoint.

GTA-67, revisión `37d07b8`, usa la mitad de los procesadores lógicos para compilar pipelines (entre 2 y 8) en `crates/victory-gpu/src/pipeline/make.rs`. Ephemeral adopta ese límite y conserva la reserva de pila de sus hilos. La revisión también incorpora un límite configurable de listas inactivas en `crates/victory-gpu/src/list.rs`. En Ephemeral se prueba con `EPHEMERAL_IDLE_LISTS=32`. El valor predeterminado sigue siendo 512.

La ruta RDNA1 de GTA-67 en `37d07b8` combina `mesh_as_compute` en el traductor, un vértice generado y el consumo del resultado en `crates/victory-gpu/src/draw.rs`. La revisión local de victory-low-end `738b5f9` mantiene el rechazo de mesh si el adaptador carece de soporte. Activar la prioridad de pipelines de la escena actual mejora el orden de la cola, pero no añade soporte de mesh.

## Mesh por compute en RDNA1

Se adaptó la ruta de GTA-67 `37d07b8` para adaptadores sin mesh nativo. La referencia implementa la bajada en `crates/victory-shader/src/emit/lower.rs` y `mesh_vs.rs`; los pipelines y la ejecución están en `crates/victory-gpu/src/pipeline/host.rs`, `draw.rs` e `indirect.rs`. Ephemeral conserva los dos UAV de vértices e índices y asigna sus buffers por lista. El conversor GPU consume los argumentos indirectos y respeta el buffer de conteo y la capacidad de los buffers auxiliares.

La prueba sintética traduce un mesh de triángulo y verifica por readback los 256 píxeles del render target bajo Wine y VKD3D-Proton en la Radeon RX 5500M. La integración cubre geometría triangular con atributos por vértice. Otra prueba en la RX 5500M comprueba que el conversor indirecto recorta los grupos a la capacidad y deja sin trabajo los registros fuera del conteo. Falta medir el rendimiento con los pipelines del título y verificar las variantes que requieren etapas de amplificación o atributos por primitiva.

### Capacidad del fallback mesh indirecto

victory-rx580 `82b4aad2f73ad5419f9237920858aa8eb17f6e8d` usa 32 MiB cuando se reutiliza una sola ranura, en `crates/victory-gpu/src/host.rs::mesh_slot_bytes`. Sus notas atribuyen a ese tamaño la recuperación de modelos que desaparecían en una sesión de Windows 10 con una RX 580. El cambio se introdujo en `bfe525a7f6e1760b351dfcc1d3599da755c1f316`. [Mediciones del fork](https://github.com/bymsec/victory-rx580/blob/82b4aad2f73ad5419f9237920858aa8eb17f6e8d/rx580/NOTES.md)

Ephemeral adapta la ranura de la referencia como un búfer de 32 MiB por dispositivo, compartido por las listas que ejecutan en su cola gráfica. Las barreras UAV entre cada despacho y dibujo, y antes del siguiente uso, ordenan la reutilización. Los argumentos indirectos siguen en su reserva por lista. `mesh_groups_in_slot` calcula cuántos grupos caben según el layout del shader y reserva hasta 255 bytes para alinear los índices. El despacho directo divide los grupos que exceden la capacidad y conserva sus identificadores. La ruta indirecta admite los lotes que se le configuren. `EPHEMERAL_MESH_SHARED=0` conserva el control histórico con 1 MiB de vértices y 256 KiB de índices por lista. Las opciones de diagnóstico 4× y 32 MiB por lista siguen disponibles para la ruta indirecta.

La prueba sintética de capacidad pasó en el binario de Windows x64 bajo Wine. Comprueba que una salida representativa admite 1.248 grupos en un solo despacho y que los dos rangos caben después de alinear los índices. La prueba del conversor indirecto también pasó con Wine 11.23 y VKD3D-Proton `020fc9441762f67+` en la máquina con RX 5500M.

### Índices BC7 de BCPack

victory-rx580 `d0a965d4ad816d3f1e8589964158bd448d22b963`, en `crates/victory-formats/src/bcpack.rs::Tables::parse`, lee como primer índice la palabra inmediatamente posterior a los anchos. Ephemeral lee las 32 palabras de esa forma y conserva la extensión de cada entrada. La prueba sintética cubre los dos conjuntos de índices y confirma que el lector queda en la entrada siguiente. Falta medir el efecto visual con los paquetes del juego.

## Tabla de páginas del terreno

SlaktarnVI `1afad58b7a196650ba34b471adc0b8318b08e8d9` materializa texturas pequeñas con UAV al registrar sus vistas en `crates/victory-gpu/src/descriptor.rs::wait_for` y `crates/victory-gpu/src/resource.rs::made_with_view`. Ephemeral adapta el comportamiento en `descriptor.rs::wait_for` y limita el tamaño a 1 MiB según la huella calculada del recurso. La tabla R16_UINT de 256 × 256 con seis niveles entra en el límite. Los render targets, las texturas de profundidad y las vistas de solo lectura conservan su ruta anterior. Las vistas que esperaban publican el respaldo antes de una entrega mediante `make_waiting`.

La corrida `20261205-030355-8SpeHl` creó el PSO de `CS_UpdateIndirection`, pero sus capturas 3D no registraron un despacho con ese hash. La prueba sintética cubre la selección de recursos. Falta verificar que el terreno reciba la tabla actualizada en una corrida nueva.

## Presupuesto de memoria gráfica

victory-rx580 `82b4aad2f73ad5419f9237920858aa8eb17f6e8d` aporta la reserva del pool durante la carga y el desbordamiento de texturas a memoria compartida. El commit `c021304dca4c848fd898fb3d6fa3dee19fc0e5ce` define el margen y el límite de copias en `crates/victory-gpu/src/resource.rs::dedicated_pool_cap_bytes` y `crates/victory-gpu/src/shadow.rs::card_room_for`. La creación L0 está en `crates/victory-gpu/src/resource.rs::host_texture_as`.

Ephemeral aplica un margen de 300 MiB en adaptadores discretos con un presupuesto local de hasta 10 GiB. Durante la carga cuenta los bloques completos del pool, las reservas pendientes de render targets y búferes, y deja hasta 2.780 MiB para asignaciones ajenas al pool. Al cruzar el límite, las texturas nuevas que rellena el título pueden ir al heap GPU compartido L0. Esa ruta usa como máximo el menor de 4 GiB y el 82 % del presupuesto compartido. También deja al menos 2 GiB de RAM física disponible según la medición del host. Las texturas que esperan memoria pueden reintentarse. Los render targets, profundidad y UAV conservan su ruta de asignación. `EPHEMERAL_VRAM_MARGIN_MB=0` permite repetir el control con la política anterior.

Las pruebas de presupuesto y asignación L0 pasaron en el binario de pruebas Windows x64 bajo Wine 11.23 y VKD3D-Proton `020fc9441762f67+` en la RX 5500M. Los límites deciden la admisión de nuevas texturas y copias. El consumo total y la estabilidad del compositor siguen pendientes de comparar en la escena del título.

## Fuentes de bakes y empaquetado de texturas

VIctory-xmem `8bf487840d4758a23df7ae47506a439d049e1dba` incluye dos cambios adaptados a Ephemeral. `a2c8b12`, en `crates/victory-gpu/src/draw.rs`, prepara los candidatos de una decoración en la lista del bake. Con `EPHEMERAL_BAKE_SOURCES_ONLY=1`, Ephemeral omite el pase general si encontró candidatos, cada uno quedó preparado y sus vistas se publicaron. Conserva el pase general cuando faltan candidatos, páginas o vistas. La detección de candidatos es heurística, por lo que se usa como control optativo.

`51704b2`, en `crates/victory-gpu/src/pool.rs`, pide a D3D12 la huella y alineación compactas que admite para cada textura. Ephemeral consulta la capacidad del dispositivo, usa la misma descripción para calcular y colocar el recurso y conserva el intento de 4 KiB y la alineación predeterminada si el modo compacto no se admite. Falta medir el ahorro real en la RX 5500M y comprobar el efecto visual del control de bakes.

## Preparación de texturas y ventanas BAR

ReVictory-RDNA3 `1161a90f45c9beb2ec6fd85e01fe00bf55210741` incorpora la comprobación de staging de `9c332a1` en `crates/victory-gpu/src/texture.rs`. Ephemeral adapta el contrato a `upload_from`: antes de grabar la primera copia intenta preparar el staging y difiere la lectura si aún carece de datos preparados. Una lectura parcial descartada conserva el hash de la última imagen preparada. El tiempo de la primera preparación y el efecto sobre la escena quedan por medir.

Ephemeral también limita las ventanas BAR opcionales de `shadow.rs::window_mapped_for` a su umbral existente y al margen local de la política de VRAM, usando el menor de ambos. La referencia aplica este principio en `shadow.rs::window_mapped_share` en la revisión indicada. Las ventanas BAR siguen sujetas a la configuración existente de Ephemeral. Las optimizaciones de shaders orientadas a RDNA 3 y las de decodificación BC7 quedan fuera de este cambio.

## Recuperación de los hilos de pipelines

VIctory-xmem `241c79e` documenta unos 44 FPS a 1080p en Linux con Wine 11.22 y una RX 9070 XT, en perfil Series X y con RT apagado. Esa medición usa RADV parcheado, cambios en Wine y VKD3D-Proton y precalentamiento de pipelines. El resultado no se ha reproducido en Ephemeral ni corresponde a la RX 5500M.

En `crates/victory-gpu/src/pipeline/make.rs`, VIctory-xmem saca del estado pendiente el PSO cuyo compilador falla y reemplaza el hilo. Ephemeral adapta esa recuperación observando los handles de hilos de Windows. Si un hilo termina durante la compilación, publica el fallo de ese PSO, despierta a los consumidores y lanza un reemplazo con el mismo rol. El registro incluye la clave y los shaders que estaban activos. Se conservan el backend, los controladores del sistema y el watchdog del juego. La recuperación cubre hilos terminados. Una llamada al driver que sigue viva y bloqueada requiere otro diagnóstico.

La comparación local `run 20261202-235140-rUY9iI` (64 MiB) y `run 20261202-235414-zds7Ad` (`EPHEMERAL_PIPELINE_STACK_MIB=8`) registró los mismos 18 shaders compute fallidos y 18 hilos reemplazados en cada corrida. El valor por defecto sigue en 64 MiB. En `run 20261202-235531-hPL1fZ` los 18 shaders ya habían producido y registrado su DXIL antes de que terminaran los hilos. La caída queda acotada a la etapa posterior de creación del PSO en el host. La recuperación mantiene la cola en marcha y el log conserva cada clave fallida para reproducirla por separado.

## Comparación de compilación en AMD

- **jaxe** (`a60ac13`) reemplaza el hilo bloqueado tras capturar ciertas violaciones de acceso del compilador de AMD. **foxhound** (`95a0f12`) añade un diario opcional que identifica pipelines activos durante la caída de un proceso y puede omitirlos en el arranque siguiente.
- **VIctory-Belobug-AMD** (`f962387`) evita fusionar consultas de tamaño en DXIL. El cambio recuperó 29 pipelines compute en una RX 9070 con el compilador D3D12 de AMD para Windows.
- **ReVIctoryRe** (`281edb0`) y **Darner** (`28ef3dd`) usan un handle separado para consultar el tamaño del búfer en los casos que hacen fallar al compilador de AMD. ReVIctoryRe (`c556472`) también recuperó tres pipelines de RDNA4 leyendo el tamaño de las vistas raw de una tabla del host. Darner documenta opciones para Radeon y una optimización de memoria bajo Proton. Esos cambios no acreditan una corrida completa en la RX 5500M.

En la RX 5500M con Wine y VKD3D-Proton, probamos por separado la regla de Belobug (`20261203-000122-Dm3g7U`) y el handle de Darner para consultas de tamaño de búfer (`20261203-000317-BHe4i6`). Ambas corridas registraron desbordamiento de pila durante la creación de los mismos 18 pipelines compute de la corrida base `20261202-235531-hPL1fZ`. Se retiraron ambos cambios del traductor. Con el traductor restaurado y 128 MiB de pila por hilo (`20261203-000452-K5oHpe`), el conjunto de fallos volvió a ser idéntico. La tabla de tamaños es una hipótesis para casos que realmente consulten el tamaño de una vista raw.

### Verificación de los 18 PSO en la RX 5500M

El registro local de pipelines identifica los 18 como variantes compute de `CS_RTShadowTrace32*` o `CS_RTDistantShadowTrace*`. RAZDA4A-XEN conserva un caso de prueba de control de flujo desviado para una de esas variantes en `crates/victory-shader/src/emit/wave64_tests.rs` (`a62a2c3`). Ephemeral ya tiene esa cobertura. La reproducción aislada del PSO `17829ac71aab4e8d` falló en una llamada recursiva en `d3d12core.dll` de VKD3D-Proton (`30b0eb9bc12dc9f`), con la escritura del prólogo en la página de guarda. Las corridas `20261203-001233-Gty8Zk` con `EPHEMERAL_RT_MISS=1` y `20261203-001330-Weog9H` con `EPHEMERAL_SHADER_OPT=0` reprodujeron los mismos 18 fallos.

El par `d3d12.dll` y `d3d12core.dll` de GE-Proton 11-16 (`020fc9441762f67+`) creó el PSO aislado y los **18/18** en la corrida `20261203-001837-Gq8viE`. La prueba conservó el mismo ejecutable de Ephemeral, Wine, RADV 26.3.1, los pases DXIL habituales y una pila de 64 MiB. Alcanzó el límite de 75 s sin desbordamientos ni reemplazos de hilos. Esto verifica creación de PSO. La ejecución sostenida y la imagen de esos pases requieren una prueba de juego por separado.

Para repetir en este equipo, la sesión preparada vive en el directorio ignorado `local/amd-ge-live`. El lanzador carga de allí el ejecutable y el par de DLL de GE-Proton.

```sh
EPHEMERAL_SESSION="$PWD/local/amd-ge-live" \
EPHEMERAL_TTPF_OVERLAY="$HOME/.cache/gaby-live-runs/run25-1080p-1h/overlay" \
EPHEMERAL_PIPELINE_COMPUTE_WAIT=0 \
PLAY_TIMEOUT=75s ./local/play.sh
```

### Baricéntricas para adaptadores sin soporte nativo

La consulta `D3D12_OPTIONS3.BarycentricsSupported` selecciona la ruta del host. En la ruta emulada, el geometry shader entrega las bases de cada modo de interpolación y copia los atributos originales de las tres esquinas como interpolantes planos. El pixel shader reconstruye las mismas operaciones sobre I/J y los atributos. La ruta cubre triángulos, el rasterizador del fallback mesh y los rectángulos que Ephemeral expande. Un shader que depende de este enlace requiere que el pipeline lleve el geometry shader. La ruta de compatibilidad exporta dos componentes por modo (I y J). Antes de generar la firma de entrada de píxel se descartan los interpolantes genéricos sin lecturas y se recorta el ancho de los que solo leen las primeras columnas. Se preservan las ubicaciones y los modos de interpolación del enlace, incluidas las declaraciones a frecuencia de muestra.

Contrato local en `~/xbox/tools/tools-console/shadercompiler/dxc-xbox-intrinsics.md` (interpolación manual y lectura de las esquinas) y `~/xbox/gc/reference/graphics/d3d12/structs/d3d12_feature_data_d3d12_options3_public.md` (capacidad del adaptador). Se adaptaron los pesos y las copias planas de RAZDA4A-XEN `bc4fa38` y `a62a2c3`, en `crates/victory-shader/src/emit/{lower,rect,bary_gs}.rs`. La ruta de pesos proviene a su vez de Ajamix/victory-rdna1 `f511bead4219`. El código integrado conserva la licencia GPL-3.0-or-later.

La corrida expuso 34 shaders con demasiadas copias de esquinas para la firma de 32 registros. La revisión `c32e4af` de RAZDA4A-XEN, en `crates/victory-shader/src/io.rs`, evita propagar mitades de interpolación que una escritura completa reemplaza bajo el mismo EXEC. Las lecturas reales y los cambios de EXEC conservan el valor previo. Ephemeral empaqueta los componentes planos que se leen y, al agotar los registros, elimina las entradas genéricas que el código ya no usa antes de volver a asignar los registros. La repetición offline del traductor aceptó los 34 shaders capturados.

La prueba sintética lee el resultado de cada píxel de un triángulo y de un rectángulo expandido. En la RX 5500M, Wine y VKD3D-Proton ejecutaron ambos casos mediante el geometry shader. En la corrida `local/runs/20261203-110848-jh0N5K`, Ephemeral creó 218 pipelines con el fallback, entre ellos el par mesh/pixel que antes se rechazaba. El arranque llegó a 28–30 FPS y 8–10 dibujos por fotograma antes de que el vigilante térmico detuviera la prueba a los 66 s con la CPU a 85 °C.

La verificación final reprodujo en la misma RX 5500M un pipeline capturado por cada uno de los 34 shaders que agotaban la firma, más el par mesh/pixel original. La GPU aceptó los 35 pipelines. El geometry shader conserva las filas y columnas del pixel shader en su firma de salida. VKD3D-Proton comprueba esas ubicaciones incluso cuando los nombres coinciden.

### Direcciones de vistas elegidas por índice

La corrida `local/runs/20261203-112637-XRzG64` llegó al límite de 300 s y mostró cuatro rechazos compute que remontan a la lectura de un descriptor como dato. En los ejemplos capturados, el código carga un descriptor de cuatro dwords, enmascara la parte alta y desplaza la dirección ocho bits. El shader debe recuperar los dos dwords de la dirección del título a partir del índice de la vista, con cero para una entrada nula y sin inventar valores para los campos restantes.

Se adapta el almacenamiento junto a las zancadas de VIctory-xmem `842767a` en `crates/victory-gpu/src/descriptor/host.rs` y `crates/victory-shader/src/emit/lower.rs`. La comprobación del patrón de acceso viene de Darner `8a7ff4c`, `crates/darner-shader/src/emit/descriptor_data.rs`. El código integrado conserva GPL-3.0-or-later.

En la RX 5500M con Wine y VKD3D-Proton se crearon los cuatro pipelines compute afectados y los 35 pipelines del control de baricéntricas. La prueba sintética comprueba la entrada alineada, un acceso que empieza dentro de un descriptor y un uso de los bits por encima de la dirección.

La corrida `local/runs/20261203-113947-BhPZaB` usó la base `65a41c1` con estos cambios locales y tres workers de compilación. Creó los cuatro pipelines en vivo. Al comenzar la escena 3D registró 6,7–7,5 FPS y 1.844–2.007 dibujos por fotograma. Terminó por el límite de 155 s con máximas de 83,875 °C en CPU y 43 °C en GPU. Persistieron las omisiones por pipelines en compilación y el aviso de escrituras perdidas en texturas UAV.

### Pipelines nativos y operaciones escalares

VIctory-xmem `241c79e`, en `crates/victory-gpu/src/{device,root,pipeline}.rs` y `crates/victory-shader/src/native.rs`, aporta el contrato de `0x218`. Ephemeral lo reconstruye como `ACCC/FSPX` bajo `EPHEMERAL_NATIVE_COMPUTE=1`, consulta las firmas de raíz registradas y comparte la traducción con el caché de pipelines. `crates/victory-shader/src/emit/lower.rs` aporta la reconstrucción de operaciones escalares clasificadas como máscaras. Ephemeral reintenta ese camino después del error de lectura, únicamente en compute. El formato `0x1c8` y la cobertura de sus shaders primitivos siguen pendientes.
