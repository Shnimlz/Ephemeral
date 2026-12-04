// SPDX-License-Identifier: GPL-3.0-or-later
// Startup sequence adapted from victory-low-end apps/victory/src/run.rs,
// revision 738b5f9cc39e2fb17dcf92494efc1ef430f03ba3.

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn play(exe: &std::path::Path) -> Result<(), String> {
    launch(exe).map_err(|error| format!("{error:#}"))
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn launch(exe: &std::path::Path) -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use ephemeral_hle::{HleResolver, HostPolicy};
    use ephemeral_loader::{BindReport, UnimplementedPolicy, WithTitleDlls};
    use std::sync::Arc;

    ensure!(
        std::arch::is_x86_feature_detected!("avx2"),
        "el procesador requiere AVX2"
    );
    let exe = exe.canonicalize()?;
    let title_dir = exe.parent().context("falta la carpeta del juego")?;
    ephemeral_core::logging::init("info");
    let config = ephemeral_core::Config::load()?;
    let images = config.cache_subdir("images")?;
    ephemeral_hle::modules::d3d12x::use_shader_cache(config.cache_subdir("shaders")?);
    let prepared = ephemeral_loader::prepare(&std::fs::read(&exe)?)?;
    let image = ephemeral_loader::load(&prepared, &images)?;
    if std::env::var("EPHEMERAL_SKIP_INT3").as_deref() == Ok("1") {
        const LOOKUP_BREAKPOINT: usize = 0x3e42541;
        const VERIFIED_IMAGE: &str =
            "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
        ensure!(
            prepared.original_hash.to_hex().as_str() == VERIFIED_IMAGE,
            "EPHEMERAL_SKIP_INT3 requiere la revisión verificada del ejecutable"
        );
        ephemeral_loader::allow_diagnostic_breakpoint(image.base() + LOOKUP_BREAKPOINT);
    }
    drop(prepared);

    ephemeral_hle::runtime::set_main_image(image.base());
    ephemeral_hle::runtime::set_image_path(image.base(), &exe);
    let manifest =
        std::fs::read_to_string(title_dir.join("MicrosoftGame.Config")).unwrap_or_default();
    let title = ephemeral_hle::runtime::Title::from_manifest(&manifest);
    let storage = config.data_subdir(&format!("{:08X}/storage", title.id))?;
    let temp = config.data_subdir(&format!("{:08X}/temp", title.id))?;
    ephemeral_hle::modules::files::mount_at('G', title_dir);
    ephemeral_hle::modules::files::mount_at('T', &temp);
    ephemeral_hle::runtime::set_title(ephemeral_hle::runtime::Title { storage, ..title });
    ephemeral_hle::console::set(ephemeral_hle::console::Console::SeriesS);

    let resolver = HleResolver::new(HostPolicy::default());
    let wanted = |dll: &str| title_dll(&resolver.host, dll);
    let dlls = ephemeral_loader::load_title_dlls(image.info(), title_dir, &images, &wanted)?;
    for (name, dll) in &dlls {
        ephemeral_hle::runtime::set_image_path(dll.base(), &title_dir.join(name));
    }
    let linked = WithTitleDlls {
        inner: &resolver,
        dlls: &dlls,
    };
    let show = |name: &str, report: BindReport| {
        println!(
            "{name}: {} shims, {} del host, {} del título, {} sin enlazar",
            report.hle,
            report.host,
            report.title,
            report.missing.len()
        );
        for import in report.missing {
            println!("Import sin enlazar: {}!{}", import.dll, import.symbol);
        }
    };
    for (name, dll) in &dlls {
        show(name, dll.bind_imports(&linked, UnimplementedPolicy::Trap)?);
    }
    show(
        "Ejecutable",
        image.bind_imports(&linked, UnimplementedPolicy::Trap)?,
    );
    ephemeral_loader::report_crashes();
    ephemeral_loader::dump_stacks_on_schedule();
    ephemeral_hle::runtime::use_console_timers();

    let late = LateDlls {
        host: resolver.host.clone(),
        title_dir: title_dir.to_owned(),
        cache_dir: images,
        policy: UnimplementedPolicy::Trap,
        mapped: std::sync::Mutex::new(dlls.clone()),
        lock: LoaderLock::default(),
    };
    ephemeral_hle::runtime::set_title_dll_loader(Box::new(move |file| {
        late.load(file, show).map_err(|error| format!("{error:#}"))
    }));
    // SAFETY: the executable and every DLL in `dlls` had their imports bound above.
    let thread = unsafe { Arc::new(image).spawn_main(dlls)? };
    let code = thread
        .join()
        .map_err(|_| anyhow::anyhow!("el hilo del juego falló"))??;
    println!("El juego terminó con código {code}.");
    Ok(())
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn play(_exe: &std::path::Path) -> Result<(), String> {
    Err("la ejecución requiere Ephemeral.exe para Windows x64".into())
}

/// DLLs the host or our runtime provide are never taken from the title.
#[cfg(windows)]
fn title_dll(host: &ephemeral_hle::HostPolicy, dll: &str) -> bool {
    !host.allows(dll) && !ephemeral_hle::registry().iter().any(|m| m.serves(dll))
}

/// Title DLLs the title loads itself (`LoadLibrary`) that nothing imports,
/// e.g. The title's upscaler behind its FidelityFX loader.
#[cfg(windows)]
struct LateDlls {
    host: ephemeral_hle::HostPolicy,
    title_dir: std::path::PathBuf,
    cache_dir: std::path::PathBuf,
    policy: ephemeral_loader::UnimplementedPolicy,
    /// Every title DLL mapped so far, to bind new ones against.
    mapped: std::sync::Mutex<Vec<(String, ephemeral_loader::LoadedImage)>>,
    lock: LoaderLock,
}

#[cfg(windows)]
impl LateDlls {
    /// Every `LoadLibrary` of the title comes here first. Returns a title
    /// image called `file`, mapping it and the title DLLs it needs first,
    /// binding them and running their `DllMain` on the calling thread, as
    /// the Windows loader would; `None` if `file` is no title image.
    fn load(
        &self,
        file: &str,
        show: impl Fn(&str, ephemeral_loader::BindReport),
    ) -> anyhow::Result<Option<usize>> {
        use ephemeral_hle::runtime::{forget_image, image_named, set_image_path};
        // Waits while another thread initialises a DLL; a `DllMain` that
        // loads another DLL re-enters.
        self.lock.hold(|| {
            if let Some(base) = image_named(file) {
                return Ok(Some(base));
            }
            let new = {
                let mut mapped = self.mapped.lock().unwrap_or_else(|e| e.into_inner());
                let wanted = |dll: &str| title_dll(&self.host, dll) && image_named(dll).is_none();
                let new = ephemeral_loader::load_title_dll(
                    file,
                    &self.title_dir,
                    &self.cache_dir,
                    &wanted,
                )?;
                let hle = ephemeral_hle::HleResolver::new(self.host.clone());
                let old = ephemeral_loader::WithTitleDlls {
                    inner: &hle,
                    dlls: &mapped,
                };
                let resolver = ephemeral_loader::WithTitleDlls {
                    inner: &old,
                    dlls: &new,
                };
                for (name, dll) in &new {
                    println!(
                        "title dll      {name} at {:#x} (loaded by the title)",
                        dll.base()
                    );
                    show(name, dll.bind_imports(&resolver, self.policy)?);
                    set_image_path(dll.base(), &self.title_dir.join(name));
                }
                // Visible before their `DllMain`s run, which may load more.
                mapped.extend(new.iter().cloned());
                new
            };
            let failed = new.iter().enumerate().find_map(|(i, (name, dll))| {
                // SAFETY: bound above, dependencies attached first.
                let attached = unsafe { dll.attach() };
                attached
                    .err()
                    .map(|e| (i, e.context(format!("attaching {name}"))))
            });
            let Some((i, error)) = failed else {
                return Ok(new.last().map(|(_, dll)| dll.base()));
            };
            // As `LoadLibrary` does when a `DllMain` fails: detach what this
            // load attached (the failed one too) and unmap all of it.
            let bases: Vec<_> = new.iter().map(|(_, d)| d.base()).collect();
            self.mapped
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|(_, d)| !bases.contains(&d.base()));
            for (_, done) in new[..=i].iter().rev() {
                // SAFETY: attached (or failing to) on this thread just now.
                unsafe { done.detach() };
            }
            for (_, dll) in new {
                forget_image(dll.base());
                // SAFETY: detached, and no title code holds it yet.
                unsafe { dll.unload() };
            }
            Err(error)
        })
    }
}

/// The Windows loader lock's shape: one thread at a time, re-entered by
/// the thread that holds it.
#[cfg(windows)]
#[derive(Default)]
struct LoaderLock {
    owner: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    free: std::sync::Condvar,
}

#[cfg(windows)]
impl LoaderLock {
    fn hold<T>(&self, f: impl FnOnce() -> T) -> T {
        let me = std::thread::current().id();
        let lock = || self.owner.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut owner = lock();
            while owner.0.is_some_and(|o| o != me) {
                owner = self.free.wait(owner).unwrap_or_else(|e| e.into_inner());
            }
            *owner = (Some(me), owner.1 + 1);
        }
        let result = f();
        let mut owner = lock();
        owner.1 -= 1;
        if owner.1 == 0 {
            owner.0 = None;
            self.free.notify_one();
        }
        result
    }
}
