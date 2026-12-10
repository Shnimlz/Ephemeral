# Ephemeral Handoff · Game Loading & Performance

## Status and handoff · December 8, 2026

**Priority: isolate the compute or mesh shader causing facial distortion (mouth/jaw) while keeping stability without ahead submissions.** Environment, vehicle, clothing, and skin textures now stream cleanly when combining `EPHEMERAL_AUTO_START_DELAY=60..120`, `EPHEMERAL_TEXTURE_STAGE_MB=64..512`, and `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM=1` on a clean cache, and `EPHEMERAL_RT_MISS=1` raised 3D scene performance to **3.9–4.2 FPS** (`141–159 ms` GPU). The remaining visual symptom in close-ups is a stretched/distorted mouth and jaw, present both with and without `RT_MISS=1` and with `0` pending PSOs.

### Changes & Ports Applied (December 8)

Based on `a7eb115`, ported from `larp` (`bf53ca5..7e48417`) without modifying `crates/shader/` so existing local shader caches remain valid:

- **Descriptors (`c5afd02`)** in [descriptor/host.rs](../../crates/gpu/src/descriptor/host.rs): `sampler_in_views` prevents `CreateSampler` on view heaps in `make_at`, `make_listed`, and slot mirroring, emitting a null view instead.
- **Fence COM retention (`6e1c82a`)** in [fence.rs](../../crates/gpu/src/fence.rs), [queue.rs](../../crates/gpu/src/queue.rs), [queue/behind.rs](../../crates/gpu/src/queue/behind.rs), and [host.rs](../../crates/gpu/src/host.rs): `FenceRef` retains a COM reference across `Held::Wait`, `Held::Signal`, `Late::Signal`, and `late_signal`.
- **XMA audio (`4869b47`)** in [xma.rs](../../crates/formats/src/xma.rs): `next_frame` stops scanning on the `0x7fff` end-of-packet sentinel.
- **Static TLS (`5e6f497`)** in [tls.rs](../../crates/loader/src/tls.rs): `patch` checks `i32::try_from(rel)` before patching and `redirect` restores protection and flushes the instruction cache on failure.
- **Captured-frame shader probe (`EPHEMERAL_FRAME_SHADERS=1`)** in [draw.rs](../../crates/gpu/src/draw.rs#L5207-L5235): `note_frame_shader` logs each unique `dispatch`, `mesh-compute`, and `indirect-*` pipeline once per captured frame.
- **Experimental shader path (`EPHEMERAL_SHADER_EXPERIMENTAL=1`)** in [crates/shader-exp](../../crates/shader-exp): includes `table_slot_words` (`victory-rx580` `e95a569`, control `EPHEMERAL_TABLE_SLOT_WORDS=0`), `pure_directory` (`victory-rx580` `4209798`, control `EPHEMERAL_PURE_DIRECTORY=0`), and nearest-rounded `v_rcp_f32` before quantization (`rcp_quantized` / `rcp_rounded` from `larp` `9b3d8db`).
- **Opt-in HLSL shader replacements (`EPHEMERAL_SHADER_REPLACE=1`)** in [shader_replace.rs](../../crates/gpu/src/shader_replace.rs): loads compiled `<hash>.<stage>.dxil` via `/usr/bin/dxc` (`1.10.2611.19`) from `<exe_dir>/shader-replace`; on Linux/RADV with `RADV_DEBUG=wave64`, enables `EPHEMERAL_SHADER_REPLACE_ANY_WAVE` automatically.
- **Watched texture turn spread (`EPHEMERAL_TEX_TURN_SPREAD`)** in [texture.rs](../../crates/gpu/src/texture.rs) (`victory-rx580` `ef7507c`) and **atomic dynamic descriptor retirement (`give_back`)** in [descriptor/host.rs](../../crates/gpu/src/descriptor/host.rs) (`larp-amd` `c7d9aa1`).
- **Variables and reference docs** updated in [variables-and-processes.md](variables-and-processes.md), [variables-y-procesos.md](../es/variables-y-procesos.md), [references.md](references.md), and [referencias.md](../es/referencias.md).

### Runs of the day (RX 5500, Wine 11.23 + VKD3D-Proton `020fc9441762f67+`, `mesh=false`)

| Local run (`local/runs/`) | Session / key configuration | Outcome & measurements |
| --- | --- | --- |
| `20261208-064409-F11zuC` | `amd-ge-live`, `EPHEMERAL_RELAY=1` | `rc=5` at 48 s (`0x887A0005` / `VK_ERROR_DEVICE_LOST`) after frame 1024; no `sampler_in_views` warnings. |
| `20261208-064934-MIWDwu` | `amd-ge-live`, `RELAY=0`, `LATE_WAIT=0`, `AUTO_FRAME=1` | Stable >4 min; clean 3D scene in `frame-1131.png` (`0.4 fps`, `4,539` draws/frame throttled by continuous ~325 render-target dumps/s). |
| `20261208-071007-9kS4VK` | `amd-ge-nobloom`, `ZERO_COMPOSITE_BLOOM=1`, `STAGE_MB=64`, `AUTO_START_DELAY=60` | Stable >7 min; sharp `frame-2048.png` and `frame-4096.png` without bloom halo; `170,984` textures (`11,287 MB`); once at `0 being made`, held **2.7–2.9 FPS** (`339–380 ms/frame`, `4,015` draws/frame). |
| `20261208-073119-Y1utTZ` | `amd-ge-nobloom`, `LATE_WAIT=1`, `MESH_BATCHES=8` | `rc=5` at 69 s from GPU page fault (`GCVM_L2_PROTECTION_FAULT_STATUS: 0x601031`, `TCP`, `PERMISSION_FAULTS: 3`) → `VK_ERROR_DEVICE_LOST`. |
| `20261208-073349-FbGHyl` | `amd-ge-nobloom`, `LATE_WAIT=0`, `MESH_BATCHES=8`, `AUTO_START_DELAY=15` | No page fault (confirms `LATE_WAIT=1` triggered it), but `753` PSOs still compiling and higher GPU time (`318.9 ms`, `1.4–1.6 FPS`). |
| `20261208-073642-67ovNE` / `20261208-074541-weEHcZ` | `amd-ge-nobloom`, `LATE_WAIT=0`, `MESH_BATCHES=1`, `AUTO_START_DELAY=120` | Stable >12 min; `0 being made`, `0` dropped draws, **2.6–2.7 FPS** (`377.2 ms/frame`, `4,411` draws/frame), texture queue steady at `~585 waiting`. |
| `20261208-080447-NhTwIj` | `amd-ge-nobloom`, `TEXTURE_STAGE_MB=512` | Sharp textures (`100,853` uploaded, `5,956 MB`); mouth/jaw distortion persists. |
| `20261208-081344-QnJTPy` | `amd-ge-rtmiss`, `RT_MISS=1`, `ZERO_COMPOSITE_BLOOM=1`, `STAGE_MB=512` | Skips ~382 `ray-traced skin` dispatches/frame; GPU drops to **`141–159 ms`** and rises to **3.9–4.2 FPS** (`238–253 ms/frame`); mouth distortion unchanged, ruling out RT as the cause. |
| `20261208-114532-YtWetE` | `amd-ge-rtmiss`, `RADV_DEBUG=wave64`, `SHADER_EXPERIMENTAL=1`, `SHADER_REPLACE=1`, `TABLE_SLOT_WORDS=0` | `usable=21 refused=0` (18 replacements loaded); clean `frame-4595.png` without `wave32` striping, **3.0 FPS** (`199.9 ms` GPU at `5,198` draws/frame, with active dumps); mouth remains distorted (those HLSLs are lighting/RT). |
| `20261208-120704-eXO6oA` | `amd-ge-rtmiss`, `EPHEMERAL_MESH_INDEXED_EXP=1` (tested & reverted) | **1.8 FPS** (`329.7–338.0 ms` GPU) and stretched triangles in `frame-4512.png`; experimental path removed after the test. |

**Next step:** run `Ephemeral.exe play <game-exe>` (or an untracked local launcher under `local/`) with `EPHEMERAL_RT_MISS=1`, `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM=1`, `EPHEMERAL_RELAY=0`, `EPHEMERAL_LATE_WAIT=0`, `EPHEMERAL_CAPTURE_ON=<path-to-capture-frame.request>`, and `EPHEMERAL_FRAME_SHADERS=1`, then trigger a capture during a cutscene showing the distorted mouth to inspect the compute and mesh shader hashes logged. *(Note: the `local/amd-ge-*` and `local/runs/` paths listed above are local untracked test directories outside Git.)*

---

## Status and handoff · December 7, 2026

**Priority: restore interior materials and measure when they become available on the GPU.** Mesh fallback reaches the world and draws characters. The user still sees interior surfaces that look untextured after a long load and, in close-ups, an irregular mouth and unusually bright eyes. These are separate symptoms; no common root cause has been confirmed. The complete December 6 scene below is a historical reference, not a guarantee for current runs.

### Environment and reference runs

Tests ran offline from local files on RX 5500 (`Navi 14`), Wine and VKD3D-Proton `020fc9441762f67+`, with `mesh=false` and one mesh batch. The working tree is based on `e14759f` with local changes. In `local/amd-ge-live`, `Ephemeral.exe` is the control binary predating the December 7 changes; `Ephemeral-texture.exe` is the diagnostics binary selected with `PLAY_TEXTURE_DIAGNOSTICS=1`. Do not attribute differences between the binaries to a single change without an isolated test.

| Local run (`local/runs/`) | Evidence and scope |
| --- | --- |
| `20261207-092539-adrQZ3` | Control binary: `rc=5` after 49 s, on entering the world. AMDGPU logged a `gfxhub page fault` and a graphics ring reset; VKD3D-Proton reported `VK_ERROR_DEVICE_LOST`. Last sample: 3.7 FPS and 2,814 draws/frame. The relay had submissions in flight, but was not proven to cause the fault. |
| `20261207-093317-EivpBJ` | With the control and `EPHEMERAL_RELAY=0`, the user reported that characters were visible again, but materials were missing and facial distortion persisted. `frame-1205-ops.txt` records six `DROPPED being made` entries, the mesh depth pass `30332cf87c4e0eae` and the material compute `54bcc8478432ba15`. Depth and G-buffer dumps exist; there is no presented PNG for 1205. |
| `20261207-101145-G6cqZ9` | Diagnostics binary, auto-start and capture requests every 20 s: `rc=124` (105 s timeout). Frame 1141 preserves the face and clothing in the G-buffer (`frame-1141-21-0xe1a523ce0-1280x720-f27.png`), with no `DROPPED being made` entries in that trace. The final telemetry sample still had 112 indirect operations dropped per frame (0.3 FPS, 890 draws/frame). These are separate observations. |
| `20261207-105246-Hgx2RV` | Environment material trace with exposure and bloom controls off. Last sample: 0.3 FPS, 2,560 draws/frame, 47 indirect operations dropped, 28,389 textures waiting and 23,738 checks that found unmapped resources. The last two are global counters, not identified textures from an individual wall. |

### Who prepares the interior textures

- In `frame-1109-ops.txt` from `20261207-105246-Hgx2RV`, `PS_DeferredTextured` (`89069e131eabee03`) and `PS_DeferredTextured_AlphaClip` (`b8e4a3f98d0d271e`) consume environment materials. None of the 346 traced candidate placed-texture references had `host_copy=false` or `mapped=0/...`. This frame had no `DROPPED being made` entries. `EPHEMERAL_LIST_SLOTS` lists candidates found in tables and material data, **not** the descriptor or mip actually sampled by the shader.
- Draw 4199 of the alpha-clip variant includes slot **77561** in its material record: 512×512 BC7 sRGB, eight mips, address `0x773b8a000`, and 352,256 of 352,256 bytes mapped. `recheck=true` means the queue will look for changed bytes after recording a complete upload; it does **not** mean that the first upload is pending or prove that the copy arrived in time. Tracing that address in a separate run (`20261207-105633-9qW0gh`) produced no events for the range. Do not assume the address identifies the same resource across runs.
- For heap-indexed placed textures, [`draw.rs::heap_textures`](../../crates/gpu/src/draw.rs#L3131) services slots, reschedules them after mapping changes, and prepares uploads. [`texture.rs::record_upload`](../../crates/gpu/src/texture.rs#L978) records per-mip copies. The material shader consumes the view; it does not produce those copies.
- **Character control, not an interior texture:** in `20261207-094000-gL0NGk`, `54bcc8478432ba15` declares the 1024×1024 BC7 `s0+224` (`0x644e60000`). Its mip 0 was read back from the GPU and all four dumps (1089, 1093, 1117, 1167) matched. Run `20261207-094309-tJYfmk` recorded mappings for the 22 pages in its staging span and copy commands for all 11 mips in frames 84 and 1144. The trace found no matching DirectStorage writes by backing page or virtual address. It did not identify who filled the bytes or which mip the pass actually read.

**Next test:** capture the same shot **after the iris transition opens fully**, with a visibly untextured wall, floor or prop. In **one run**, identify its draw and actual material index; record the slot, view, resource, mip, and timings for mapping, reading/decoding, copying and GPU availability before the consumer runs. Save the presented image, operation trace, depth and G-buffer. Reuse the profile, backend and binary, and record FPS, draws and skipped passes. For the mouth and eyes, use a separate close-up: compare depth/G-buffer and the 16-bit facial data before changing positions or UVs.

### Diagnostics and limitations

- `EPHEMERAL_SHADER_TRACE` takes comma-separated 16-digit hashes as shown in `frame-*-ops.txt`. `SHADER-TRACE` logs input/output signatures (including interpolation), descriptor provenance and properties, and mesh layout. Only selected shaders bypass the persistent translation cache. The four tested hashes (`30332cf87c4e0eae,8f690b0f5dbbce02,271a87c54ac648a5,54bcc8478432ba15`) translated without errors. For the mesh/pixel pair, rows and masks match; `TEXCOORD1` and `TEXCOORD4` widen from 16 to 32 bits on both sides. This does not validate values received on the GPU.
- Local `emit` changes share the scratch offset between compute and vertex and copy 32-bit words before reinterpreting them by attribute. The `ISG1`/`OSG1` parser also validates record bounds and name terminators. These changes have synthetic tests; there is no confirmed visual fix or evidence that these symptoms require changes to `dxbc.rs` or `dxil.rs`.
- `EPHEMERAL_COMPOSITE_PROBE=1` samples a 4×4 grid before and after `PS_CompositeNMB`. In frame 1155 of `20261207-102953-BQwIof`, one position with scene RGB `(0, 0, 0)` and bloom RGB `(0.609, 1.203, 2.063)` left the compositor as `(0.728, 0.744, 0.754)` on a 0–1 scale, with original exposure enabled. Neither forcing gain to 1 (`20261207-102351-FN8wST`) nor zeroing just `s1+288` (`20261207-104813-iD4jTg`) removed the veil in the captured sequences. The user identifies it as the cinematic's iris-like opening: **do not use that transition to diagnose missing materials or HDR display output**. Leave `EPHEMERAL_TEST_UNITY_EXPOSURE` and `EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM` off.
- The untracked local launcher accepts `EPHEMERAL_AUTO_START=1` (one A press after the first capture and an 8 s delay, configurable via `EPHEMERAL_AUTO_START_DELAY`) and `EPHEMERAL_AUTO_FRAME=20` (one capture request every 20 s, without queuing duplicates; `0` disables it). For a short material run, add `PLAY_TRACE=1 EPHEMERAL_LIST_SLOTS=89069e131eabee03,b8e4a3f98d0d271e EPHEMERAL_RELAY=0 EPHEMERAL_PIPELINE_COMPUTE_WAIT=1` to the usual launch command. Waiting reduces the chance of losing a one-time initialization dispatch but does not guarantee zero skips. `PLAY_TRACE=1` also saves `storage.tsv`. Captures, binaries and logs stay under `local/`, outside Git.

## Historical reference · December 6, 2026 (Afternoon)

**Result of that run.** Geometry, characters, ground, lighting, and 3D textures all rendered completely on RX 5500 (`Navi 14`, Wine + VKD3D-Proton, `mesh=false`). What remains is reducing frame time in dense scenes (~5,800 draws/frame) to sustain a stable **>= 10 FPS** floor.

### Root Cause Resolved in `mesh_as_compute` (`mesh=false`)

1. **Diagnosis:** DXIL disassembly of `30332cf87c4e0eae` and `8f690b0f5dbbce02` plus the `EPHEMERAL_MESH_PROBE=1` probe extended with `g1_idx` ([draw.rs](../../crates/gpu/src/draw.rs), `MESH_PROBE_LOGGED` in [host.rs](../../crates/gpu/src/host.rs)) proved that even with `dispatch=[2..7, 1, 1]`, group 1's unconditional initial write to `SLOT_MESH_INDICES` (`u251`) never happened (`g1_idx=[0, 0, 0, 0]`).
2. **Cause & Fix:** In [`stays_root_descriptor`](../../crates/gpu/src/pipeline/host.rs#L1287-L1297) ([pipeline/host.rs](../../crates/gpu/src/pipeline/host.rs#L680-L685)), when `bounded_root_srvs()` was active, `SLOT_MESH_VERTICES` (`u252`) and `SLOT_MESH_INDICES` (`u251`) were emitted as `D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE` instead of `D3D12_ROOT_PARAMETER_TYPE_UAV`, causing `SetComputeRootUnorderedAccessView` and `SetGraphicsRootUnorderedAccessView` ([draw.rs](../../crates/gpu/src/draw.rs#L2354-L2358)) to silently fail. Keeping both slots as root UAV descriptors restored all 3D geometry.
3. **Synthetic Test:** `pipeline::host::tests::mesh_scratch_uavs_stay_root_descriptors` (passed under Wine in `0.00s`).

### Changes & Ports Applied

- **Placed SRV/UAVs (`larp` `a398502`):** Rebuilds a slot when a view is recreated with the same normalized description and virtual address ([descriptor.rs](../../crates/gpu/src/descriptor.rs), [descriptor/host.rs](../../crates/gpu/src/descriptor/host.rs); test `placed_srv_and_uav_remake_slot_when_recreated_with_same_record`).
- **Snapshot Pool (`larp` `ed3d31d`):** 64 MiB cap in `give_back` and immediate discard of buffers > 64 MiB ([shadow.rs](../../crates/gpu/src/shadow.rs); test `snapshot_pool_caps_total_and_rejects_oversized_buffers`).
- **`texture_at` Cache (`larp` `1b3a83d`), Texture Budget & Retries:** Per-thread cache in `texture_at`, per-frame retry interval (`1000 / took` clamped to `4..=32`), and removal of the 4096 MiB cap in `shared_texture_headroom` ([resource.rs](../../crates/gpu/src/resource.rs), [draw.rs](../../crates/gpu/src/draw.rs); `refused_for_room` dropped from `1,025/pass` to `0`).
- **Selective RT Compilation:** `ray_only_skipped` skips `make::early` on raytracing-only compute pipelines ([pipeline.rs](../../crates/gpu/src/pipeline.rs)).
- **4-Slot Scratch Ring & Scoped UAV Barriers:** `shared_mesh_geometry_ring` (4 × 32 MiB) in [host.rs](../../crates/gpu/src/host.rs#L1378-L1405), `uav_barrier_for(Some(scratch))` in [indirect.rs](../../crates/gpu/src/indirect.rs#L758-L775), and per-draw rotation without a trailing barrier in `with_mesh_output` ([draw.rs](../../crates/gpu/src/draw.rs#L4607-L4652)). `self.host_roots[1] = 0` is preserved because `mesh_arguments` alters the compute root signature; not resetting `host_roots[1]` causes a `[gfxhub]` page fault. `EPHEMERAL_CARD_REHASH_RUNS` is enabled by default (`=0` to disable).
- **`mesh_vs` Optimization:** Early-out for degenerate triangles (`i0 == i1 || i1 == i2 || i0 == i2`) without loading vertex attributes, emitting `qNaN` (`0x7fc0_0000`) in `SV_Position` for guaranteed discard, plus vectorized `rawBufferLoad` (`mask = (1 << e.cols) - 1`) in [mesh_vs.rs](../../crates/shader/src/emit/mesh_vs.rs#L73-L145).
- **Scalar Heap Indices on AMD (`larp-amd` `f6954fc`, `96aa344`):** `heap_first_lane` (`EPHEMERAL_HEAP_FIRST_LANE=0|1`, enabled by default on AMD `0x1002` GPUs) applies `waveReadLaneFirst.i32` before `createHandleFromHeap` clamping when the index is not marked non-uniform ([shader.rs](../../crates/shader/src/emit/shader.rs), [lower.rs](../../crates/shader/src/emit/lower.rs), [mod.rs](../../crates/shader/src/emit/mod.rs), [host.rs](../../crates/gpu/src/host.rs)).
- **DirectStorage Fairness & Allocation Trims (`larp` `a9a94f5`):** `MAX_HOL_BYPASS = 4` in [dstorage.rs](../../crates/hle/src/modules/dstorage.rs) prevents head-of-line blocking of small reads behind large staging requests and lowers worker thread priority (`THREAD_PRIORITY_BELOW_NORMAL`), plus deferred `Vec::new()` in `State::tables` ([draw.rs](../../crates/gpu/src/draw.rs)) to avoid heap allocations when no indexed/half descriptors exist.
- **Lighting & Integer Atomics (`larp-amd` `0184c6d`, `254533d`):** `image_load` / `image_load_mip` consumed only as integers (`image_load_read_as_int`) emits `ElementType::U32` (`0x405`) + `textureLoad.i32` to avoid corrupting local shadow masks and tiled light grids, and heap-indexed buffer atomics use typed `R32_UINT` / `R32_SINT` (`0x105` / `0x104`) views when the stride table marks `VIEW_INTEGER` with stride 4 ([lower.rs](../../crates/shader/src/emit/lower.rs)).

### Reference Measurements & Verification

- **9-min run (`local/runs/20261206-164640-iM668W`):** RX 5500 (`Navi 14`), Wine + VKD3D-Proton, `mesh=false`, `EPHEMERAL_MESH_BATCHES=1`, `EPHEMERAL_CARD_PASS_TIME=0`.
  - **Visual:** Full prison 3D scene in `local/runs/20261206-164640-iM668W/frames/frame-6636.png`.
  - **Performance:** 22.2–30.4 FPS in transitions/video; **3.5–6.9 FPS** (typical **4.1–5.4 FPS**, `228.8 ms/frame`) in the dense 3D section with **5,816 draws/frame** and **25,347 mesh groups/frame**.
  - **Bottleneck breakdown:** GPU `162.9 ms` (`26.9 ms` GPU idle waiting for CPU), CPU `preparing` `59.7 ms` (`30–31 ms` in refreshes of `46–47` flushes over ~5,680 ranges with ~3,930 unchanged, `236–254` hash passes, `77–79` compare passes), `copying back` `33.1 ms` (`47.1 MB`).
- **Verification:** `cargo +stable fmt --check`, `cargo +stable test --locked` (12 passed), Wine test `hol_staging_allows_bounded_bypass_then_waits_for_drain`, and `cargo +stable clippy --locked --all-targets -- -D warnings` (Linux & `x86_64-pc-windows-msvc`) all passed with zero warnings.

### Fallback Stability & Memory Synchronization Notes (Dec 6, 2026)

- Two independent command lists can reuse the same geometry ring slot; `with_mesh_output` emits a UAV barrier on that scratch resource before overwriting it and between dispatch and draw.
- During mesh expansion, `roots_ref` reads graphics arguments directly instead of cloning vectors/constants per dispatch.
- Control run `20261206-170227-iL60Jd` (RX 5500, Wine + VKD3D-Proton `020fc9441762f67+`, `mesh=false`, 1 batch, memory timing probes on) recorded **13.9–15.7 FPS** and **429–488 draws/frame** in the "Consigue dinero ya" scene, with medians of `6.41 ms` in copies/scatter, `0.59 ms` in barrier + post-hash, and `5.47 ms` in comparisons.
- Historical diagnostics, per-page texture tracing (`EPHEMERAL_TEXTURE_TRACE`), TTPF overlay testing, and path translation (`G:\.\data\ttdb\...`) remain documented in [relevo-carga.md](../es/relevo-carga.md).
