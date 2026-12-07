# Ephemeral Handoff · Game Loading & Performance

## Current Progress & Status · December 6, 2026 (Afternoon)

**Status.** Geometry, characters, ground, lighting, and 3D textures all render completely on RX 5500 (`Navi 14`, Wine + VKD3D-Proton, `mesh=false`). What remains is reducing frame time in dense scenes (~5,800 draws/frame) to sustain a stable **>= 10 FPS** floor.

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

### Current Measurements & Verification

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
