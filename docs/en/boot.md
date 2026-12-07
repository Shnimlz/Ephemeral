# Ephemeral Boot Notes

## Initial Decisions

Ephemeral has its own Rust CLI. Preparation, diagnostic, and execution actions are implemented as subcommands. Native D3D12 on Windows is the primary backend target. `VIctory-xmem` and `victory-low-end` are the reference codebases ported under `GPL-3.0-or-later`. Ephemeral preserves its own CLI and interfaces. Every port records its provenance and changes in `docs/en/references.md`.

Gaby's local catalog collects metadata and SPIR-V modules. In Ephemeral it is used for shader inventory, identification, and comparison. D3D12 requires bytecode it accepts, such as DXIL; translation to that format is handled at runtime.

## Observations from Gaby

| Area | Evidence | Consequence for Ephemeral |
| --- | --- | --- |
| Mesh shaders | The RX 5500M lacked the Vulkan mesh shader extension. Gaby recorded direct and indirect dispatches via its compute path and kept preparing geometry during loading. | Separate adapter mesh capability from the compatibility path. Test mesh output and indirect arguments with synthetic geometry. |
| DirectStorage | The 720p test kept completing reads and reached 79,200 logged operations with zero errors, yet the world did not appear in captures. | Instrument read, decode, copy, and GPU visibility separately. Measure latency and progress in addition to error codes. |
| XDXR | During a BLAS build, the available alias range was 30,976 bytes while the builder requested 1,275,840. A repeat run hit the same kind of rejection on another BLAS. | Log original allocation size and GPU mapping size. Output requires verified contiguous backing and a lifetime compatible with its consumers. |
| Presentation | In Gaby, the last capture before device loss still showed the loading screen. In GTA-67 with VKD3D-Proton there was graphics activity and the plane compositor failed. | Measure world FPS with a scene capture and the draw count for that interval. Boot FPS is used to diagnose startup. |

## Early Runtime Tests

1. Implement a native D3D12 test with a synthetic shader, a triangle, and pixel readback to verify presentation.
2. Test a small mesh and an indirect dispatch with comparable results across the paths supported by the adapter.
3. Submit a synthetic read through the storage path into a GPU-verified buffer. Log I/O, decode, and copy.
4. Measure the first confirmed world frame using the catalog and the user's local files.

## Diagnostic Breakpoint Continuation

`EPHEMERAL_SKIP_INT3=1 ./local/play.sh` allows continuing once past the `int3` in the lookup at RVA `0x3e42541`, only for the verified revision of the executable. The runtime logs `int3_skipped` with the searched key. The null lookup result is preserved and the game still receives subsequent breakpoints. This mode is disabled by default.
