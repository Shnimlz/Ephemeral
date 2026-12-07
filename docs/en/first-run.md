# Ephemeral First Run

The boot code, shims, and DXIL translator live in this repository. The `play` command reads the title executable from the folder you pass to it, keeping adjacent title files in place. The shader cache is populated during boot and reused across subsequent runs.

## Windows x64

Install stable Rust with the MSVC target, Visual Studio Build Tools with the C++ compiler, and the Windows SDK. Use a D3D12-capable GPU and driver. Run in an offline environment from the Ephemeral root:

```powershell
cargo +stable build --release --locked -p ephemeral
.\target\release\Ephemeral.exe backend copy-test
$env:EPHEMERAL_LOG = 'warn,ephemeral_gpu::host=info'
.\target\release\Ephemeral.exe play 'D:\MyGame\game_scarlett_master.exe' 2>&1 |
    Tee-Object -FilePath "$env:TEMP\ephemeral-runtime.log"
```

## Linux with Wine

Requires Bash, an x64 CPU with AVX2, Wine, working Vulkan, Bubblewrap, and X11 or Xwayland. You can compile on Windows and copy `Ephemeral.exe`, or cross-compile on Linux using stable Rust, LLVM (`clang-cl`, `lld-link`, `llvm-lib`), and a Windows SDK prepared with `xwin`:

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

### Preparing the Session

The reference run used Wine **11.22**, RADV **26.3.1**, an **RX 5500M**, and the x64 `d3d12.dll` and `d3d12core.dll` pair from **GE-Proton 11-16** (VKD3D-Proton revision `020fc9441762f67+`). The session also had `dxgi.dll` from DXVK `v3.1.1-240-g9e57fa0b2c5b495` and a local `d3dcompiler_47.dll`. The process ran under system Wine.

```bash
session="$HOME/.local/share/Ephemeral/session"
ge="$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton11-16"
game="/path/to/game/game_scarlett_master.exe"
mkdir -p "$session"/{wine,data,cache}
install -m 755 target/x86_64-pc-windows-msvc/release/Ephemeral.exe "$session/"
install -m 644 "$ge/files/lib/wine/vkd3d-proton/x86_64-windows/"{d3d12,d3d12core}.dll "$session/"
```

To match the reference session, also place the x64 DXVK and compiler DLLs from your installation next to `Ephemeral.exe`. The launcher below lets Wine fall back to its built-in DLLs for those two components if no local copy is present. Record any differences when comparing results. Keep `cache/` across runs and use `data/` for your own settings and saves.

### Running from a Clean Clone

Run the following block in the same Bash shell. For the baseline control, leave `overlay` and `tables` empty. If you have an overlay prepared from your local files, set its directory in `overlay`. If you have compatible BCPack tables, set the file path in `tables`.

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
printf 'Run log: %s\n' "$run/runtime.log"
rc=0
bwrap "${args[@]}" timeout -k 5s 5m wine Ephemeral.exe play "Z:$game" \
  >"$run/runtime.log" 2>&1 || rc=$?
printf 'rc=%s\n' "$rc" | tee "$run/status.log"
```

The manual command limits execution time. Use your system's thermal monitoring tools as needed. The helpers `local/play.sh` and `local/thermal-rerun.py` belong to the development session and are git-ignored; `Ephemeral.exe play` is the same command those helpers invoke.

The probe should print `Cola D3D12: 4096 bytes copiados y comprobados.` (D3D12 queue: 4096 bytes copied and verified). To follow the game log from another terminal, pass the printed log path to `tail -F`.

### Comparing with the 3D Scene

The reference test used the three-TTPF overlay from the block above. The [handoff doc](load-handoff.md) describes the overlay contents. A clean clone can run the probe and test against the base package; reaching the same point with original files and a new profile remains to be verified. Ephemeral translates shaders to DXIL at runtime and keeps its cache. Gaby's SPIR-V catalog is used only with `catalog` inspection commands. Ephemeral does not include game files, BCPack tables, or the overlay.

On the RX 5500M, `host pixel barycentrics native=false` indicates the adapter selected the fallback. In a 155 s run, the 3D transition recorded **6.7–7.5 FPS** and **1,844–2,007 draws/frame**. The usual 30 FPS corresponds to boot/menus. To document a reproduction, save the log, temperatures, adapter, VKD3D version, Ephemeral revision, and a capture confirming the phase, keeping all of these outside Git.

| Output | Interpretation |
| --- | --- |
| `rc=124` | The `timeout` command reached its time limit. |
| `thermal_limit` in local watchdog | The thermal watchdog stopped the session after hitting a limit. Check its TSV to identify the sensor. |
| `being made` | Pipelines are still compiling. Repeat with the same cache and compare the same phase. |
| `placed unordered texture view not mirrored` | Writes to that UAV view are lost; one of the remaining issues when drawing the scene. |

The scene is still incomplete. [Technical results and references](references.md#barycentrics-for-adapters-without-native-support) describe the recovered pipelines and what was verified on the GPU.

## Xbox Controller

Connect the controller before starting Ephemeral. On Windows, the GameInput shim reads XInput. On Linux, the sandbox must expose controller devices detected by udev, as in the command above. The local launcher `./local/play.sh` mounts them automatically. If you connect the controller after starting with that launcher, restart the run to include the devices in the sandbox.

To identify which physical button opened a menu, add `ephemeral_hle::modules::gameinput=debug` to `EPHEMERAL_LOG` and search for `XInput button change` in `runtime.log` (`menu=true` for Menu ☰, `view=true` for View).

## Frame Pacing

The local launcher honors the frame interval requested by the title. `EPHEMERAL_UNLIMITED_FPS=1 ./local/play.sh` releases emulated frame waits. To enable this with `Ephemeral.exe play`, set the same environment variable. `EPHEMERAL_FPS=1` shows the on-screen FPS counter.

## Pipelines and RDNA1

When there is VRAM headroom and at least 1,024 eligible textures to upload, Ephemeral leaves a single worker for speculative pre-compilation; pipelines requested by an active draw or dispatch can still use the remaining workers. Speculative compilation restores normal parallelism once the queue shrinks or VRAM fills up. Compilations already inside the driver finish on their own.

Translation and caching happen inside Ephemeral; keep the cache between tests. Jobs requested by the current or previous frame take priority over pending jobs from earlier scenes. Among speculative compilations, PSOs already requested by the title in a previous run are prepared before speculative ones, within the existing slow-compile cap. `EPHEMERAL_PIPELINE_NOW_FIRST=0` orders requested PSOs strictly by arrival.

To diagnose exits caused by compilation waits, `EPHEMERAL_PIPELINE_COMPUTE_WAIT=0` allows skipping dispatches whose pipeline is not ready yet. Use `EPHEMERAL_STACKS=130,155,180` to log stacks and `ephemeral_gpu::pipeline::make=info` to observe the queue. When D3D12 does not advertise mesh shaders, Ephemeral translates triangle mesh shaders to compute and draws the output with a generated vertex shader. This path covers `DispatchMesh` and indirect arguments (a single GPU pass reads the count, applies the budget, and writes dispatch and draw commands, subject to temporary buffer capacity). It covers per-vertex outputs; amplification shaders and per-primitive outputs remain outside this path.
