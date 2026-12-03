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

Compila primero el mismo `Ephemeral.exe` en Windows y cópialo a Linux, o usa el [comando de compilación cruzada](relevo-carga.md#compilar-para-windows-desde-linux). Necesitas Wine, Vulkan funcional, Bubblewrap y una sesión X11 o Xwayland. Usa una carpeta de sesión propia para guardar el prefijo, el binario y los datos.

```bash
session="$HOME/.local/share/Ephemeral/session"
game="/ruta/al/juego/game_scarlett_master.exe"
mkdir -p "$session"
install -m 755 /ruta/al/Ephemeral.exe "$session/Ephemeral.exe"
export EPHEMERAL_LOG=warn,ephemeral_gpu::host=info
bwrap --die-with-parent --unshare-net --unshare-pid --ro-bind / / \
  --dev /dev --proc /proc --dev-bind /dev/dri /dev/dri \
  --tmpfs /tmp --ro-bind /tmp/.X11-unix /tmp/.X11-unix \
  --bind "$session" /tmp/session --chdir /tmp/session \
  --unsetenv WAYLAND_DISPLAY --setenv WINEPREFIX /tmp/session/wine \
  --setenv EPHEMERAL_CACHE_DIR Z:/tmp/session/cache \
  --setenv EPHEMERAL_DATA_DIR Z:/tmp/session/data \
  wine Ephemeral.exe play "Z:$game" >"$session/runtime.log" 2>&1
```

Si usas VKD3D-Proton, prepara sus DLL en el prefijo y configura las sustituciones de Wine según esa instalación. Las solicitudes BCPack requieren una tabla local compatible y `EPHEMERAL_BCPACK_TABLES` apuntando a ella. Ephemeral no distribuye esa tabla ni los datos del juego. Los catálogos preparados y el perfil importado descritos en el relevo fueron insumos opcionales de aquella prueba. La ruta anterior arranca con los archivos originales y un perfil nuevo.

## Pipelines y RDNA1

La traducción y la caché se realizan en Ephemeral. Conserva la caché entre pruebas. Los trabajos solicitados por el cuadro actual o el anterior tienen prioridad sobre los trabajos pendientes de escenas que ya pasaron. `EPHEMERAL_PIPELINE_NOW_FIRST=0` restaura el orden por llegada.

Para diagnosticar cierres por esperas de compilación se probó `EPHEMERAL_PIPELINE_COMPUTE_WAIT=0`. Los despachos que todavía no tienen pipeline pueden omitirse. Usa `EPHEMERAL_STACKS=130,155,180` para guardar pilas en el registro y la categoría `ephemeral_gpu::pipeline::make=info` para observar la cola. Si D3D12 no anuncia mesh shaders, Ephemeral traduce los mesh shaders de triángulos a compute y dibuja la salida con un vertex shader generado. La ruta aplica a `DispatchMesh` y a argumentos indirectos. Cubre salidas por vértice. Los shaders de amplificación y las salidas específicas por primitiva quedan fuera de esta ruta.
