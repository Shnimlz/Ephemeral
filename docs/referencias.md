# Referencias de código

Las dos fuentes autorizadas para portar código a Ephemeral son VIctory-xmem y victory-low-end. Gaby sigue aportando el catálogo WoW64 y evidencia local de las corridas. Las notas de Gaby se usan para verificar hipótesis y resultados.

| Fuente | Revisión | Código incorporado |
| --- | --- | --- |
| VIctory-xmem, copia local en `~/Github/refs/VIctory-xmem` | `241c79e303e197dc0184323fbf0cd8dc82a3eb6e` | Cálculo de `layout` de `crates/victory-hle/src/modules/xmem.rs`. Conserva la codificación de alineación y la detección de desbordamiento bajo `xmem_layout`. Despacho nombre/ordinal y búsqueda restringida a System32 de `crates/victory-hle/src/host.rs`, con una caché local al diagnóstico y liberación de cada referencia cargada. |
| [victory-low-end](https://github.com/caiocpl/victory-low-end) | `738b5f9cc39e2fb17dcf92494efc1ef430f03ba3` | Regla de `card_bytes` de `crates/victory-gpu/src/shadow.rs`. En `copy_capacity`, el llamador decide la política y un tamaño que no contiene los datos produce error. |

Ambas fuentes declaran GPL-3.0-or-later. Ephemeral distribuye el código derivado bajo esa licencia y conserva el texto en `LICENSE`. Conserva los avisos de cada archivo y registra aquí la revisión, la ruta y los cambios en cada port.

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
