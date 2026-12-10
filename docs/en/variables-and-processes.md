# Runtime Processes & Environment Variables

This document describes the core processes **Ephemeral** runs when launching a title via `Ephemeral play` (and `./local/play.sh`), along with the environment variables that configure each subsystem.

---

## 1. Process & Thread Architecture

When running `Ephemeral.exe play <game-exe>`, the runtime executes the title inside Ephemeral's own process (on Linux, under Wine + VKD3D-Proton inside a network-isolated `bwrap` sandbox):

1. **PE32+ Loader & Linking (`src/boot.rs`, `crates/loader`)**
   - Maps the title's x64 PE32+ image, applies `DIR64` relocations, sets up TLS, and links the IAT to HLE shims and system DLLs.
   - Applies console compatibility patches (such as `CLZERO` handling, wait instructions, and upscaler/watchdog hooks).
   - Optionally captures thread stacks and diagnostics on exceptions or breakpoints.

2. **HLE Subsystem: Files, DirectStorage & Input (`crates/hle`)**
   - **Filesystem (`files.rs`):** Translates console paths (`G:\`, `T:\`, etc.) into host paths while resolving `.` and `..` segments via `verbatim()`.
   - **DirectStorage (`dstorage.rs`):** Asynchronous read queue with worker threads (`THREAD_PRIORITY_BELOW_NORMAL`), a 32 MiB staging buffer, `zlib` / `BCPack` decompression, bounded head-of-line fairness (`MAX_HOL_BYPASS = 4`), and mapping to XMem physical/virtual pages.
   - **GameInput / XInput:** Exposes host controllers to the title.

3. **Shader-to-DXIL Translator (`crates/shader`)**
   - Translates Xbox Series shaders to D3D12-compatible DXIL at runtime.
   - On GPUs without native mesh shaders (such as RDNA1 / RX 5500), converts triangle mesh shaders to compute (`mesh_as_compute`) and generates a vertex shader (`mesh_vs.rs`) with `qNaN` early-out for degenerate triangles.
   - On adapters without native barycentrics (`D3D12_OPTIONS3.BarycentricsSupported = false`), inserts an emulated geometry shader (`bary_gs.rs`).
   - On AMD GPUs (`0x1002`), applies `heap_first_lane` (`waveReadLaneFirst.i32`) to avoid divergent heap-index reads when not marked non-uniform, and emits typed integer loads/atomics (`0x405`, `0x105`/`0x104`).

4. **D3D12 GPU Host, Memory & PSO Compilation (`crates/gpu`)**
   - **Pipeline Workers (`pipeline/make.rs`):** Compile PSOs in parallel in the background, prioritizing jobs requested by the current/previous frame (`now_first`) and replacing worker threads if the driver/compiler exits unexpectedly.
   - **XMem Memory Synchronization (`watch.rs`, `host.rs`, `shadow.rs`):** Tracks title writes via page guards/bitsets, syncs dirty ranges to the GPU (`EPHEMERAL_RELAY`, `EPHEMERAL_CARD_REHASH_RUNS`), and manages readbacks and snapshots.
   - **Texture & Descriptor Manager (`descriptor/host.rs`, `resource.rs`, `draw.rs`):** Manages placed SRV/UAV views, streams heap-indexed textures within VRAM headroom (`room`, overflowing to shared L0 heap), and drives the 4 × 32 MiB `shared_mesh_geometry_ring` scratch ring for `mesh_as_compute`.

5. **Frame Capture & Launcher (`capture.rs`, `local/play.sh`)**
   - `local/play.sh` creates an isolated `bubblewrap` session (`--unshare-net`), mounts `/dev/dri` and controllers, optionally mounts TTPF overlays, and writes `runtime.log` to `local/runs/<run>/`.
   - `capture.rs` supports automatic or on-demand captures triggered by creating `capture-frame.request` inside `EPHEMERAL_SESSION`.

---

## 2. Environment Variables

### Session, Paths & Logging
| Variable | Purpose |
| --- | --- |
| `EPHEMERAL_SESSION` | Session directory used by `./local/play.sh` (holds `Ephemeral.exe`, `wine/`, `cache/`, `data/`, and `capture-frame.request`). |
| `EPHEMERAL_CACHE_DIR` | Directory where compiled DXIL shader and pipeline caches are persisted across runs. |
| `EPHEMERAL_DATA_DIR` | Directory for title saves and user settings. |
| `EPHEMERAL_GAME_DIR` / `EPHEMERAL_CONFIG` | Alternate game root path or configuration file. |
| `EPHEMERAL_LOG` | `tracing`-style log filter (e.g. `warn,ephemeral_gpu::host=info,ephemeral_gpu::capture=info`). |
| `EPHEMERAL_BCPACK_TABLES` | Path to external BCPack lookup tables (not bundled in the binary). |
| `EPHEMERAL_TTPF_OVERLAY` | Folder of patched/uncompressed `.ttpf` files mounted read-only over the game's files by `play.sh`. |
| `EPHEMERAL_TRACE_ALL_PATHS` | With `=1`, logs every title path translation in `files.rs`. |

### Display, FPS & Capture
| Variable | Purpose |
| --- | --- |
| `EPHEMERAL_DISPLAY_MODE` | Requested output resolution (e.g. `1280x720`). |
| `EPHEMERAL_FPS` | With `=1`, displays the on-screen FPS counter. |
| `EPHEMERAL_UNLIMITED_FPS` | With `=1`, disables emulated frame-pacing waits; `=0` honors the title's requested interval. |
| `EPHEMERAL_CAPTURE` | Output directory for PNG frame captures and dumps. |
| `EPHEMERAL_CAPTURE_ON` | With `=1`, enables on-demand capture via `capture-frame.request`. |
| `EPHEMERAL_CAPTURE_FRAMES` | Specific frame numbers or intervals to capture automatically. |
| `EPHEMERAL_CAPTURE_WORLD` / `EPHEMERAL_CAPTURE_WORLD_ALSO` | Automatically captures upon entering the 3D world scene. |
| `EPHEMERAL_DUMP_TARGETS` / `EPHEMERAL_DUMP_DEPTH_READ` / `EPHEMERAL_DUMP_PED_TEXTURES` / `EPHEMERAL_DUMP_RAW` | Enable diagnostic dumps of render targets, depth, character textures, or raw buffers on captured frames. |

### Pipelines & Compilation
| Variable | Purpose |
| --- | --- |
| `EPHEMERAL_PIPELINE_WORKERS` | Number of background worker threads for parallel PSO compilation. |
| `EPHEMERAL_PIPELINE_COMPUTE_WAIT` | With `=0`, skips compute dispatches whose PSO is still compiling instead of stalling the main thread. |
| `EPHEMERAL_PIPELINE_NOW_FIRST` | With `=0`, orders requested PSOs strictly by arrival instead of prioritizing current-frame draws. |
| `EPHEMERAL_PIPELINE_STACK_MIB` | Stack size in MiB for pipeline compiler threads (default `64`, or `32` with `< 20 GiB` RAM). |
| `EPHEMERAL_NATIVE_COMPUTE` | With `=1`, enables `0x218` native pipeline decoding (`ACCC/FSPX`). |
| `EPHEMERAL_SHADER_OPT` | Controls DXIL optimization passes (`=0` disables them for debugging). |
| `EPHEMERAL_SHADER_TRACE` | Comma-separated 16-char hex shader hashes to trace DXIL translation for specific shaders. |
| `EPHEMERAL_SHADER_EXPERIMENTAL` | With `=1`, routes shader translation through `crates/shader-exp` (`ephemeral-shader-exp`, including `table_slot_words`, `pure_directory`, and `rcp_rounded`) using an isolated cache key so stable `crates/shader/` caches stay untouched. |
| `EPHEMERAL_PURE_DIRECTORY` | Under `EPHEMERAL_SHADER_EXPERIMENTAL=1`, enables `pure_directory` in `crates/shader-exp`; `=0` disables it as a control. |
| `EPHEMERAL_SHADER_REPLACE` | With `=1` (or a folder path), loads compiled HLSL replacements (`<hash>.<stage>.dxil`) from `<exe_dir>/shader-replace` (default OFF). |
| `EPHEMERAL_SHADER_REPLACE_ANY_WAVE` | With `=1`, allows `wave64`-authored replacements on `wave32`-capable GPUs (also enabled automatically when `RADV_DEBUG=wave64` is set on Linux). |
| `EPHEMERAL_TABLE_SLOT_WORDS` | Under `EPHEMERAL_SHADER_EXPERIMENTAL=1`, enables format words in `SLOT_STRIDES` for 16-bit typed views read through descriptor tables (`RootType::Table`); `=0` disables it as a control. |
| `EPHEMERAL_TEST_UNITY_EXPOSURE` / `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM` | With `=1`, force unity exposure or zero bloom in composite shader `6318f669e4f17d65` for diagnostics. |

### Mesh Fallback (`mesh=false`), AMD & Lighting
| Variable | Purpose |
| --- | --- |
| `EPHEMERAL_MESH_BATCHES` | Batches per indirect record in the `mesh_as_compute` fallback (default `1`, diagnostic max `16`). |
| `EPHEMERAL_MESH_SHARED` | With `=0`, disables the shared 32 MiB ring and reverts to per-list 1 MiB vertex / 256 KiB index buffers. |
| `EPHEMERAL_MESH_SCRATCH_4X` / `EPHEMERAL_MESH_SCRATCH_32M` | Diagnostic per-list scratch size overrides (4× or 32 MiB). |
| `EPHEMERAL_MESH_CAP_TRACE` / `EPHEMERAL_MESH_PROBE` | GPU instrumentation to count capacity-clipped mesh groups or probe scratch writes. |
| `EPHEMERAL_HEAP_FIRST_LANE` | With `=1` (default ON for AMD `0x1002`), applies `waveReadLaneFirst.i32` to heap indices; `=0` disables it. |
| `EPHEMERAL_BARYCENTRICS` | Controls the geometry-shader-emulated barycentrics path. |
| `EPHEMERAL_RT_MISS` / `EPHEMERAL_ACTIVATE_RAYS` | Diagnostic switches for raytracing shaders/dispatches. |
| `EPHEMERAL_AMBIENT_CHROMA_SCRUB` | With `=1` (default ON), scrubs acid-green/electric-cyan probe garbage and clamps channel shares in `ambient.rs` (`=0` disables it). |
| `EPHEMERAL_MESH_VS` | With `=1` (default ON under `EPHEMERAL_SHADER_EXPERIMENTAL=1`), lowers emulated mesh shaders without LDS/barriers/cross-lane ops/stores directly as the draw's VS and skips vertex buffer writes in compute (`=0` disables it). |
| `EPHEMERAL_LASTING_LIVE_WAIT_MS` | Cap in ms (default `50`) for waiting on new in-world screen passes after `WARMUP_FRAMES` (`Pending::culls()` always waits in full). |
| `EPHEMERAL_OWN_UPSCALER` / `EPHEMERAL_RENDER_SCALE` | `EPHEMERAL_OWN_UPSCALER=1` forces the title's own temporal upscaler and `EPHEMERAL_RENDER_SCALE` pins the internal render scale (`0.2..=1.0`, 1.0.2.1 only). |
| `EPHEMERAL_CROWD_SCALE` / `EPHEMERAL_TRAFFIC_SCALE` | Live scaling for ambient pedestrian and road/parked vehicle density (`0.0..=1.5`, 1.0.2.1 only; e.g. `0.2` or `0.0` to cut draws/CPU in dense scenes). |
| `EPHEMERAL_LOW_GRAPHICS` / `EPHEMERAL_DRAW_SCALE` | `EPHEMERAL_LOW_GRAPHICS=1` forces quality settings to `Low` (`0`) (shadows, GI, reflections, volumetrics, particles, water, hair, SSS, tessellation); `EPHEMERAL_DRAW_SCALE` (`0.2..=1.5`) scales object/grass detail distance and raises small-object culling below `1.0` (1.0.2.1 only). |

### Memory, Textures & DirectStorage
| Variable | Purpose |
| --- | --- |
| `EPHEMERAL_DSTORAGE_IO` | DirectStorage file-reading mode: `handles` (default, one handle per worker), `one` (single shared handle), `overlapped`, or `direct`. |
| `EPHEMERAL_DSTORAGE_LOG` | Enables detailed DirectStorage operation tracing (`F`, `R`, `D`, `W`, `V`). |
| `EPHEMERAL_HEAP_TEXTURES` | With `=0`, disables proactive uploading of heap-indexed textures. |
| `EPHEMERAL_TEXTURE_STAGE_MB` | Manual per-frame MiB cap for heap texture uploads. |
| `EPHEMERAL_TEX_TURN_SPREAD` | With `=1` (default ON), spreads guarded texture hashing turns across all 8 frames; `=0` restores legacy `(start >> 16) % 8` turns. |
| `EPHEMERAL_BAKE_TEXTURES_MS` / `EPHEMERAL_BAKE_SOURCES_ONLY` | Control time budget and source pre-staging for decoration bake passes. |
| `EPHEMERAL_VRAM_MARGIN_MB` | Local VRAM safety margin (default `300` MiB on discrete GPUs <= 10 GiB; `0` restores prior policy). |
| `EPHEMERAL_SHARED_TEXTURE_CAP_MB` | Manual MiB cap for shared L0 (host RAM) usage when textures overflow VRAM (defaults scale with total physical RAM: `0` on `<= 10 GiB`, up to `3 GiB` on `<= 14 GiB`, up to `5 GiB` on `< 20 GiB`). |
| `EPHEMERAL_CARD_REHASH_RUNS` | With `=1` (default ON), re-hashes uploaded runs to skip unchanged re-uploads; `=0` disables it. |
| `EPHEMERAL_CARD_PASS_TIME` / `EPHEMERAL_CARD_PASS_SPLIT` | Enable CPU timing probes for memory copy, hash, and compare passes. |
| `EPHEMERAL_IDLE_LISTS` | Maximum retained idle command lists (default `512`, or `256`/`128` with `< 20 GiB`/`<= 10 GiB` RAM). |
| `EPHEMERAL_NULL_MAGENTA` | With `=1`, fills certain null 2D SRVs with magenta for visual debugging. |
| `EPHEMERAL_TEXTURE_TRACE` | Traces page and mip events for a hex `address+length` range. |

### Debugging & Launcher (`local/play.sh`)
| Variable | Purpose |
| --- | --- |
| `EPHEMERAL_SKIP_INT3` | With `=1`, skips the diagnostic `int3` at RVA `0x3e42541` (off by default). |
| `EPHEMERAL_STACKS` | Comma-separated timestamps in seconds (e.g. `130,155,180`) to dump thread stacks to the log. |
| `EPHEMERAL_D3D12_DEBUG` / `EPHEMERAL_D3D12_DRED` | Enable D3D12 debug layer or DRED on the host. |
| `EPHEMERAL_COMPOSITE_PROBE` | With `=1` (in `--features diagnostics` builds), probes up to 24 draws of composite shader `6318f669e4f17d65` on captured frames. |
| `EPHEMERAL_AUTO_START` | With `=1` in `local/play.sh`, sends an A-button pulse after the first capture. |
| `EPHEMERAL_AUTO_START_DELAY` | Seconds to wait after the first capture before the A pulse (default `8`). |
| `EPHEMERAL_AUTO_FRAME` | Seconds between automatic capture requests in `local/play.sh` (`0`: disabled). |
| `PLAY_TIMEOUT` | Timeout passed to `timeout` by `local/play.sh` (e.g. `4h`, `5m`). |
| `PLAY_TRACE` | With `=1`, enables extended tracing in `local/play.sh` (DirectStorage and early 3D frames). |
| `PLAY_CAPTURE_ON` | Passes `EPHEMERAL_CAPTURE_ON=1` from `local/play.sh`. |

### Linux Users Note (AMD RDNA + Wine / VKD3D-Proton)

- **HLSL replacements (`EPHEMERAL_SHADER_REPLACE=1`) on RDNA GPUs (`min=32, max=64`):** the `shaders/replace/*.compute.hlsl` compute replacements are authored for `wave64` execution. On Linux with Mesa RADV, install `directx-shader-compiler` (`dxc`), compile each `<hash>.compute.hlsl` with `dxc -T cs_6_6 -E main -O3 <input>.hlsl -Fo <session>/shader-replace/<hash>.compute.dxil`, and launch with `RADV_DEBUG=wave64 EPHEMERAL_SHADER_REPLACE=1` so RADV runs in `wave64` without `wave32` striping artifacts.
- **Verified on RX 5500 (`Navi 14`, `20261208-114532-YtWetE`):** with `RADV_DEBUG=wave64` and `EPHEMERAL_SHADER_REPLACE=1`, 18/21 replacements validated and loaded (`usable=21 refused=0`) with clean output (`frame-4595.png`) and `3.0 FPS` (`199.9 ms` GPU at `5,198` draws/frame, with active dumps).
