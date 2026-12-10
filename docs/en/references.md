# Code References

Ephemeral's reference codebases are `VIctory-xmem`, `victory-low-end`, and `victory-rx580`. `victory-rx580` is the reference for compatibility without native mesh shaders. Gaby continues to provide the WoW64 catalog and local run evidence; Gaby's notes are used to verify hypotheses and results.

| Source | Revision | Incorporated Code |
| --- | --- | --- |
| `VIctory-xmem`, local copy at `~/Github/refs/VIctory-xmem` | `241c79e303e197dc0184323fbf0cd8dc82a3eb6e` | `layout` calculation from `crates/victory-hle/src/modules/xmem.rs`, preserving alignment encoding and overflow detection under `xmem_layout`. Name/ordinal dispatch and System32-restricted lookup from `crates/victory-hle/src/host.rs`, with a diagnostic-local cache and release of each loaded reference. |
| [victory-low-end](https://github.com/caiocpl/victory-low-end) | `738b5f9cc39e2fb17dcf92494efc1ef430f03ba3` | `card_bytes` rule from `crates/victory-gpu/src/shadow.rs`. In `copy_capacity`, the caller chooses the policy and a size that does not fit the data returns an error. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `ef7507c0ca2a18300cad3386d7b6c605e6863c93` | Hash-turn spread for watched textures (`turn_bucket` / `tex_turn_spread`) in `crates/victory-gpu/src/texture.rs`, adapted to `crates/gpu/src/texture.rs` behind `EPHEMERAL_TEX_TURN_SPREAD`. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `e95a569f6c000d419bdb9824be1f1f43d1588648` | Format words for 16-bit typed views in descriptor tables (`table_slot_words` in `lower.rs`, `slot_word` / `table_word` in `descriptor/host.rs`; upstream `VIctory-Drumroll` `9577fe7` + `1a41ae0`), ported only to `crates/shader-exp` + `crates/gpu/src/descriptor/host.rs` under `EPHEMERAL_SHADER_EXPERIMENTAL=1`. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `27342e9d2a6c15b3b67c615aa28876ea08becd4e` | Opt-in compiled shader replacement (`shader_replace.rs` + `pipeline/host.rs`; upstream `larp` / `larp-gtx-edition`) behind `EPHEMERAL_SHADER_REPLACE=1` (off by default) and `EPHEMERAL_SHADER_REPLACE_ANY_WAVE=1` / `RADV_DEBUG=wave64`. |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `4209798270b5525a00cccdd7ab7b33767864ea13` | `pure_directory` (`bitcode.rs`, `bitcode/opt.rs`, `lower.rs`, `mod.rs`) ported to `crates/shader-exp` under `EPHEMERAL_SHADER_EXPERIMENTAL=1` (`EPHEMERAL_PURE_DIRECTORY=0` to disable). |
| [larp-amd](https://github.com/iceboerg00/larp-amd) | `c7d9aa1640d7f0ac264919f18aa59187740f61d1` | Retire kept descriptor resources under the `self.next` lock before marking dynamic slots free (`give_back` in `crates/gpu/src/descriptor/host.rs`, PR #726). |
| [larp](https://github.com/gamingwithhomie/larp) | `9b3d8db98e5dfaf9c646808f9e05158765c2f9dc` | Nearest-rounded reciprocal for `v_rcp_f32` feeding a rounding op (`rcp_quantized` / `rcp_rounded` in `crates/shader-exp/src/emit/lower.rs`, PR #3251), active under `EPHEMERAL_SHADER_EXPERIMENTAL=1`. |
| [larp](https://github.com/gamingwithhomie/larp) | `origin/zeref/feat-crowd-traffic-draw-sliders` (`0debf8369332ace48d219093925bf92dfdb1bc3c`) | `detour.rs` and live crowd/traffic density scaling (`EPHEMERAL_CROWD_SCALE`, `EPHEMERAL_TRAFFIC_SCALE` in `crates/loader/src/hooks.rs` for Series X 1.0.2.1 `b99f876b74d4a77f`). |
| [LMScenova-Larp](https://github.com/mateuspserra/LMScenova-Larp) | `v1.2.0` (`larp-rx580.patch` in `codigo/`) | Chromatic probe-garbage scrub in `ambient.rs` (`EPHEMERAL_AMBIENT_CHROMA_SCRUB`: drops acid-green/electric-cyan spikes and clamps channel shares to `0.6x..1.6x` of `found` against colored speckle). |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `84b3f22a89535d6eab09f2cdc632f886029e07a2` | Mesh as vertex shader (`EPHEMERAL_MESH_VS`, default ON under `EPHEMERAL_SHADER_EXPERIMENTAL=1`): emulated mesh shaders without LDS/barriers/cross-lane ops/stores lower directly as the draw's VS (`crates/shader-exp`) while compute writes only indices and per-group `gid` (`4` bytes/group). |
| [victory-rx580](https://github.com/bymsec/victory-rx580) | `533901a4adc77b69e80072069e4e6e82f380f445` | `Pending::culls()` (always wait in full for culling/HiZ/ResetCount) and `EPHEMERAL_LASTING_LIVE_WAIT_MS` (default `50` ms cap for new in-world screen passes after `WARMUP_FRAMES`) in `crates/gpu/src/pipeline/make.rs`. |

All three sources declare `GPL-3.0-or-later`. Ephemeral distributes derived code under that license and keeps its text in `LICENSE`. Preserve file notices and record the revision, path, and changes here for every port.

The 65,280-byte threshold from `victory-low-end` comes from an RX 7600 measurement. `--trim-64k` lets you inspect that rule in the CLI. The default preserves the full size and the diagnostic does not create a GPU buffer.

In per-frame or per-batch paths, measure how much work each port adds. Make per-adapter decisions outside the hot loop. Measure CPU time, bytes copied, and contention on the same workload before enabling an optimization.

## Boot Integration

The GPL Rust crates from `victory-low-end` at the revision above were integrated. `src/boot.rs` adapts the `apps/victory/src/run.rs` flow to the `Ephemeral play` command. Ephemeral launches the game inside its own process. Local folders use short names such as `crates/loader` and `crates/gpu`. Cargo packages and log targets use the `ephemeral` prefix. Launchers, executables, and the binary BCPack table were not imported. Image integrity checks remain intact; preparation rejects images with `FORCE_INTEGRITY`.

Initial test on the RX 5500M with Wine and VKD3D-Proton: the title showed the "Finish Setup?" prompt and the A option to continue, then exited with a `0x80000003` exception from the title. Capture and log are kept outside the repository.

In a repeat run with test input, the title reached navigation and brightness screens. A DirectStorage-traced run logged 17,869 completed requests with result 0. On repeat runs, the title hit the same breakpoint before any verifiable subsequent load. Completed storage requests alone do not identify the breakpoint's cause.

GTA-67, revision `37d07b8`, uses half of logical processors to compile pipelines (between 2 and 8) in `crates/victory-gpu/src/pipeline/make.rs`. Ephemeral adopts this cap and preserves its thread stack reservation. That revision also adds a configurable idle command list limit in `crates/victory-gpu/src/list.rs`. In Ephemeral this can be tested with `EPHEMERAL_IDLE_LISTS=32`; the default remains 512.

GTA-67's RDNA1 path in `37d07b8` combines `mesh_as_compute` in the translator, a generated vertex shader, and result consumption in `crates/victory-gpu/src/draw.rs`. Local `victory-low-end` revision `738b5f9` keeps rejecting mesh if the adapter lacks support. Enabling current-scene pipeline priority improves queue order, but does not add mesh support.

## Mesh via Compute on RDNA1

GTA-67 `37d07b8`'s path was adapted for adapters without native mesh support. The reference implements lowering in `crates/victory-shader/src/emit/lower.rs` and `mesh_vs.rs`; pipelines and execution live in `crates/victory-gpu/src/pipeline/host.rs`, `draw.rs`, and `indirect.rs`. Ephemeral keeps the two vertex and index UAVs and allocates their buffers per list. The GPU converter consumes indirect arguments and respects the count buffer and auxiliary buffer capacity.

The synthetic test translates a triangle mesh and verifies all 256 render-target pixels via readback under Wine and VKD3D-Proton on the Radeon RX 5500M. Integration covers triangular geometry with per-vertex attributes. Another test on the RX 5500M verifies that the indirect converter clamps groups to capacity and leaves out-of-count records idle.

### Indirect Mesh Fallback Capacity

`victory-rx580` `82b4aad2f73ad5419f9237920858aa8eb17f6e8d` uses 32 MiB when reusing a single slot, in `crates/victory-gpu/src/host.rs::mesh_slot_bytes`. Its notes credit that size with recovering disappearing models in a Windows 10 session on an RX 580 (`bfe525a7f6e1760b351dfcc1d3599da755c1f316`). [Fork measurements](https://github.com/bymsec/victory-rx580/blob/82b4aad2f73ad5419f9237920858aa8eb17f6e8d/rx580/NOTES.md)

Ephemeral adapts the reference slot as a 32 MiB buffer per device (now a 4-slot ring of 32 MiB each), shared across lists executing on its graphics queue. UAV barriers between each dispatch and draw, and before reuse, order access. Indirect arguments stay in their per-list reservation. `mesh_groups_in_slot` calculates how many groups fit based on the shader layout and reserves up to 255 bytes for index alignment. Direct dispatch splits groups that exceed capacity while preserving their IDs. The indirect path supports configurable batching (`EPHEMERAL_MESH_BATCHES`). `EPHEMERAL_MESH_SHARED=0` restores the historical 1 MiB vertex / 256 KiB index per-list control; 4× and 32 MiB per-list diagnostics remain available for the indirect path.

### BCPack BC7 Indices

`victory-rx580` `d0a965d4ad816d3f1e8589964158bd448d22b963`, in `crates/victory-formats/src/bcpack.rs::Tables::parse`, reads the word immediately after the widths as the first index. Ephemeral reads the 32 words this way and preserves each entry's extent. The synthetic test covers both index sets and confirms the reader stops at the next entry.

## Terrain Page Table

`SlaktarnVI` `1afad58b7a196650ba34b471adc0b8318b08e8d9` materializes small UAV textures when registering their views in `crates/victory-gpu/src/descriptor.rs::wait_for` and `crates/victory-gpu/src/resource.rs::made_with_view`. Ephemeral adapts this in `descriptor.rs::wait_for` and limits size to 1 MiB based on the resource footprint. The 256×256 6-mip `R16_UINT` table fits within that limit. Render targets, depth textures, and read-only views keep their previous path. Waiting views publish backing before submission via `make_waiting`.

## Video Memory Budget

`victory-rx580` `82b4aad2f73ad5419f9237920858aa8eb17f6e8d` (`c021304dca4c848fd898fb3d6fa3dee19fc0e5ce`) contributes pool reservation during loading and texture overflow to shared memory in `crates/victory-gpu/src/resource.rs::dedicated_pool_cap_bytes`, `crates/victory-gpu/src/shadow.rs::card_room_for`, and `crates/victory-gpu/src/resource.rs::host_texture_as`.

Ephemeral applies a 300 MiB margin on discrete adapters with a local budget up to 10 GiB. During loading it counts full pool blocks, pending render target and buffer reservations, and leaves up to 2,780 MiB for non-pool allocations. Beyond the limit, new title-filled textures can go to the shared L0 GPU heap (capped at the lesser of 4 GiB or 82% of the shared budget, leaving at least 2 GiB of physical RAM free). Textures waiting for memory can retry. Render targets, depth, and UAVs keep their allocation path. `EPHEMERAL_VRAM_MARGIN_MB=0` repeats the previous policy.

## Bake Sources and Texture Packing

`VIctory-xmem` `8bf487840d4758a23df7ae47506a439d049e1dba` includes two changes adapted to Ephemeral:
- `a2c8b12` (`crates/victory-gpu/src/draw.rs`): prepares decoration bake candidates on the bake's command list. With `EPHEMERAL_BAKE_SOURCES_ONLY=1`, Ephemeral skips the general pass when candidates are found, prepared, and their views published, falling back to the general pass when candidates, pages, or views are missing.
- `51704b2` (`crates/victory-gpu/src/pool.rs`): queries D3D12 for compact texture footprint and alignment, using the same description to calculate and place the resource, falling back to 4 KiB / default alignment when unsupported.

## Texture Preparation and BAR Windows

`ReVictory-RDNA3` `1161a90f45c9beb2ec6fd85e01fe00bf55210741` (`9c332a1`) adds staging readiness checks in `crates/victory-gpu/src/texture.rs`. Ephemeral adapts this to `upload_from`: before recording the first copy it attempts to prepare staging and defers reading if data is not ready yet. A discarded partial read preserves the hash of the last prepared image. Ephemeral also caps optional BAR windows in `shadow.rs::window_mapped_for` to the lesser of its existing threshold and the VRAM policy's local margin.

## Pipeline Thread Recovery

`VIctory-xmem` `241c79e` documents ~44 FPS at 1080p on Linux with Wine 11.22 and an RX 9070 XT (Series X profile, RT off, patched RADV/Wine/VKD3D-Proton, pre-warmed pipelines). That result has not been reproduced in Ephemeral and does not apply to the RX 5500M.

In `crates/victory-gpu/src/pipeline/make.rs`, `VIctory-xmem` removes a PSO whose compiler crashes from pending state and replaces the worker thread. Ephemeral adapts this by observing Windows thread handles: if a worker exits during compilation, it publishes the PSO failure, wakes consumers, and spawns a replacement worker with the same role, logging the key and active shaders.

## AMD Compilation Comparison

- **jaxe** (`a60ac13`) replaces blocked threads after catching AMD compiler access violations; **foxhound** (`95a0f12`) adds an optional crash journal to skip crashing pipelines on restart.
- **VIctory-Belobug-AMD** (`f962387`) avoids merging buffer size queries in DXIL; **ReVIctoryRe** (`281edb0`) and **Darner** (`28ef3dd`) use a separate handle for buffer size queries.
- On the RX 5500M with Wine + VKD3D-Proton, testing Belobug's rule (`20261203-000122-Dm3g7U`) and Darner's handle (`20261203-000317-BHe4i6`) still hit stack overflow on the same 18 compute pipelines (`CS_RTShadowTrace32*` / `CS_RTDistantShadowTrace*`). Both were reverted; switching to the `d3d12.dll` + `d3d12core.dll` pair from **GE-Proton 11-16** (`020fc9441762f67+`) compiled **18/18** cleanly with 64 MiB stacks (`20261203-001837-Gq8viE`).

## Barycentrics for Adapters Without Native Support

The `D3D12_OPTIONS3.BarycentricsSupported` query selects the host path. In the emulated path, a generated geometry shader passes interpolation weights (I and J) and copies the three corner attributes as flat interpolants, and the pixel shader reconstructs the original operations. This covers triangles, the mesh compute rasterizer, and expanded rectangles.

Adapted from `RAZDA4A-XEN` `bc4fa38`, `a62a2c3`, and `c32e4af` (and `Ajamix/victory-rdna1` `f511bead4219`) in `crates/shader/src/emit/{lower,rect,bary_gs}.rs` and `io.rs`. On the RX 5500M, all 35 captured pipelines compiled and passed synthetic readback tests.

## Heap-Indexed View Addresses

Adapted from `VIctory-xmem` `842767a` (`crates/gpu/src/descriptor/host.rs`, `crates/shader/src/emit/lower.rs`) and `Darner` `8a7ff4c` (`descriptor_data.rs`): when a shader loads a 4-dword descriptor as raw data and shifts the address, it recovers the title address from the host view table (or 0 for null). Recovered the 4 affected compute pipelines (`96ccb14ef981fd85`, `0e64f14fae060d04`, `002e93a6cc2aa355`, `07c93bfb77fecebb`).

## Native Pipelines and Scalar Operations

`VIctory-xmem` `241c79e` contributes `0x218` native pipeline decoding (`ACCC/FSPX` under `EPHEMERAL_NATIVE_COMPUTE=1`) and scalar mask operation reconstruction in `lower.rs` (retried on read error in compute shaders). Format `0x1c8` and primitive shader coverage remain pending.
