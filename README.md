**English** | [Español](README-ES.md)

# Ephemeral

A Rust project for researching an Xbox Series runtime on PC. The initial target is native execution on Windows with D3D12 (also tested on Linux via Wine + VKD3D-Proton). `VIctory-xmem` and `victory-low-end` are the reference codebases. Gaby provides boot measurements and a local shader catalog.

The application is named **Ephemeral** and its executable is `Ephemeral`. It includes a custom PE32+ x64 inspector, a D3D12 probe, and catalog inspection. The `play` command runs the title inside the Ephemeral process using the integrated Rust engine. It uses a pre-extracted local game folder and runs with isolated networking.

## Usage

For a first run, follow the [Windows and Linux boot guide](docs/en/first-run.md). It includes the configuration tested on an RX 5500M, how to prepare a session from scratch, and how to recognize the 3D transition in the log.

Build with stable Rust and Cargo from the project root:

```text
cargo build --release
cargo run --release -- catalog inspect <directory>
cargo run --release -- catalog verify <directory>
cargo run --release -- image inspect <exe>
cargo run --release -- image stage <exe>
cargo run --release -- image prepare <exe>
cargo run --release -- image link-check <exe>
cargo run --release -- backend probe
cargo run --release -- backend copy-test
cargo run --release -- play <game-exe>
cargo run --release -- memory xmem-layout 1024 0x0c000000
cargo run --release -- memory copy-capacity 65280 65536
```

`inspect` reads the main and library indices and summarizes their stages, the compute mesh fallback path, and wave64 emulation. `verify` also checks that every module exists and that its bytes start with a SPIR-V header with a word-aligned size. Full program compilation and validation belong to the backend.

The `catalog` commands inspect an external SPIR-V catalog. `play` translates shaders to DXIL on the fly and maintains its own cache. See [booting from a fresh copy](docs/en/first-run.md) for Windows and Wine setup.

On Windows, Cargo outputs `target/release/Ephemeral.exe`. The D3D12 probe checks feature level `12_0` on the default adapter. BCPack tables can be pointed to with `EPHEMERAL_BCPACK_TABLES` from an external local path; the build does not embed them.

`image stage` places headers and sections at their virtual offsets and zero-fills bytes without file backing, accepting images up to 512 MiB into a data buffer. With `image prepare`, Ephemeral applies DIR64 relocations to a test base and lists imports with their IAT slots in a local buffer, also inspecting the TLS template and callbacks. On Windows, `image link-check` resolves system imports and links the IAT in memory only if all imports resolve. The diagnostic path inspects these separately; the `play` path uses the integrated engine's loader, shim linking, and thread startup.

`backend copy-test` uses a D3D12 copy queue, waits on a fence, and compares 4,096 bytes between an upload buffer and a readback buffer as a synthetic backend test.

## Documentation

- [Booting from a fresh copy](docs/en/first-run.md)
- [Boot decisions and evidence](docs/en/boot.md)
- [Load handoff and current status](docs/en/load-handoff.md)
- [Local engine references](docs/en/references.md)
- [Processes and environment variables](docs/en/variables-and-processes.md)
- [Agent guide](AGENTS.md)

Ephemeral is distributed under [GPL-3.0-or-later](LICENSE).
