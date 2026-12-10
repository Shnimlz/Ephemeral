//! Host pipelines are made by workers, not by the title thread that first
//! records a draw with them. Translating a shader and the host driver's
//! compile take from milliseconds to seconds each (structurisation of the
//! biggest compute programs ~0.4 s, some driver compiles 3.4 s), and
//! the title's first world frame wants over 1,200 new pipelines: made
//! on its recording threads, that frame took more than 30 s and the
//! title's GPU watchdog ended the run (decision 0007, "Pipelines made off
//! the title's threads").
//!
//! A first use queues the pipeline and waits for it within a budget per
//! frame, so the cheap ones (menus, one-off passes such as a colour-grading
//! bake) are there at once as before; past the budget a draw or dispatch
//! whose pipeline is not ready is dropped, as an untranslated one is.
//!
//! The default budget is half a second per title frame for the first
//! [`WARMUP_FRAMES`] (boot and one-shot init passes compile reliably), then
//! [`STEADY_MS`]: half a second in every frame that met a new pipeline made
//! the intro and menus stutter while a cold library was filled. A pass the
//! title runs only once and whose pipeline takes longer is lost.
//! Passes over the
//! screen (no vertex input, no depth) have workers and a longer budget of
//! their own ([`screen_budget`]): the title fills its lighting tables with
//! such draws once, at the world's first frame, and behind a world's worth of
//! pipelines they were dropped; that run had no lamps and no diffuse light to
//! its end (run textures-d2, the first after a new translation; Belobug
//! 18e57db8 found the same).
//! Every compute pipeline is started when the title creates it, so the
//! workers have usually made it by its first dispatch.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::Shader;
use super::host::{GraphicsState, HostPipeline};

/// What a host pipeline is made from, and the host pipeline once made.
pub(crate) struct Pending {
    shaders: Vec<Arc<Shader>>,
    pub(crate) graphics: Option<Box<GraphicsState>>,
    queue_state: AtomicU8,
    made: OnceLock<Option<HostPipeline>>,
    compiling: AtomicBool,
    /// What identifies it across runs (shader containers and state), and
    /// whether a draw or dispatch has requested it yet.
    key: String,
    used: AtomicBool,
    /// A pass over the screen ([`GraphicsState::screen_pass`]).
    screen: bool,
    /// One of the title's culling programs ([`Pending::culls`]).
    culls: OnceLock<bool>,
    /// First title frame in which a recording thread waited on this pipeline
    /// (`u64::MAX`: never waited yet). Caps waiting to one frame per pipeline
    /// so a slow or hung shader compiles asynchronously without stalling every
    /// subsequent frame for the full wait budget.
    waited_frame: AtomicU64,
    /// The last title frame a draw asked for it and found it not made
    /// ([`newest`]).
    asked_frame: AtomicU64,
}

// SAFETY: D3D12 objects are free-threaded; the graphics state (whose input
// elements point into its own names) is only read after creation.
unsafe impl Send for Pending {}
// SAFETY: as above.
unsafe impl Sync for Pending {}

impl Pending {
    pub(crate) fn new(shaders: Vec<Arc<Shader>>, graphics: Option<Box<GraphicsState>>) -> Pending {
        let mut key = blake3::Hasher::new();
        for s in &shaders {
            key.update(s.stage.as_bytes());
            key.update(s.hash.as_bytes());
        }
        key.update(
            graphics
                .as_ref()
                .map(|g| g.describe())
                .unwrap_or_default()
                .as_bytes(),
        );
        Pending {
            // A mesh pipeline has no vertex inputs, so it looked like a pass over
            // the screen and took its 10 s budget (RAZDA4A-XEN 61678c50, B11).
            screen: graphics.as_ref().is_some_and(|g| g.screen_pass())
                && shaders.iter().all(|s| s.stage != "mesh"),
            shaders,
            graphics,
            queue_state: AtomicU8::new(NOT_QUEUED),
            asked_frame: AtomicU64::new(0),
            made: OnceLock::new(),
            compiling: AtomicBool::new(false),
            key: key.finalize().to_hex()[..32].to_owned(),
            used: AtomicBool::new(false),
            waited_frame: AtomicU64::new(u64::MAX),
            culls: OnceLock::new(),
        }
    }

    /// One of the title's culling programs (`BatchCull`, `CullMeshlets`,
    /// `DepthPyramid`, `HiZ`, `Hzb`, `ResetCount` in their containers):
    /// a dropped one leaves stale counts and trees and objects vanish.
    /// Always waited for in full (ported from `victory-rx580` `533901a`).
    pub(crate) fn culls(&self) -> bool {
        *self.culls.get_or_init(|| {
            const NAMES: [&[u8]; 6] = [
                b"BatchCull",
                b"CullMeshlets",
                b"DepthPyramid",
                b"HiZ",
                b"Hzb",
                b"ResetCount",
            ];
            self.shaders.iter().any(|s| {
                NAMES
                    .iter()
                    .any(|n| s.container.windows(n.len()).any(|w| w == *n))
            })
        })
    }

    pub(super) fn key(&self) -> &str {
        &self.key
    }

    /// A compute pipeline: one program, of the compute stage.
    fn compute(&self) -> bool {
        matches!(self.shaders.as_slice(), [cs] if cs.stage == "compute")
    }

    fn make(&self) {
        if self.made.get().is_some() {
            return;
        }
        if self.compiling.swap(true, Ordering::AcqRel) {
            let (lock, done) = &DONE;
            let held = lock.lock().unwrap_or_else(|e| e.into_inner());
            let _wait = done
                .wait_while(held, |_| self.made.get().is_none())
                .unwrap_or_else(|e| e.into_inner());
            return;
        }

        let trace = std::env::var("EPHEMERAL_PIPELINE_TRACE").ok();
        // Serializes the trace's writes: workers otherwise interleave lines.
        static TRACE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        if let Some(path) = &trace {
            use std::io::Write;
            let _trace = TRACE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let shaders: Vec<String> = self
                    .shaders
                    .iter()
                    .map(|s| format!("{} {}", s.stage, s.hash))
                    .collect();
                let _ = writeln!(f, "start\t{}\t{}", self.key, shaders.join(","));
            }
        }
        let began = Instant::now();
        let made = HostPipeline::new(&self.shaders, self.graphics.as_deref());
        self.publish(made);
        super::library::note_time(&self.key, began.elapsed().as_millis() as u64);
        if let Some(path) = &trace {
            use std::io::Write;
            let _trace = TRACE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(f, "end\t{}", self.key);
            }
        }
    }

    fn publish(&self, made: Option<HostPipeline>) {
        let (lock, done) = &DONE;
        let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.made.set(made);
        done.notify_all();
    }
}

/// Why a pipeline has no host pipeline (diagnostics): its shaders that do
/// not translate, else "refused" or "being made"; `None` if it has one.
#[cfg(feature = "diagnostics")]
pub(crate) fn missing(p: &Pending) -> Option<String> {
    match p.made.get() {
        Some(Some(_)) => None,
        None => Some("being made".into()),
        Some(None) => {
            let failed: Vec<String> = p
                .shaders
                .iter()
                .filter(|s| matches!(s.translated.get(), Some(None)))
                .map(|s| format!("{} {}", s.stage, s.hash))
                .collect();
            Some(if failed.is_empty() {
                format!("refused {:?}", p.shaders)
            } else {
                failed.join(" + ")
            })
        }
    }
}

/// The hashes of the shaders `p` is made of.
pub(crate) fn hashes(p: &Pending) -> String {
    let hashes: Vec<&str> = p.shaders.iter().map(|s| s.hash.as_str()).collect();
    hashes.join("+")
}

/// Signalled whenever a worker has made a pipeline.
static DONE: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

/// Title frames that get [`WARMUP_MS`] of waiting.
const WARMUP_FRAMES: u64 = 60;
const WARMUP_MS: u64 = 500;
/// Waiting per frame after the warm-up frames.
const STEADY_MS: u64 = 8;

/// Waiting allowed in title frame `frame`, over all threads;
/// `EPHEMERAL_PIPELINE_WAIT_MS` sets it for every frame.
fn wait_budget(frame: u64) -> Duration {
    static BUDGET: OnceLock<Option<Duration>> = OnceLock::new();
    let set = *BUDGET.get_or_init(|| {
        let millis = std::env::var("EPHEMERAL_PIPELINE_WAIT_MS")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok());
        tracing::info!(
            ?millis,
            "host pipeline wait budget per frame (none: {WARMUP_MS} ms, then {STEADY_MS} ms)"
        );
        millis.map(Duration::from_millis)
    });
    set.unwrap_or(Duration::from_millis(if frame < WARMUP_FRAMES {
        WARMUP_MS
    } else {
        STEADY_MS
    }))
}

/// As [`wait_budget`], for passes over the screen (`EPHEMERAL_SCREEN_WAIT_MS`,
/// 10 s; 0: like the others). Below the title's 30 s watchdog.
fn screen_budget() -> Duration {
    static BUDGET: OnceLock<Duration> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let millis = std::env::var("EPHEMERAL_SCREEN_WAIT_MS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(10_000);
        Duration::from_millis(millis)
    })
}

/// In the world (`frame >= WARMUP_FRAMES`), what a screen pass not made yet
/// is waited for (`EPHEMERAL_LASTING_LIVE_WAIT_MS`, default 50 ms; `10000`:
/// same as [`screen_budget`]). Avoids 4-10 s freezes on new screen pipelines
/// once in the world (ported from `victory-rx580` `533901a`).
fn lasting_live_wait() -> Duration {
    static BUDGET: OnceLock<Duration> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let millis = std::env::var("EPHEMERAL_LASTING_LIVE_WAIT_MS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(50);
        Duration::from_millis(millis)
    })
}

/// Whether passes over the screen go before the others.
fn screens_first() -> bool {
    !screen_budget().is_zero()
}

/// Pipelines queued and not made yet.
static WAITING: AtomicU64 = AtomicU64::new(0);

/// Pipelines queued and not made yet (for the frame line).
pub(crate) fn waiting() -> u64 {
    WAITING.load(Ordering::Relaxed)
}

/// The host pipeline if it is made (or is made within the frame's budget);
/// queues it on first use.
pub(crate) fn ready(p: &Arc<Pending>) -> Option<&HostPipeline> {
    // A still-pending pipeline was requested by the title too. Prewarm it
    // on the next launch, even if this run never got to use it.
    if !p.used.load(Ordering::Relaxed) && !p.used.swap(true, Ordering::Relaxed) {
        super::library::note_used(&p.key);
    }
    if p.made.get().is_none() {
        let frame = crate::frame::current();
        p.asked_frame.store(frame, Ordering::Relaxed);
        start(p, REQUESTED);
        if p.culls() || (p.compute() && compute_waits() && compute_room(frame)) {
            // Made here, or waited for while a worker makes it.
            let began = Instant::now();
            p.make();
            compute_spent(frame, began.elapsed());
            return p.made.get()?.as_ref();
        }
        let first = match p.waited_frame.compare_exchange(
            u64::MAX,
            frame,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => frame,
            Err(f) => f,
        };
        if first == frame {
            wait(p, frame);
        }
    }
    p.made.get()?.as_ref()
}

/// Whether a dispatch waits for its compute pipeline until it is made,
/// whatever the frame's budget; a draw still waits within the budget and is
/// dropped while its pipeline is not there. A dropped draw is drawn again
/// next frame; a dropped dispatch may not be: the title runs some compute
/// passes once, when a scene changes, and what they leave is read for as
/// long as the scene lasts (upstream 8d5f456, run 195).
/// On by default; `EPHEMERAL_PIPELINE_COMPUTE_WAIT=0`: within the budget.
fn compute_waits() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("EPHEMERAL_PIPELINE_COMPUTE_WAIT").is_none_or(|v| v != "0"))
}

/// What one frame's dispatches wait for their compute pipelines in all
/// before the rest wait within the budget (`EPHEMERAL_PIPELINE_COMPUTE_WAIT_MS`).
fn compute_waits_most() -> Duration {
    static MOST: OnceLock<Duration> = OnceLock::new();
    *MOST.get_or_init(|| {
        let millis = std::env::var("EPHEMERAL_PIPELINE_COMPUTE_WAIT_MS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(3000);
        Duration::from_millis(millis)
    })
}

/// The frame [`compute_spent`] counts for, and what its dispatches waited
/// for their compute pipelines so far.
static COMPUTE_SPENT: Mutex<(u64, Duration)> = Mutex::new((u64::MAX, Duration::ZERO));

/// Whether a dispatch of `frame` may still wait for its compute pipeline
/// until it is made: a frame waits at most [`compute_waits_most`] for all of
/// them together, then within the ordinary budget. On a first run, with
/// nothing in the pipeline library, one prologue frame made dozens of
/// compute programs one after the other for over 30 s, and the title's own
/// watchdog ends the game when its frames stop that long (the access
/// violation at `+0x23cf683`; upstream 88244e8d).
fn compute_room(frame: u64) -> bool {
    let mut spent = COMPUTE_SPENT.lock().unwrap_or_else(|e| e.into_inner());
    if spent.0 != frame {
        *spent = (frame, Duration::ZERO);
    }
    spent.1 < compute_waits_most()
}

/// `took` was waited by a dispatch of `frame` for its compute pipeline.
fn compute_spent(frame: u64, took: Duration) {
    let mut spent = COMPUTE_SPENT.lock().unwrap_or_else(|e| e.into_inner());
    if spent.0 != frame {
        *spent = (frame, Duration::ZERO);
    }
    spent.1 += took;
    if spent.1 >= compute_waits_most() && spent.1 - took < compute_waits_most() {
        tracing::info!(
            frame,
            waited_ms = spent.1.as_millis() as u64,
            "compute pipelines: this frame waited its most for them; the rest are made by the workers"
        );
    }
}

/// The host pipeline if it is made; otherwise queues it (on first use) and
/// returns `None` at once, for a draw that has another pipeline to fall back
/// on meanwhile.
pub(crate) fn made_or_start(p: &Arc<Pending>) -> Option<&HostPipeline> {
    if !p.used.load(Ordering::Relaxed) && !p.used.swap(true, Ordering::Relaxed) {
        super::library::note_used(&p.key);
    }
    match p.made.get() {
        Some(made) => made.as_ref(),
        None => {
            start(p, REQUESTED);
            None
        }
    }
}

/// Makes `p` on this thread if it is not made yet (waiting for a worker
/// that is making it); whether it has a host pipeline.
pub(crate) fn now(p: &Arc<Pending>) -> bool {
    p.make();
    p.made.get().is_some_and(|made| made.is_some())
}

/// At the title's creation of a pipeline: starts it at once if an earlier
/// run drew with it (during loading, so the world's first frames find it),
/// and every compute pipeline: its first dispatch waits for it, and a frame
/// that first dispatches hundreds of them (the world's) waited minutes.
pub(crate) fn early(p: &Arc<Pending>) {
    if !p.shaders.is_empty() && (p.compute() || super::library::wanted_early(&p.key)) {
        super::library::EARLY.fetch_add(1, Ordering::Relaxed);
        start(p, EARLY);
    }
}

/// Whether the frame's budget is one for all threads together: a thread
/// that waits takes what is left of it and gives back what it did not
/// use. Counted only when a wait had ended, the budget was one per thread:
/// each of the title's five recording threads began its first wait of a
/// frame with nothing counted yet and waited the whole half second, 2.5 s
/// of waiting in every frame in which pipelines were being made (runs
/// 34-49: "2504 ms waiting for pipelines" in each such frame).
/// On by default; `EPHEMERAL_PIPELINE_WAIT_SHARED=0` counts as before.
fn shared_budget() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("EPHEMERAL_PIPELINE_WAIT_SHARED").is_none_or(|v| v != "0"))
}

/// Waits for `p` while frame `frame` has budget left.
fn wait(p: &Pending, frame: u64) {
    let screen = p.screen && screens_first();
    let budget = if screen {
        if frame < WARMUP_FRAMES || p.culls() {
            screen_budget()
        } else {
            screen_budget().min(lasting_live_wait())
        }
    } else {
        wait_budget(frame)
    };
    if budget.is_zero() {
        return;
    }
    // The frame the budget belongs to, and what was waited of it (or is
    // taken by a thread waiting now); of the passes over the screen too.
    static SPENT: [Mutex<(u64, Duration)>; 2] =
        [const { Mutex::new((u64::MAX, Duration::ZERO)) }; 2];
    let spent_of = &SPENT[usize::from(screen)];
    let shared = shared_budget();
    let left = {
        let mut spent = spent_of.lock().unwrap_or_else(|e| e.into_inner());
        if spent.0 != frame {
            *spent = (frame, Duration::ZERO);
        }
        let left = budget.saturating_sub(spent.1);
        if shared {
            spent.1 += left;
        }
        left
    };
    if left.is_zero() {
        return;
    }
    let started = Instant::now();
    let (lock, done) = &DONE;
    let mut held = lock.lock().unwrap_or_else(|e| e.into_inner());
    while p.made.get().is_none() {
        let rest = left.saturating_sub(started.elapsed());
        if rest.is_zero() {
            break;
        }
        held = done
            .wait_timeout(held, rest)
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
    drop(held);
    let waited = started.elapsed().min(left);
    if screen && waited > Duration::from_millis(500) {
        tracing::info!(
            ms = waited.as_millis() as u64,
            made = p.made.get().is_some(),
            shaders = ?p.shaders,
            "a pass over the screen was waited for (EPHEMERAL_SCREEN_WAIT_MS=0: dropped past half a second a frame)"
        );
    }
    {
        let mut spent = spent_of.lock().unwrap_or_else(|e| e.into_inner());
        // A frame that began meanwhile has its own budget.
        if spent.0 == frame {
            if shared {
                spent.1 = spent.1.saturating_sub(left - waited);
            } else {
                spent.1 += waited;
            }
        }
    }
    #[cfg(feature = "diagnostics")]
    crate::copystat::add(
        crate::copystat::C::PipelineWaitUs,
        started.elapsed().as_micros() as u64,
    );
}

const NOT_QUEUED: u8 = 0;
const EARLY: u8 = 1;
const REQUESTED: u8 = 2;
const MAKING: u8 = 3;
const MAKING_EARLY: u8 = 4;
const MAKING_SLOW: u8 = 5;

/// How many workers may make pipelines at once that are known to take long
/// and that no draw has asked for: a quarter of them. On a fresh cache (a
/// change of the translator or the driver) the early list begins with
/// programs that take tens of seconds each: all 16 workers were in them
/// through the whole of the title's loading, 97 pipelines made in 20 s, and
/// the first minute and a half of the world ran at 0.5 to 1.6 s a frame,
/// dropping up to 2,900 draws a frame (run shaders-1).
/// `EPHEMERAL_PIPELINE_SLOW=0`: in the order the title creates them, as before.
fn slow_limit() -> usize {
    static LIMIT: OnceLock<usize> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        if std::env::var_os("EPHEMERAL_PIPELINE_SLOW").is_some_and(|v| v == "0") {
            usize::MAX
        } else {
            (worker_count(
                None,
                std::thread::available_parallelism().map_or(2, |n| n.get()),
            ) / 4)
                .max(1)
        }
    })
}

struct Queue {
    /// Requested passes over the screen: before all others, and the only ones
    /// [`SCREEN_WORKERS`] take.
    screen: VecDeque<Arc<Pending>>,
    /// Previously requested PSOs, ahead of speculative work at creation.
    warm: VecDeque<Arc<Pending>>,
    early: VecDeque<Arc<Pending>>,
    /// Those of the early ones known to take long, and how many of them are
    /// being made ([`slow_limit`]).
    slow: VecDeque<Arc<Pending>>,
    slow_now: usize,
    early_now: usize,
    requested: VecDeque<Arc<Pending>>,
}

impl Queue {
    const fn new() -> Self {
        Self {
            screen: VecDeque::new(),
            warm: VecDeque::new(),
            early: VecDeque::new(),
            slow: VecDeque::new(),
            slow_now: 0,
            early_now: 0,
            requested: VecDeque::new(),
        }
    }

    /// Queues an unrequested pipeline or promotes one queued at creation.
    /// Returns whether it is new to the queue, or `None` if nothing changed.
    fn push(&mut self, p: &Arc<Pending>, priority: u8) -> Option<bool> {
        self.push_as(
            p,
            priority,
            priority == EARLY && super::library::was_used(&p.key),
            priority == EARLY && slow_limit() != usize::MAX && super::library::slow(&p.key),
        )
    }

    fn push_as(&mut self, p: &Arc<Pending>, priority: u8, used: bool, slow: bool) -> Option<bool> {
        let prev = p.queue_state.load(Ordering::Relaxed);
        if prev >= priority {
            return None;
        }
        p.queue_state.store(priority, Ordering::Relaxed);
        if priority == REQUESTED && p.screen && screens_first() {
            self.screen.push_back(p.clone());
        } else if priority == REQUESTED {
            self.requested.push_back(p.clone());
        } else if slow {
            self.slow.push_back(p.clone());
        } else if used {
            self.warm.push_back(p.clone());
        } else {
            self.early.push_back(p.clone());
        }
        Some(prev == NOT_QUEUED)
    }

    fn pop(
        &mut self,
        screens_only: bool,
        slow_limit: usize,
        textures_first: bool,
    ) -> Option<Arc<Pending>> {
        // An early entry can have been promoted and claimed already.
        let unclaimed = |list: &mut VecDeque<Arc<Pending>>| {
            std::iter::from_fn(|| list.pop_front())
                .find(|p| p.queue_state.load(Ordering::Relaxed) == EARLY)
        };
        let (p, state) = if let Some(p) = self.screen.pop_front() {
            (p, MAKING)
        } else if screens_only {
            return None;
        } else if let Some(p) = newest(&mut self.requested) {
            (p, MAKING)
        } else if textures_first && self.early_now != 0 {
            return None;
        } else if let Some(p) = unclaimed(&mut self.warm).or_else(|| unclaimed(&mut self.early)) {
            self.early_now += 1;
            (p, MAKING_EARLY)
        } else if self.slow_now < slow_limit {
            let p = unclaimed(&mut self.slow)?;
            self.early_now += 1;
            self.slow_now += 1;
            (p, MAKING_SLOW)
        } else {
            return None;
        };
        p.queue_state.store(state, Ordering::Relaxed);
        Some(p)
    }

    fn release_early(&mut self, state: u8) {
        self.early_now -= 1;
        if state == MAKING_SLOW {
            self.slow_now -= 1;
        }
    }
}

/// By default: of the requested pipelines, the first
/// one a draw of this frame or the one before asked for, else the oldest.
/// In the order asked alone, a cold library had the world's requests waiting
/// 10 to 175 s behind requests of scenes the title had already left, and the
/// frame on screen got none of its own until those were made. Set to 0 for the
/// order asked, as before.
fn now_first() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("EPHEMERAL_PIPELINE_NOW_FIRST").is_none_or(|v| v != "0"))
}

fn newest(list: &mut VecDeque<Arc<Pending>>) -> Option<Arc<Pending>> {
    if !now_first() {
        return list.pop_front();
    }
    let since = crate::frame::current().saturating_sub(1);
    let at = list
        .iter()
        .position(|p| p.asked_frame.load(Ordering::Relaxed) >= since);
    match at {
        Some(at) => list.remove(at),
        None => list.pop_front(),
    }
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue::new());
static AVAILABLE: Condvar = Condvar::new();
static TEXTURES_FIRST: AtomicBool = AtomicBool::new(false);

/// While textures can be uploaded and have a backlog, limit speculative
/// compilation to one worker. Requested pipelines always keep priority.
pub(crate) fn texture_pressure(active: bool) {
    if TEXTURES_FIRST.load(Ordering::Relaxed) == active {
        return;
    }
    let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if TEXTURES_FIRST.swap(active, Ordering::Relaxed) != active {
        tracing::info!(active, "texture backlog limits speculative pipelines");
        if !active {
            AVAILABLE.notify_all();
        }
    }
}

/// Start or promote work for a draw without waiting behind the entire early
/// list. Queue changes and worker claims happen under the same lock.
fn start(p: &Arc<Pending>, priority: u8) {
    // A skipped pipeline is never made (its draws are dropped): a few hang
    // the driver's compiler and would hold the queue.
    if super::creates_skipped(&p.shaders) {
        return;
    }
    if p.queue_state.load(Ordering::Relaxed) >= priority {
        return;
    }
    if !workers() {
        if p.queue_state.swap(MAKING, Ordering::Relaxed) == NOT_QUEUED {
            p.make();
        }
        return;
    }
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(new) = queue.push(p, priority) {
        if new {
            PEAK.fetch_max(
                WAITING.fetch_add(1, Ordering::Relaxed) + 1,
                Ordering::Relaxed,
            );
        }
        // (One woken could be a worker that takes passes over the screen
        // alone: it would leave the pipeline to nobody.)
        AVAILABLE.notify_all();
    }
}

/// Workers that make passes over the screen alone, besides the others.
const SCREEN_WORKERS: usize = 2;

fn next(screens_only: bool) -> Arc<Pending> {
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(p) = queue.pop(
            screens_only,
            slow_limit(),
            TEXTURES_FIRST.load(Ordering::Relaxed),
        ) {
            return p;
        }
        queue = AVAILABLE.wait(queue).unwrap_or_else(|e| e.into_inner());
    }
}

/// Stack of each pipeline worker: room for the driver's shader compiler,
/// which runs on it (reserved address space; committed only as used).
fn pipeline_stack() -> usize {
    static SIZE: OnceLock<usize> = OnceLock::new();
    *SIZE.get_or_init(|| {
        #[cfg(windows)]
        let default_mib =
            crate::host::pipeline_stack_mib_default(crate::host::total_physical_ram());
        #[cfg(not(windows))]
        let default_mib = 64;
        let mib = std::env::var("EPHEMERAL_PIPELINE_STACK_MIB")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|value| (2..=128).contains(value))
            .unwrap_or(default_mib);
        mib << 20
    })
}

/// How many workers make pipelines: `asked` (`EPHEMERAL_PIPELINE_WORKERS`, 1 to
/// 64), else half the logical processors, 2 to 8. They run below the
/// title's own threads, and a cold cache queues hundreds at once.
fn worker_count(asked: Option<usize>, processors: usize) -> usize {
    match asked {
        Some(n) => n.clamp(1, 64),
        None => (processors / 2).clamp(2, 8),
    }
}

/// A live worker and the queue entry it owns. This lock is never held
/// when calling the shader translator or the driver's compiler.
struct Worker {
    thread: std::thread::JoinHandle<()>,
    active: Arc<Mutex<Option<Arc<Pending>>>>,
    screens_only: bool,
}

fn spawn_worker(slot: usize, screens_only: bool) -> std::io::Result<Worker> {
    let active = Arc::new(Mutex::new(None));
    let job = active.clone();
    let thread = std::thread::Builder::new()
        .name(format!("ephemeral-pipelines-{slot}"))
        .stack_size(pipeline_stack())
        .spawn(move || {
            let lowest = !screens_only
                && std::env::var_os("EPHEMERAL_PIPELINE_LOWEST").is_none_or(|v| v != "0");
            // SAFETY: a plain call on our own thread.
            unsafe {
                use windows::Win32::System::Threading::*;
                let priority = if lowest {
                    THREAD_PRIORITY_LOWEST
                } else {
                    THREAD_PRIORITY_BELOW_NORMAL
                };
                let _ = SetThreadPriority(GetCurrentThread(), priority);
            }
            loop {
                let p = next(screens_only);
                *job.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.clone());
                p.make();
                job.lock().unwrap_or_else(|e| e.into_inner()).take();
                if finished(&p) {
                    drained();
                } else {
                    super::library::save(false);
                }
            }
        })?;
    Ok(Worker {
        thread,
        active,
        screens_only,
    })
}

fn finished(p: &Pending) -> bool {
    let state = p.queue_state.swap(MAKING, Ordering::Relaxed);
    if matches!(state, MAKING_EARLY | MAKING_SLOW) {
        let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        queue.release_early(state);
        if state == MAKING_SLOW || TEXTURES_FIRST.load(Ordering::Relaxed) {
            AVAILABLE.notify_all();
        }
    }
    WAITING.fetch_sub(1, Ordering::Relaxed) == 1
}

fn worker_ended(worker: &Worker) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    // SAFETY: JoinHandle owns a live Windows thread handle, including if
    // the thread exited through native code without running Rust cleanup.
    unsafe { WaitForSingleObject(worker.thread.as_raw_handle() as _, 0) == WAIT_OBJECT_0 }
}

fn recover_worker(worker: &Worker) {
    let active = worker
        .active
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(p) = active {
        tracing::warn!(key = %p.key, shaders = ?p.shaders, "pipeline worker exited while compiling");
        p.publish(None);
        finished(&p);
    }
}

fn watch_workers(mut pool: Vec<Worker>, mut slot: usize) {
    // Bound replacement attempts if a broken compiler keeps killing the pool.
    let limit = slot + 64;
    loop {
        std::thread::sleep(Duration::from_millis(100));
        let mut index = 0;
        while index < pool.len() {
            if !worker_ended(&pool[index]) {
                index += 1;
                continue;
            }
            let worker = pool.swap_remove(index);
            recover_worker(&worker);
            if slot < limit {
                match spawn_worker(slot, worker.screens_only) {
                    Ok(worker) => {
                        pool.push(worker);
                        tracing::info!(slot, "replaced pipeline worker");
                    }
                    Err(error) => tracing::warn!(%error, "could not replace pipeline worker"),
                }
                slot += 1;
            } else {
                tracing::error!("pipeline worker replacement limit reached");
            }
        }
        if pool.is_empty() {
            return;
        }
    }
}

/// Starts the workers and watches their native thread handles.
fn workers() -> bool {
    static RUNNING: OnceLock<bool> = OnceLock::new();
    *RUNNING.get_or_init(|| {
        let workers = worker_count(
            std::env::var("EPHEMERAL_PIPELINE_WORKERS")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            std::thread::available_parallelism().map_or(2, |n| n.get()),
        );
        let screens = if screens_first() { SCREEN_WORKERS } else { 0 };
        let total = workers + screens;
        let pool: Vec<_> = (0..total)
            .filter_map(|slot| {
                spawn_worker(slot, slot >= workers)
                    .inspect_err(|error| tracing::warn!(%error, "no pipeline worker"))
                    .ok()
            })
            .collect();
        if pool.is_empty() {
            return false;
        }
        tracing::info!(
            workers,
            stack_mib = pipeline_stack() >> 20,
            "pipeline workers"
        );
        if let Err(error) = std::thread::Builder::new()
            .name("ephemeral-pipeline-watch".into())
            .spawn(move || watch_workers(pool, total))
        {
            tracing::warn!(%error, "could not start pipeline worker monitor");
        }
        true
    })
}

/// The most pipelines waiting at once since the workers last ran out.
static PEAK: AtomicU64 = AtomicU64::new(0);

/// The workers ran out of work: logged after a batch of 10 or more, and
/// the cache saved (at most every 20 s).
fn drained() {
    use super::library::{EARLY, LOADED, MADE};
    if PEAK.swap(0, Ordering::Relaxed) >= 10 {
        tracing::info!(
            made = MADE.load(Ordering::Relaxed),
            loaded = LOADED.load(Ordering::Relaxed),
            started_early = EARLY.load(Ordering::Relaxed),
            "host pipelines all made"
        );
    }
    super::library::save(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_count_follows_the_processors_and_the_switch() {
        assert_eq!(worker_count(None, 1), 2);
        assert_eq!(worker_count(None, 24), 8);
        assert_eq!(worker_count(None, 64), 8);
        assert_eq!(worker_count(Some(0), 24), 1);
        assert_eq!(worker_count(Some(20), 24), 20);
    }

    #[test]
    fn worker_exit_releases_the_abandoned_pipeline() {
        let p = Arc::new(Pending::new(Vec::new(), None));
        p.compiling.store(true, Ordering::Relaxed);
        WAITING.fetch_add(1, Ordering::Relaxed);
        let worker = Worker {
            thread: std::thread::spawn(|| {}),
            active: Arc::new(Mutex::new(Some(p.clone()))),
            screens_only: false,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !worker_ended(&worker) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        recover_worker(&worker);
        assert!(matches!(p.made.get(), Some(None)));
        assert!(worker.active.lock().unwrap().is_none());
        p.make(); // a later caller must return without entering the compiler
    }

    /// A first use queues the pipeline and, within the budget, gets the
    /// worker's answer (here: no host pipeline for no shaders).
    #[test]
    fn first_use_is_made_by_a_worker() {
        let p = Arc::new(Pending::new(Vec::new(), None));
        assert!(ready(&p).is_none());
        assert_ne!(p.queue_state.load(Ordering::Relaxed), NOT_QUEUED);
        let started = Instant::now();
        while p.made.get().is_none() && started.elapsed() < Duration::from_secs(10) {
            std::thread::yield_now();
        }
        assert!(matches!(p.made.get(), Some(None)));
    }

    #[test]
    fn pending_pipeline_is_recorded_for_the_next_launch() {
        let mut p = Pending::new(Vec::new(), None);
        p.key = "pending-pipeline-test".to_owned();
        // Simulate a worker that has taken the job but cannot finish it yet.
        p.queue_state.store(MAKING, Ordering::Relaxed);
        let p = Arc::new(p);

        assert!(!super::super::library::wanted_early(&p.key));
        assert!(ready(&p).is_none());
        assert!(p.made.get().is_none());
        assert!(super::super::library::wanted_early(&p.key));
    }

    #[test]
    fn draws_promote_early_pipelines_without_claiming_them_twice() {
        let earlier = Arc::new(Pending::new(Vec::new(), None));
        let promoted = Arc::new(Pending::new(Vec::new(), None));
        let requested = Arc::new(Pending::new(Vec::new(), None));
        let mut queue = Queue::new();

        assert_eq!(queue.push(&earlier, EARLY), Some(true));
        assert_eq!(queue.push(&promoted, EARLY), Some(true));
        assert_eq!(queue.push(&requested, REQUESTED), Some(true));
        assert_eq!(queue.push(&promoted, REQUESTED), Some(false));
        assert_eq!(queue.push(&promoted, REQUESTED), None);

        assert!(Arc::ptr_eq(
            &queue.pop(false, 1, false).unwrap(),
            &requested
        ));
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &promoted));
        assert_eq!(queue.push(&promoted, REQUESTED), None);
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &earlier));
        assert!(queue.pop(false, 1, false).is_none());
    }

    #[test]
    fn pipelines_known_to_take_long_leave_workers_for_the_others() {
        let new = || Arc::new(Pending::new(Vec::new(), None));
        let (long, longer, asked, quick) = (new(), new(), new(), new());
        let mut queue = Queue::new();
        for p in [&long, &longer, &asked] {
            assert_eq!(queue.push_as(p, EARLY, false, true), Some(true));
        }
        assert_eq!(queue.push_as(&quick, EARLY, false, false), Some(true));
        // The quick one first, then one long one at a time; one a draw asks
        // for waits for nobody.
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &quick));
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &long));
        assert!(queue.pop(false, 1, false).is_none());
        assert_eq!(queue.push_as(&asked, REQUESTED, false, true), Some(false));
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &asked));
        assert_eq!(asked.queue_state.load(Ordering::Relaxed), MAKING);
        assert!(queue.pop(false, 1, false).is_none());
        queue.release_early(long.queue_state.load(Ordering::Relaxed));
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &longer));
        assert!(queue.pop(false, 1, false).is_none());
    }

    #[test]
    fn previously_used_pipelines_prewarm_before_speculative_work() {
        let new = || Arc::new(Pending::new(Vec::new(), None));
        let (speculative, warm, promoted, requested) = (new(), new(), new(), new());
        let mut queue = Queue::new();
        assert_eq!(queue.push_as(&speculative, EARLY, false, false), Some(true));
        assert_eq!(queue.push_as(&warm, EARLY, true, false), Some(true));
        assert_eq!(queue.push_as(&promoted, EARLY, true, false), Some(true));
        assert_eq!(
            queue.push_as(&requested, REQUESTED, false, false),
            Some(true)
        );
        assert_eq!(
            queue.push_as(&promoted, REQUESTED, false, false),
            Some(false)
        );

        for expected in [&requested, &promoted, &warm, &speculative] {
            assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), expected));
        }
        assert!(queue.pop(false, 1, false).is_none());
    }

    #[test]
    fn texture_backlog_limits_early_claims_without_blocking_requested_work() {
        let new = || Arc::new(Pending::new(Vec::new(), None));
        let (first, second, slow, requested) = (new(), new(), new(), new());
        let mut queue = Queue::new();
        for p in [&first, &second] {
            assert_eq!(queue.push_as(p, EARLY, false, false), Some(true));
        }
        assert_eq!(queue.push_as(&slow, EARLY, false, true), Some(true));
        assert!(Arc::ptr_eq(&queue.pop(false, 1, true).unwrap(), &first));
        assert!(queue.pop(false, 1, true).is_none());
        assert_eq!(
            queue.push_as(&requested, REQUESTED, false, false),
            Some(true)
        );
        assert!(Arc::ptr_eq(&queue.pop(false, 1, true).unwrap(), &requested));

        queue.release_early(first.queue_state.load(Ordering::Relaxed));
        assert!(Arc::ptr_eq(&queue.pop(false, 1, true).unwrap(), &second));
        assert!(queue.pop(false, 1, true).is_none());
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &slow));
        queue.release_early(slow.queue_state.load(Ordering::Relaxed));
        queue.release_early(second.queue_state.load(Ordering::Relaxed));
        assert_eq!((queue.early_now, queue.slow_now), (0, 0));
    }

    /// Passes over the screen go before all others, and workers of their own
    /// take nothing else.
    #[test]
    fn passes_over_the_screen_go_first() {
        let of = |screen| {
            let mut p = Pending::new(Vec::new(), None);
            p.screen = screen;
            Arc::new(p)
        };
        let (world, screen) = (of(false), of(true));
        let mut queue = Queue::new();
        assert_eq!(queue.push(&world, REQUESTED), Some(true));
        assert_eq!(queue.push(&screen, REQUESTED), Some(true));
        assert!(Arc::ptr_eq(&queue.pop(true, 1, false).unwrap(), &screen));
        assert!(queue.pop(true, 1, false).is_none());
        assert!(Arc::ptr_eq(&queue.pop(false, 1, false).unwrap(), &world));
    }

    #[test]
    fn slow_pipeline_waits_at_most_one_frame() {
        let mut p = Pending::new(Vec::new(), None);
        p.key = "slow-pipeline-one-frame-test".to_owned();
        // Simulate a pipeline already claimed by a worker that has not finished.
        p.queue_state.store(MAKING, Ordering::Relaxed);
        let first_frame = crate::frame::current();
        // Pretend it already exhausted its wait on another frame (avoid u64::MAX sentinel).
        let earlier_frame = if first_frame == 0 { 1 } else { first_frame - 1 };
        p.waited_frame.store(earlier_frame, Ordering::Relaxed);
        let p = Arc::new(p);
        let started = Instant::now();
        assert!(ready(&p).is_none());
        assert!(
            started.elapsed() < Duration::from_millis(50),
            "subsequent frames must not block for the pipeline wait budget"
        );
    }

    #[test]
    fn culls_matches_known_culling_shaders() {
        let with_name = |name: &[u8]| {
            let shader = Arc::new(Shader {
                stage: "compute",
                hash: "test".to_owned(),
                container: name.to_vec(),
                ambient: None,
                bakes: false,
                #[cfg(feature = "diagnostics")]
                peds: false,
                bvh_input: false,
                translated: OnceLock::new(),
                mesh_fallback: OnceLock::new(),
                masked: false,
                masked_twin: OnceLock::new(),
            });
            Pending::new(vec![shader], None)
        };
        assert!(with_name(b"CS_Tree_BatchCull").culls());
        assert!(with_name(b"CS_CullMeshlets").culls());
        assert!(with_name(b"CS_DepthPyramid_Pass").culls());
        assert!(with_name(b"CS_ResetCount").culls());
        assert!(!with_name(b"CS_VolumetricFog").culls());
    }
}
