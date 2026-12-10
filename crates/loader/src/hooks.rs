//! Opt-in compatibility hooks for known title builds.
//!
//! LOCAL: copied from vitutu1/victory-perf crates/victory-loader/src/hooks.rs, which ported it from
//! ZigZagBoi1/ScarlettPort (`runtime/victory`, GPL-3.0-or-later).
//! Only per-build offsets and short byte signatures live here (asset policy:
//! nothing of the title itself). Every hook checks the build's hash and the
//! exact bytes it replaces, and does nothing otherwise.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// First 16 hex digits of the BLAKE3 of the Series X 1.0.2.1 executable.
const BUILD_1_0_2_1: &str = "b99f876b74d4a77f";

/// Environment variable that turns the watchdog hook on.
pub(crate) const NO_WATCHDOG_ENV: &str = "EPHEMERAL_NO_WATCHDOG";

/// One code patch: `rva` must hold exactly `expect` before `new` is written.
struct Patch<'a> {
    what: &'static str,
    rva: usize,
    expect: &'a [u8],
    new: &'a [u8],
}

/// The title's watchdog thread ends the process on purpose when its main
/// thread has not advanced for about 30 one-second ticks. Two places do it:
/// the handler it calls (`mov dword ptr [0], imm32`) and, when the handler
/// returns or is unset, a fallback right after the call (`mov dword ptr [0],
/// 0; int3`). Jumping over the whole block returns the loop to its normal
/// path; the first patch makes the handler harmless if something else calls it.
const WATCHDOG: &[Patch<'static>] = &[
    Patch {
        what: "watchdog: skip the call and the fallback fault",
        rva: 0x2215c27,
        // mov rax, [rip + disp32] (the handler pointer)
        expect: &[0x48, 0x8B, 0x05, 0x1A, 0x07, 0xFA, 0x04],
        // jmp +0x18 (to the loop's normal continuation), then NOPs
        new: &[0xEB, 0x18, 0x90, 0x90, 0x90, 0x90, 0x90],
    },
    Patch {
        what: "watchdog: handler's deliberate fault",
        rva: 0x23cf683,
        expect: &[0xC7, 0x04, 0x25, 0, 0, 0, 0, 0x21, 0xD4, 0x8B, 0x4D],
        // an eleven-byte NOP
        new: &[0x66, 0x66, 0x2E, 0x0F, 0x1F, 0x84, 0, 0, 0, 0, 0],
    },
];

/// Applies the watchdog patches whose bytes match. Returns how many applied.
///
/// # Safety
/// `base` is the mapped image whose original BLAKE3 is `hash`, and no title
/// code is running yet.
pub(crate) unsafe fn disarm_watchdog(base: usize, hash: &blake3::Hash) -> usize {
    if !hash.to_hex().starts_with(BUILD_1_0_2_1) {
        return 0;
    }
    WATCHDOG
        .iter()
        // SAFETY: forwarded from this function's contract.
        .filter(|p| unsafe { apply(base, p) })
        .count()
}

/// Environment variable that pins the title's own upscaler's render scale
/// (`0.2..=1.0` of the output size). Testing lever, off by default.
pub(crate) const RENDER_SCALE_ENV: &str = "EPHEMERAL_RENDER_SCALE";
/// Environment variable that makes the title use its own temporal upscaler
/// on every console profile (Series S otherwise picks FSR).
pub(crate) const OWN_UPSCALER_ENV: &str = "EPHEMERAL_OWN_UPSCALER";

/// A patch whose bytes are computed at load time.
struct OwnedPatch {
    what: &'static str,
    rva: usize,
    expect: Vec<u8>,
    new: Vec<u8>,
}

/// The upscaler choice: `mov eax, 6` (own upscaler) then `cmovne eax, ecx`
/// (FSR when the profile asks for it). NOPing the cmovne keeps 6.
const OWN_UPSCALER: Patch<'static> = Patch {
    what: "upscaler: always the title's own",
    rva: 0x7e9426,
    expect: &[0x0F, 0x45, 0xC1],
    new: &[0x0F, 0x1F, 0x00],
};

/// FSR4 in this build requires a 1280x720 per-frame input. Only the
/// title's own temporal upscaler accepts a configurable render scale.
fn render_scale_patches(scale: f32) -> [OwnedPatch; 2] {
    [
        OwnedPatch {
            what: "render scale: own upscaler minimum",
            rva: 0x28f1e7e,
            expect: vec![0xAB, 0xAA, 0x2A, 0x3F],
            new: scale.to_le_bytes().to_vec(),
        },
        OwnedPatch {
            what: "render scale: own upscaler maximum = minimum",
            rva: 0x28f1e87,
            expect: vec![0xC5, 0xFA, 0x5F, 0x86, 0x90, 0, 0, 0],
            new: vec![0xC5, 0xFA, 0x10, 0x86, 0x90, 0, 0, 0],
        },
    ]
}

/// The scale `EPHEMERAL_RENDER_SCALE` asks for, if valid.
fn parse_scale(text: &str) -> Option<f32> {
    let v: f32 = text.trim().parse().ok()?;
    (0.2..=1.0).contains(&v).then_some(v)
}

/// Environment variable that scales ambient pedestrian density (`0.0..=1.5`).
pub(crate) const CROWD_SCALE_ENV: &str = "EPHEMERAL_CROWD_SCALE";
/// Environment variable that scales road and parked vehicle density (`0.0..=1.5`).
pub(crate) const TRAFFIC_SCALE_ENV: &str = "EPHEMERAL_TRAFFIC_SCALE";

const MAX_DENSITY_SCALE: f32 = 1.5;

/// Parses a density scale in `0.0..=1.5`.
fn parse_density_scale(text: &str) -> Option<f32> {
    let v: f32 = text.trim().parse().ok()?;
    (v.is_finite() && (0.0..=MAX_DENSITY_SCALE).contains(&v)).then_some(v)
}

struct DetourSpec<'a> {
    what: &'static str,
    rva: usize,
    entry: &'a [u8],
    rip_relative: &'a [usize],
}

static ORIG_PED_DESIRED_SCALE: AtomicUsize = AtomicUsize::new(0);
static ORIG_PED_DENSITY: AtomicUsize = AtomicUsize::new(0);
static ORIG_PED_SCENARIO_DENSITY: AtomicUsize = AtomicUsize::new(0);
static ORIG_VEHICLE_DENSITY: AtomicUsize = AtomicUsize::new(0);
static ORIG_VEHICLE_PARKED_DENSITY: AtomicUsize = AtomicUsize::new(0);

static HOOK_CROWD_CAP: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
static HOOK_CROWD: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
static HOOK_TRAFFIC: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

macro_rules! pop_density_hook {
    ($name:ident, $orig:ident, $scale:ident) => {
        #[unsafe(naked)]
        extern "C" fn $name() {
            core::arch::naked_asm!(
                "pushfq",
                "sub rsp, 0x20",
                "call qword ptr [rip + {orig}]",
                "vmulss xmm0, xmm0, dword ptr [rip + {scale}]",
                "add rsp, 0x20",
                "popfq",
                "ret",
                orig = sym $orig,
                scale = sym $scale,
            )
        }
    };
}

pop_density_hook!(
    ped_desired_scale_hook,
    ORIG_PED_DESIRED_SCALE,
    HOOK_CROWD_CAP
);
pop_density_hook!(ped_density_hook, ORIG_PED_DENSITY, HOOK_CROWD);
pop_density_hook!(
    ped_scenario_density_hook,
    ORIG_PED_SCENARIO_DENSITY,
    HOOK_CROWD
);
pop_density_hook!(vehicle_density_hook, ORIG_VEHICLE_DENSITY, HOOK_TRAFFIC);
pop_density_hook!(
    vehicle_parked_density_hook,
    ORIG_VEHICLE_PARKED_DENSITY,
    HOOK_TRAFFIC
);

/// Population density getter detours for Series X 1.0.2.1 (`b99f876b74d4a77f`).
/// Ported from `larp` (`origin/zeref/feat-crowd-traffic-draw-sliders`,
/// `crates/larp-game/src/hooks.rs` & `apps/larp/src/hooks.rs`, GPL-3.0-or-later).
const PED_DESIRED_SCALE: DetourSpec<'static> = DetourSpec {
    what: "population: ped desired scale",
    rva: 0x4_0580,
    entry: &[0x48, 0x83, 0xEC, 0x48, 0xC5, 0xF8, 0x29, 0x7C, 0x24, 0x30],
    rip_relative: &[],
};
const PED_DENSITY: DetourSpec<'static> = DetourSpec {
    what: "population: ped density",
    rva: 0x4ED_4F00,
    entry: &[0xC5, 0xFA, 0x10, 0x05, 0x78, 0x09, 0xF0, 0x01],
    rip_relative: &[4],
};
const PED_SCENARIO_DENSITY: DetourSpec<'static> = DetourSpec {
    what: "population: ped scenario density",
    rva: 0xE_9F40,
    entry: &[0xC5, 0xFA, 0x10, 0x05, 0x3C, 0xB9, 0xCE, 0x06],
    rip_relative: &[4],
};
const VEHICLE_DENSITY: DetourSpec<'static> = DetourSpec {
    what: "population: vehicle density",
    rva: 0x513_F300,
    entry: &[0xC5, 0xFA, 0x10, 0x05, 0x0C, 0x8A, 0x36, 0x05],
    rip_relative: &[4],
};
const VEHICLE_PARKED_DENSITY: DetourSpec<'static> = DetourSpec {
    what: "population: vehicle parked density",
    rva: 0x4F5_66A0,
    entry: &[0xC5, 0xFA, 0x10, 0x05, 0x78, 0x16, 0x55, 0x05],
    rip_relative: &[4],
};

/// Installs crowd and/or traffic density detours when [`CROWD_SCALE_ENV`] or
/// [`TRAFFIC_SCALE_ENV`] is set. Returns how many detours were placed.
///
/// # Safety
/// As `disarm_watchdog`.
pub(crate) unsafe fn population_levers(base: usize, hash: &blake3::Hash) -> usize {
    let crowd = std::env::var(CROWD_SCALE_ENV).ok();
    let traffic = std::env::var(TRAFFIC_SCALE_ENV).ok();
    if crowd.is_none() && traffic.is_none() {
        return 0;
    }
    if !hash.to_hex().starts_with(BUILD_1_0_2_1) {
        tracing::debug!("population levers: not the 1.0.2.1 executable; nothing patched");
        return 0;
    }
    let crowd_specs: [(&DetourSpec<'static>, usize, &AtomicUsize); 3] = [
        (
            &PED_DESIRED_SCALE,
            ped_desired_scale_hook as *const () as usize,
            &ORIG_PED_DESIRED_SCALE,
        ),
        (
            &PED_DENSITY,
            ped_density_hook as *const () as usize,
            &ORIG_PED_DENSITY,
        ),
        (
            &PED_SCENARIO_DENSITY,
            ped_scenario_density_hook as *const () as usize,
            &ORIG_PED_SCENARIO_DENSITY,
        ),
    ];
    let traffic_specs: [(&DetourSpec<'static>, usize, &AtomicUsize); 2] = [
        (
            &VEHICLE_DENSITY,
            vehicle_density_hook as *const () as usize,
            &ORIG_VEHICLE_DENSITY,
        ),
        (
            &VEHICLE_PARKED_DENSITY,
            vehicle_parked_density_hook as *const () as usize,
            &ORIG_VEHICLE_PARKED_DENSITY,
        ),
    ];
    let place_group = |specs: &[(&DetourSpec<'static>, usize, &AtomicUsize)]| -> usize {
        let mut placed = 0usize;
        for &(spec, hook, orig) in specs {
            // SAFETY: exact verified prologues in mapped image `base` before title execution.
            match unsafe {
                crate::detour::detour(base + spec.rva, spec.entry, spec.rip_relative, hook, orig)
            } {
                Ok(()) => {
                    tracing::info!(what = spec.what, "detour placed");
                    placed += 1;
                }
                Err(e) => tracing::warn!(what = spec.what, error = %e, "detour skipped"),
            }
        }
        placed
    };

    let mut applied = 0usize;
    if let Some(text) = crowd {
        match parse_density_scale(&text) {
            Some(scale) => {
                let placed = place_group(&crowd_specs);
                if placed == crowd_specs.len() {
                    HOOK_CROWD_CAP.store(scale.min(1.0).to_bits(), Ordering::Release);
                    HOOK_CROWD.store(scale.to_bits(), Ordering::Release);
                    applied += placed;
                } else {
                    HOOK_CROWD_CAP.store(1.0_f32.to_bits(), Ordering::Release);
                    HOOK_CROWD.store(1.0_f32.to_bits(), Ordering::Release);
                    tracing::warn!("{CROWD_SCALE_ENV}: crowd detours incomplete; locked at 1.0");
                }
            }
            None => tracing::warn!(text, "{CROWD_SCALE_ENV} wants a number in 0.0..=1.5"),
        }
    }
    if let Some(text) = traffic {
        match parse_density_scale(&text) {
            Some(scale) => {
                let placed = place_group(&traffic_specs);
                if placed == traffic_specs.len() {
                    HOOK_TRAFFIC.store(scale.to_bits(), Ordering::Release);
                    applied += placed;
                } else {
                    HOOK_TRAFFIC.store(1.0_f32.to_bits(), Ordering::Release);
                    tracing::warn!(
                        "{TRAFFIC_SCALE_ENV}: traffic detours incomplete; locked at 1.0"
                    );
                }
            }
            None => tracing::warn!(text, "{TRAFFIC_SCALE_ENV} wants a number in 0.0..=1.5"),
        }
    }
    applied
}

/// Environment variable that lowers the title's graphics quality fields to Low (`0`).
pub(crate) const LOW_GRAPHICS_ENV: &str = "EPHEMERAL_LOW_GRAPHICS";
/// Environment variable that scales object/grass detail distance (`0.2..=1.5`)
/// and raises small-object culling below `1.0`.
pub(crate) const DRAW_SCALE_ENV: &str = "EPHEMERAL_DRAW_SCALE";

static LOW_GRAPHICS_ON: AtomicBool = AtomicBool::new(false);
static DRAW_SCALE_BITS: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
static DRAW_SCALE_ACTIVE: AtomicBool = AtomicBool::new(false);
static BASE_DRAW_FIELDS: OnceLock<(f32, f32, f32)> = OnceLock::new();
static ORIG_SETTINGS_APPLY: AtomicUsize = AtomicUsize::new(0);

/// `frame_settings_mgr_apply(manager, settings, flag)` for Series X 1.0.2.1 (`b99f876b74d4a77f`).
/// Ported from `larp` (`origin/zeref/feat-crowd-traffic-draw-sliders`,
/// `crates/larp-game/src/{hooks,settings}.rs`, GPL-3.0-or-later).
const SETTINGS_APPLY_SPEC: DetourSpec<'static> = DetourSpec {
    what: "settings: frame_settings_mgr_apply",
    rva: 0x1D7_0C40,
    entry: &[
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
    ],
    rip_relative: &[],
};

const LOW_QUALITY_I32_OFFSETS: &[usize] = &[
    0x4a0, // directional_shadow_quality
    0x4a8, // global_illumination_quality
    0x4b4, // lighting_quality
    0x4b8, // local_shadow_quality
    0x4bc, // mirror_quality
    0x4c0, // particle_quality
    0x4c4, // reflection_quality
    0x4c8, // subsurface_scatter_quality
    0x4d0, // tessellation
    0x4d8, // volumetrics_quality
    0x4dc, // water_quality
    0x4f4, // alpha_transmission
    0x4f8, // bvh_quality
    0x508, // deepsurface_quality
    0x514, // fur_display_quality
    0x51c, // hair_gpu_memory_budget
    0x520, // hair_simulation_quality
];

const OFFSET_SCREEN_SPACE_SHADOW: usize = 0x50c;
const OFFSET_GRASS_LOD: usize = 0x518;
const OFFSET_OBJECT_DETAIL_DISTANCE: usize = 0x524;
const OFFSET_SMALL_CULL_THRESHOLD: usize = 0x55c;

fn parse_draw_scale(text: &str) -> Option<f32> {
    let v: f32 = text.trim().parse().ok()?;
    (v.is_finite() && (0.2..=1.5).contains(&v)).then_some(v)
}

unsafe fn apply_settings_block(block: *mut u8) {
    if block.is_null() {
        return;
    }
    if LOW_GRAPHICS_ON.load(Ordering::Acquire) {
        for &off in LOW_QUALITY_I32_OFFSETS {
            // SAFETY: `block` is the title's 0x6F8-byte settings block.
            unsafe { block.add(off).cast::<i32>().write_unaligned(0) };
        }
        // SAFETY: `directional_screen_space_shadow_quality` is `f32` at 0x50c.
        unsafe {
            block
                .add(OFFSET_SCREEN_SPACE_SHADOW)
                .cast::<f32>()
                .write_unaligned(0.0);
        }
    }
    if DRAW_SCALE_ACTIVE.load(Ordering::Acquire) {
        let scale = f32::from_bits(DRAW_SCALE_BITS.load(Ordering::Acquire));
        let &(base_grass, base_obj, base_cull) = BASE_DRAW_FIELDS.get_or_init(|| unsafe {
            (
                block.add(OFFSET_GRASS_LOD).cast::<f32>().read_unaligned(),
                block
                    .add(OFFSET_OBJECT_DETAIL_DISTANCE)
                    .cast::<f32>()
                    .read_unaligned(),
                block
                    .add(OFFSET_SMALL_CULL_THRESHOLD)
                    .cast::<f32>()
                    .read_unaligned(),
            )
        });
        // SAFETY: fields lie inside the 0x6F8-byte settings block.
        unsafe {
            block
                .add(OFFSET_GRASS_LOD)
                .cast::<f32>()
                .write_unaligned((base_grass * scale).max(0.05));
            block
                .add(OFFSET_OBJECT_DETAIL_DISTANCE)
                .cast::<f32>()
                .write_unaligned((base_obj * scale).max(0.05));
            if scale < 1.0 {
                let cull_mul = (1.0 / scale).clamp(1.0, 4.0);
                let cull = if base_cull > 0.0 {
                    base_cull * cull_mul
                } else {
                    cull_mul
                };
                block
                    .add(OFFSET_SMALL_CULL_THRESHOLD)
                    .cast::<f32>()
                    .write_unaligned(cull);
            }
        }
    }
}

extern "system" fn settings_applied_hook(manager: usize, settings: usize, flag: u32) -> u64 {
    // SAFETY: `settings` is the 0x6F8-byte block `frame_settings_mgr_apply` is about to apply.
    unsafe { apply_settings_block(settings as *mut u8) };
    // SAFETY: calling the original displaced function with its exact arguments.
    let original: extern "system" fn(usize, usize, u32) -> u64 =
        unsafe { std::mem::transmute(ORIG_SETTINGS_APPLY.load(Ordering::Acquire)) };
    original(manager, settings, flag)
}

/// Installs the settings-block detour when [`LOW_GRAPHICS_ENV`] or [`DRAW_SCALE_ENV`]
/// is enabled. Returns `1` if placed, `0` otherwise.
///
/// # Safety
/// As `disarm_watchdog`.
pub(crate) unsafe fn settings_levers(base: usize, hash: &blake3::Hash) -> usize {
    let low = std::env::var_os(LOW_GRAPHICS_ENV).is_some_and(|v| v != "0");
    let draw = std::env::var(DRAW_SCALE_ENV).ok();
    if !low && draw.is_none() {
        return 0;
    }
    if !hash.to_hex().starts_with(BUILD_1_0_2_1) {
        tracing::debug!("settings levers: not the 1.0.2.1 executable; nothing patched");
        return 0;
    }
    let draw_val = draw.as_deref().and_then(|t| {
        let parsed = parse_draw_scale(t);
        if parsed.is_none() {
            tracing::warn!(text = t, "{DRAW_SCALE_ENV} wants a number in 0.2..=1.5");
        }
        parsed
    });
    if !low && draw_val.is_none() {
        return 0;
    }
    LOW_GRAPHICS_ON.store(low, Ordering::Release);
    if let Some(scale) = draw_val {
        DRAW_SCALE_BITS.store(scale.to_bits(), Ordering::Release);
        DRAW_SCALE_ACTIVE.store(true, Ordering::Release);
    }
    // SAFETY: exact verified prologue in mapped image `base` before title execution.
    match unsafe {
        crate::detour::detour(
            base + SETTINGS_APPLY_SPEC.rva,
            SETTINGS_APPLY_SPEC.entry,
            SETTINGS_APPLY_SPEC.rip_relative,
            settings_applied_hook as *const () as usize,
            &ORIG_SETTINGS_APPLY,
        )
    } {
        Ok(()) => {
            tracing::info!(
                low_graphics = low,
                draw_scale = ?draw_val,
                "settings: frame_settings_mgr_apply detour placed"
            );
            1
        }
        Err(e) => {
            LOW_GRAPHICS_ON.store(false, Ordering::Release);
            DRAW_SCALE_ACTIVE.store(false, Ordering::Release);
            tracing::warn!(error = %e, "settings: frame_settings_mgr_apply detour skipped");
            0
        }
    }
}

/// Applies the resolution levers asked for in the environment
/// ([`RENDER_SCALE_ENV`], [`OWN_UPSCALER_ENV`]). Returns how many applied.
///
/// # Safety
/// As `disarm_watchdog`.
pub(crate) unsafe fn resolution_levers(base: usize, hash: &blake3::Hash) -> usize {
    let scale = std::env::var(RENDER_SCALE_ENV).ok();
    let own = std::env::var_os(OWN_UPSCALER_ENV).is_some_and(|v| v != "0");
    if scale.is_none() && !own {
        return 0;
    }
    // Every image the loader maps comes here (the title's DLLs too); only
    // the 1.0.2.1 executable has the patched places.
    if !hash.to_hex().starts_with(BUILD_1_0_2_1) {
        tracing::debug!("resolution levers: not the 1.0.2.1 executable; nothing patched");
        return 0;
    }
    let mut applied = 0;
    if own {
        // SAFETY: forwarded from this function's contract.
        applied += usize::from(unsafe { apply(base, &OWN_UPSCALER) });
    }
    if let Some(text) = scale {
        match parse_scale(&text) {
            Some(scale) => {
                // With the own upscaler forced, FSR is left as it is.
                for p in render_scale_patches(scale) {
                    let p = Patch {
                        what: p.what,
                        rva: p.rva,
                        expect: &p.expect,
                        new: &p.new,
                    };
                    // SAFETY: forwarded from this function's contract.
                    applied += usize::from(unsafe { apply(base, &p) });
                }
            }
            None => tracing::warn!(text, "{RENDER_SCALE_ENV} wants a number in 0.2..=1.0"),
        }
    }
    applied
}

/// # Safety
/// See `disarm_watchdog`.
unsafe fn apply(base: usize, p: &Patch<'_>) -> bool {
    let at = (base + p.rva) as *mut u8;
    // SAFETY: the offset is inside the mapped .text of this exact build.
    let now = unsafe { std::slice::from_raw_parts(at, p.expect.len()) };
    if now != p.expect || p.new.len() != p.expect.len() {
        tracing::warn!(
            what = p.what,
            "hook skipped: the bytes are not the expected ones"
        );
        return false;
    }
    let mut old = 0;
    // SAFETY: changing the protection of those bytes only, restored below.
    if unsafe { VirtualProtect(at as _, p.new.len(), PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        return false;
    }
    // SAFETY: writable now; the bytes are the ones checked above.
    unsafe {
        std::ptr::copy_nonoverlapping(p.new.as_ptr(), at, p.new.len());
        VirtualProtect(at as _, p.new.len(), old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as _, p.new.len());
    }
    tracing::info!(what = p.what, "hook applied");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_outside_the_floor_are_refused() {
        assert_eq!(parse_scale("0.5"), Some(0.5));
        assert_eq!(parse_scale(" 1 "), Some(1.0));
        assert_eq!(parse_scale("0.1"), None);
        assert_eq!(parse_scale("1.5"), None);
        assert_eq!(parse_scale("half"), None);
    }

    #[test]
    fn density_scales_outside_range_are_refused() {
        assert_eq!(parse_density_scale("0.0"), Some(0.0));
        assert_eq!(parse_density_scale("0.25"), Some(0.25));
        assert_eq!(parse_density_scale("1.5"), Some(1.5));
        assert_eq!(parse_density_scale("-0.1"), None);
        assert_eq!(parse_density_scale("1.6"), None);
        assert_eq!(parse_density_scale("NaN"), None);
    }

    #[test]
    fn draw_scales_outside_range_are_refused() {
        assert_eq!(parse_draw_scale("0.2"), Some(0.2));
        assert_eq!(parse_draw_scale("0.35"), Some(0.35));
        assert_eq!(parse_draw_scale("1.5"), Some(1.5));
        assert_eq!(parse_draw_scale("0.1"), None);
        assert_eq!(parse_draw_scale("1.6"), None);
        assert_eq!(parse_draw_scale("NaN"), None);
    }

    #[test]
    fn render_scale_leaves_the_fixed_fsr_configuration_intact() {
        for scale in [0.2_f32, 0.5, 2.0 / 3.0, 0.75, 1.0] {
            let patches = render_scale_patches(scale);
            assert_eq!(patches.each_ref().map(|p| p.rva), [0x28f1e7e, 0x28f1e87]);
            assert_eq!(patches[0].new, scale.to_le_bytes());
            assert!(patches.iter().all(|p| p.new.len() == p.expect.len()));
        }
    }
}
