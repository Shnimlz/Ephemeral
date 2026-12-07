# Primer arranque de Ephemeral

El código de arranque, los shims y el traductor DXIL están en este repositorio. El comando `play` lee el ejecutable del título desde la carpeta que le pases. Conserva allí los archivos adyacentes del título. La caché de shaders se llena durante el arranque y se reutiliza en las siguientes corridas.

## Windows x64

Instala Rust estable con el destino MSVC, Visual Studio Build Tools con el compilador C++ y el SDK de Windows. Usa una GPU y un controlador con D3D12. Ejecuta en un entorno sin red y desde la raíz de Ephemeral.

```powershell
cargo +stable build --release --locked -p ephemeral
.\target\release\Ephemeral.exe backend copy-test
$env:EPHEMERAL_LOG = 'warn,ephemeral_gpu::host=info'
.\target\release\Ephemeral.exe play 'D:\MiJuego\game_scarlett_master.exe' 2>&1 |
    Tee-Object -FilePath "$env:TEMP\ephemeral-runtime.log"
```

## Linux con Wine

Usa Bash, un procesador x64 con AVX2, Wine, Vulkan funcional, Bubblewrap y X11 o Xwayland. Puedes compilar en Windows y copiar `Ephemeral.exe`, o compilar en Linux con Rust estable, LLVM (`clang-cl`, `lld-link`, `llvm-lib`) y un SDK Windows preparado con xwin.

```bash
rustup target add --toolchain stable x86_64-pc-windows-msvc
sdk="$HOME/.local/share/xwin-sdk"
xwin splat --use-winsysroot-style --output "$sdk"
env CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link \
  CC_x86_64_pc_windows_msvc=clang-cl AR_x86_64_pc_windows_msvc=llvm-lib \
  CFLAGS_x86_64_pc_windows_msvc="/winsysroot:$sdk" \
  RUSTFLAGS="-Clink-arg=/winsysroot:$sdk" \
  cargo +stable build --release --locked --target x86_64-pc-windows-msvc -p ephemeral
```

### Preparar la sesión

La corrida de referencia usó Wine **11.22**, RADV **26.3.1**, una **RX 5500M** y el par x64 `d3d12.dll` y `d3d12core.dll` de **GE-Proton 11-16**. VKD3D-Proton registra la revisión `020fc9441762f67+`. La sesión también tenía `dxgi.dll` de DXVK `v3.1.1-240-g9e57fa0b2c5b495` y un `d3dcompiler_47.dll` local. El proceso se ejecutó con el Wine del sistema.

```bash
session="$HOME/.local/share/Ephemeral/session"
ge="$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton11-16"
game="/ruta/al/juego/game_scarlett_master.exe"
mkdir -p "$session"/{wine,data,cache}
install -m 755 target/x86_64-pc-windows-msvc/release/Ephemeral.exe "$session/"
install -m 644 "$ge/files/lib/wine/vkd3d-proton/x86_64-windows/"{d3d12,d3d12core}.dll "$session/"
```

Para igualar la sesión de referencia, coloca también las DLL x64 de DXVK y del compilador ya disponibles en tu instalación junto a `Ephemeral.exe`. El lanzador de abajo permite que Wine use sus DLL integradas para esos dos componentes si no hay copia local. Registra cualquier diferencia al comparar resultados. Conserva `cache/` entre corridas y usa `data/` para tus propios ajustes y partidas.

### Correr desde un clon limpio

Ejecuta el siguiente bloque en el mismo Bash. Para el control inicial deja `overlay` y `tables` vacíos. Si tienes un overlay preparado a partir de tus archivos locales, pon su directorio en `overlay`. Si dispones de las tablas BCPack compatibles, pon la ruta al archivo en `tables`.

```bash
set -e
game=$(realpath -- "$game")
test -f "$game"
session=$(realpath -- "$session")
title_dir=$(dirname -- "$game")
case "$session/" in "$title_dir/"*) exit 2 ;; esac
case "$title_dir/" in "$session/"*) exit 2 ;; esac

overlay=""
tables=""
run=$(mktemp -d "$session/run.XXXXXX")
mkdir "$run/frames"
args=(
  --die-with-parent --unshare-net --unshare-pid --ro-bind / /
  --dev /dev --proc /proc --dev-bind /dev/dri /dev/dri
  --tmpfs /tmp --ro-bind /tmp/.X11-unix /tmp/.X11-unix
  --bind "$session" /tmp/session --bind "$run" /tmp/output --chdir /tmp/session
  --unsetenv WAYLAND_DISPLAY
  --unsetenv EPHEMERAL_KEYS --unsetenv EPHEMERAL_KEYS_FILE
  --unsetenv EPHEMERAL_BCPACK_TABLES
  --setenv WINEPREFIX /tmp/session/wine --setenv WINEDEBUG -all
  --setenv WINEDLLOVERRIDES 'd3d12,d3d12core,dxgi,d3dcompiler_47=n,b'
  --setenv EPHEMERAL_CACHE_DIR Z:/tmp/session/cache
  --setenv EPHEMERAL_DATA_DIR Z:/tmp/session/data
  --setenv EPHEMERAL_DISPLAY_MODE 1280x720
  --setenv EPHEMERAL_FPS 1 --setenv EPHEMERAL_UNLIMITED_FPS 0
  --setenv EPHEMERAL_PIPELINE_COMPUTE_WAIT 0
  --setenv EPHEMERAL_LOG warn,ephemeral_gpu::host=info,ephemeral_gpu::capture=info
  --setenv EPHEMERAL_CAPTURE Z:/tmp/output/frames
)
if [[ -r ${XAUTHORITY:-} ]]; then
  args+=(--ro-bind "$XAUTHORITY" /tmp/ephemeral-xauth --setenv XAUTHORITY /tmp/ephemeral-xauth)
fi
if [[ -c /dev/ntsync ]]; then
  args+=(--dev-bind /dev/ntsync /dev/ntsync)
fi
for device in /dev/input/event* /dev/input/js*; do
  [[ -c "$device" && -r "$device" ]] || continue
  if udevadm info --query=property --name="$device" 2>/dev/null |
      rg -qx 'ID_INPUT_JOYSTICK=1'; then
    args+=(--dev-bind "$device" "$device")
  fi
done
if [[ -n "$overlay" ]]; then
  for path in data/ttdb/graphics/ttdb_graphics.ttpf data/ttdb/vfx/ttdb_vfx.ttpf \
      pack/story000/data/ttdb/vfx/ttdb_vfx.ttpf; do
    test -f "$overlay/$path" && test -f "$title_dir/$path" || exit 2
    args+=(--ro-bind "$overlay/$path" "$title_dir/$path")
  done
fi
if [[ -n "$tables" ]]; then
  args+=(--ro-bind "$(realpath -- "$tables")" /tmp/bcpack.bin
    --setenv EPHEMERAL_BCPACK_TABLES Z:/tmp/bcpack.bin)
fi

if [[ ! -f "$session/wine/system.reg" ]]; then
  bwrap "${args[@]}" wineboot --init
fi
bwrap "${args[@]}" wine Ephemeral.exe backend copy-test
printf 'Registro de la corrida: %s\n' "$run/runtime.log"
rc=0
bwrap "${args[@]}" timeout -k 5s 5m wine Ephemeral.exe play "Z:$game" \
  >"$run/runtime.log" 2>&1 || rc=$?
printf 'rc=%s\n' "$rc" | tee "$run/status.log"
```

El comando manual limita el tiempo de ejecución. Para vigilar temperaturas usa la herramienta de tu equipo. Los auxiliares `local/play.sh` y `local/thermal-rerun.py` pertenecen a la sesión de desarrollo y Git los ignora. El comando `Ephemeral.exe play` es el mismo que invocan esos auxiliares.

La sonda debe imprimir `Cola D3D12: 4096 bytes copiados y comprobados.` Para seguir el juego desde otra terminal, pasa la ruta que imprime el lanzador a `tail -F`.

### Comparar con la escena 3D

La prueba de referencia usó el overlay de los tres TTPF del bloque anterior. El [relevo describe el contenido del overlay](relevo-carga.md#antecedente-de-las-texturas-de-carga). Un clon limpio puede ejecutar la sonda y hacer una prueba con el paquete base. La llegada al mismo punto con archivos originales y un perfil nuevo sigue por verificar. Ephemeral traduce sus shaders a DXIL durante la ejecución y conserva su caché. El catálogo SPIR-V de Gaby se utiliza solo con los comandos de inspección `catalog`. Ephemeral no incluye los archivos del juego, las tablas BCPack ni el overlay.

En la RX 5500M, `host pixel barycentrics native=false` indica que el adaptador seleccionó el fallback. En una corrida de 155 s, la transición 3D registró **6,7–7,5 FPS** y **1.844–2.007 dibujos por fotograma**. Los 30 FPS habituales corresponden al arranque. Para documentar una reproducción, guarda el registro, la temperatura, el adaptador, la versión de VKD3D, la revisión de Ephemeral y una captura que confirme la fase. Conserva estos archivos fuera de Git.

| Qué aparece | Cómo interpretarlo |
| --- | --- |
| `rc=124` | Terminó el tiempo del comando `timeout`. |
| `thermal_limit` en el vigilante local | El vigilante detuvo su sesión al alcanzar uno de sus límites. Consulta su TSV para identificar el sensor. |
| `being made` | Quedan pipelines en compilación. Repite con la misma caché y compara la misma fase. |
| `placed unordered texture view not mirrored` | Se pierden escrituras de esa vista UAV. Es uno de los fallos que quedan al dibujar la escena. |

La escena sigue incompleta. Los [resultados técnicos y las referencias](referencias.md#baricéntricas-para-adaptadores-sin-soporte-nativo) describen los pipelines recuperados y qué se comprobó en la GPU.

## Mando de Xbox

Conecta el mando antes de iniciar Ephemeral. En Windows el shim de GameInput lee XInput. En Linux el sandbox debe exponer los dispositivos de mando que detecta udev, como en el comando de arriba. El lanzador local `./local/play.sh` hace ese montaje automáticamente. Si conectas el mando después de arrancar con ese lanzador, reinicia la corrida para incluir los dispositivos en el sandbox.

Para identificar qué botón físico abrió un menú, añade
`ephemeral_hle::modules::gameinput=debug` al filtro `EPHEMERAL_LOG`.
Busca `XInput button change` en `runtime.log`. El botón ☰ registra
`menu=true` y el botón Vista registra `view=true` al pulsarlos.

## Ritmo de cuadros

El lanzador local respeta el intervalo que solicita el juego. `EPHEMERAL_UNLIMITED_FPS=1 ./local/play.sh` libera las esperas de cuadros emuladas. Para activar esa opción con `Ephemeral.exe play`, añade la misma variable al entorno. `EPHEMERAL_FPS=1` muestra el contador en pantalla.

## Pipelines y RDNA1

Cuando hay espacio en VRAM y al menos 1024 texturas elegibles para subir, Ephemeral deja un solo worker para la compilación anticipada. Los pipelines que pide un dibujo o despacho todavía pueden usar los demás workers. La compilación anticipada recupera el paralelismo normal al bajar la cola o agotarse el espacio de VRAM. Las compilaciones que ya entraron al controlador terminan por su cuenta.

La traducción y la caché se realizan en Ephemeral. Conserva la caché entre pruebas. Los trabajos solicitados por el cuadro actual o el anterior tienen prioridad sobre los trabajos pendientes de escenas que ya pasaron. Entre las compilaciones anticipadas, los PSO que el título ya pidió en una corrida anterior se preparan antes que los especulativos, con el límite existente de compilaciones lentas. `EPHEMERAL_PIPELINE_NOW_FIRST=0` ordena los PSO solicitados por llegada.

Para diagnosticar cierres por esperas de compilación se probó `EPHEMERAL_PIPELINE_COMPUTE_WAIT=0`. Los despachos que todavía no tienen pipeline pueden omitirse. Usa `EPHEMERAL_STACKS=130,155,180` para guardar pilas en el registro y la categoría `ephemeral_gpu::pipeline::make=info` para observar la cola. Si D3D12 no anuncia mesh shaders, Ephemeral traduce los mesh shaders de triángulos a compute y dibuja la salida con un vertex shader generado. La ruta aplica a `DispatchMesh` y a argumentos indirectos. Para los indirectos, una sola pasada de GPU lee el conteo, aplica el presupuesto y escribe los comandos de despacho y dibujo. El recorte por capacidad del búfer temporal sigue vigente. Cubre salidas por vértice. Los shaders de amplificación y las salidas específicas por primitiva quedan fuera de esta ruta.
