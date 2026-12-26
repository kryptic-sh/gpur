//! AMD ADLX: the readings only AMD's own library has on Windows, which are GPU
//! power in watts and the hotspot and memory temperatures.
//!
//! `amdadlx64.dll` ships with the Adrenalin driver and is loaded at runtime,
//! so gpur still starts on a machine without it. The bindings are hand-written
//! from the C half of the ADLX SDK headers (v2.0: `ADLX.h`, `ISystem.h`,
//! `IPerformanceMonitoring.h`, `IPerformanceMonitoring2.h`). Every vtable is
//! written out in header order up to the last slot used, unused slots as
//! placeholders, and `offset_of!` assertions pin each slot used to its index
//! in the header.

use std::ffi::{
    CStr,
    c_char,
    c_void,
};
use std::mem::{
    ManuallyDrop,
    offset_of,
    transmute,
};
use std::ptr::{
    NonNull,
    null_mut,
};
use windows::Win32::Foundation::{
    FreeLibrary,
    HMODULE,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress,
    LOAD_LIBRARY_SEARCH_SYSTEM32,
    LoadLibraryExW,
};
use windows::core::{
    s,
    w,
};

/// `ADLX_RESULT`, a C enum.
type AdlxResult = i32;
const ADLX_OK: AdlxResult = 0;

/// `ADLX_FULL_VERSION` of the headers the bindings follow, v2.0.0.125
/// (`ADLXVersion.h`), packed as `ADLX_MAKE_FULL_VER` does (`ADLXDefines.h`):
/// major, minor, release and build in 16 bits each.
const SDK_VERSION: u64 = (2 << 48) | 125;

/// `ADLXQueryFullVersion_Fn`, `ADLXInitialize_Fn` and `ADLXTerminate_Fn`
/// (`ADLX.h`), all `__cdecl`.
type QueryFullVersionFn = unsafe extern "C" fn(*mut u64) -> AdlxResult;
type InitializeFn = unsafe extern "C" fn(u64, *mut *mut System) -> AdlxResult;
type TerminateFn = unsafe extern "C" fn() -> AdlxResult;
/// What `GetProcAddress` returns a found export as (`FARPROC`'s payload).
type Export = unsafe extern "system" fn() -> isize;

/// A slot gpur never calls, kept so the ones after it sit at the header's
/// offsets.
type Unused = usize;
type Getter<T> = unsafe extern "system" fn(*mut c_void, *mut T) -> AdlxResult;

/// `IADLXInterface`'s three slots, first in every interface but the system.
#[repr(C)]
struct Base {
    _acquire: Unused,
    release: unsafe extern "system" fn(*mut c_void) -> i32,
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const u16, *mut *mut c_void) -> AdlxResult,
}

/// `IADLXSystemVtbl` (`ISystem.h`). The system object is a singleton with no
/// reference count, so it has no `Base`.
#[repr(C)]
struct SystemVtbl {
    _get_hybrid_graphics_type: Unused,
    get_gpus: unsafe extern "system" fn(*mut System, *mut *mut c_void) -> AdlxResult,
    _query_interface: Unused,
    _get_displays_services: Unused,
    _get_desktops_services: Unused,
    _get_gpus_changed_handling: Unused,
    _enable_log: Unused,
    _get_3d_settings_services: Unused,
    _get_gpu_tuning_services: Unused,
    get_performance_monitoring_services:
        unsafe extern "system" fn(*mut System, *mut *mut c_void) -> AdlxResult,
}

#[repr(C)]
struct System {
    vtbl: *const SystemVtbl,
}

/// `IADLXGPUListVtbl` (`ISystem.h`).
#[repr(C)]
struct GpuListVtbl {
    base: Base,
    size: unsafe extern "system" fn(*mut c_void) -> u32,
    _empty: Unused,
    _begin: Unused,
    _end: Unused,
    _at: Unused,
    _clear: Unused,
    _remove_back: Unused,
    _add_back: Unused,
    at_gpu_list: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> AdlxResult,
}

/// `IADLXGPUVtbl` (`ISystem.h`).
#[repr(C)]
struct GpuVtbl {
    base: Base,
    _vendor_id: Unused,
    _asic_family_type: Unused,
    _type: Unused,
    _is_external: Unused,
    _name: Unused,
    _driver_path: Unused,
    pnp_string: Getter<*const c_char>,
}

/// `IADLXPerformanceMonitoringServicesVtbl` (`IPerformanceMonitoring.h`).
#[repr(C)]
struct PerfVtbl {
    base: Base,
    _get_sampling_interval_range: Unused,
    _set_sampling_interval: Unused,
    _get_sampling_interval: Unused,
    _get_max_performance_metrics_history_size_range: Unused,
    _set_max_performance_metrics_history_size: Unused,
    _get_max_performance_metrics_history_size: Unused,
    _clear_performance_metrics_history: Unused,
    _get_current_performance_metrics_history_size: Unused,
    _start_performance_metrics_tracking: Unused,
    _stop_performance_metrics_tracking: Unused,
    _get_all_metrics_history: Unused,
    _get_gpu_metrics_history: Unused,
    _get_system_metrics_history: Unused,
    _get_fps_history: Unused,
    _get_current_all_metrics: Unused,
    get_current_gpu_metrics:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> AdlxResult,
}

/// `IADLXGPUMetricsVtbl` (`IPerformanceMonitoring.h`).
#[repr(C)]
struct MetricsVtbl {
    base: Base,
    _time_stamp: Unused,
    _gpu_usage: Unused,
    _gpu_clock_speed: Unused,
    _gpu_vram_clock_speed: Unused,
    _gpu_temperature: Unused,
    gpu_hotspot_temperature: Getter<f64>,
    gpu_power: Getter<f64>,
    gpu_total_board_power: Getter<f64>,
}

/// `IADLXGPUMetrics1Vtbl` (`IPerformanceMonitoring2.h`): `IADLXGPUMetrics`
/// with slots appended, reached through `QueryInterface`.
#[repr(C)]
struct Metrics1Vtbl {
    base: Base,
    _time_stamp: Unused,
    _gpu_usage: Unused,
    _gpu_clock_speed: Unused,
    _gpu_vram_clock_speed: Unused,
    _gpu_temperature: Unused,
    _gpu_hotspot_temperature: Unused,
    _gpu_power: Unused,
    _gpu_total_board_power: Unused,
    _gpu_fan_speed: Unused,
    _gpu_vram: Unused,
    _gpu_voltage: Unused,
    _gpu_intake_temperature: Unused,
    gpu_memory_temperature: Getter<f64>,
}

/// The slot index of each one used, counted in the SDK headers.
const SLOT: usize = size_of::<usize>();
const _: () = {
    assert!(offset_of!(Base, release) == SLOT);
    assert!(offset_of!(Base, query_interface) == 2 * SLOT);
    assert!(offset_of!(SystemVtbl, get_gpus) == SLOT);
    assert!(offset_of!(SystemVtbl, get_performance_monitoring_services) == 9 * SLOT);
    assert!(offset_of!(GpuListVtbl, size) == 3 * SLOT);
    assert!(offset_of!(GpuListVtbl, at_gpu_list) == 11 * SLOT);
    assert!(offset_of!(GpuVtbl, pnp_string) == 9 * SLOT);
    assert!(offset_of!(PerfVtbl, get_current_gpu_metrics) == 18 * SLOT);
    assert!(offset_of!(MetricsVtbl, gpu_hotspot_temperature) == 8 * SLOT);
    assert!(offset_of!(MetricsVtbl, gpu_power) == 9 * SLOT);
    assert!(offset_of!(MetricsVtbl, gpu_total_board_power) == 10 * SLOT);
    assert!(offset_of!(Metrics1Vtbl, gpu_memory_temperature) == 15 * SLOT);
};

/// An owned reference to an ADLX interface whose vtable is `V`, released on
/// drop. Only built from a pointer an ADLX call returned with `ADLX_OK`.
struct Owned<V> {
    ptr: NonNull<*const V>,
}

impl<V> Owned<V> {
    /// SAFETY: `raw` is null or an owned reference to an interface whose
    /// vtable starts like `V`, which starts with a `Base`.
    unsafe fn from_raw(raw: *mut c_void) -> Option<Self> {
        NonNull::new(raw.cast()).map(|ptr| Owned { ptr })
    }

    fn raw(&self) -> *mut c_void {
        self.ptr.as_ptr().cast()
    }

    fn vtbl(&self) -> &V {
        // SAFETY: an ADLX object starts with its vtable pointer, valid for as
        // long as the object is held.
        unsafe { &**self.ptr.as_ptr() }
    }

    fn base(&self) -> &Base {
        // SAFETY: every `V` here is `#[repr(C)]` with `Base` first.
        unsafe { &*(*self.ptr.as_ptr()).cast::<Base>() }
    }
}

impl<V> Drop for Owned<V> {
    fn drop(&mut self) {
        // The new reference count is all `Release` returns.
        unsafe { (self.base().release)(self.raw()) };
    }
}

/// Run an ADLX getter, `None` unless it answers `ADLX_OK`.
fn get<T: Default>(getter: Getter<T>, this: *mut c_void) -> Option<T> {
    let mut value = T::default();
    (unsafe { getter(this, &mut value) } == ADLX_OK).then_some(value)
}

/// A reading, or `None` for one no sensor produces. ADLX may answer `ADLX_OK`
/// with a zero for a metric the GPU does not report, and nothing read here is
/// physically zero or negative on a running card.
fn positive(v: Option<f64>) -> Option<f64> {
    v.filter(|v| v.is_finite() && *v > 0.0)
}

/// One poll's readings for one GPU.
#[derive(Debug, Default, PartialEq)]
pub struct AdlxReading {
    pub hotspot_c: Option<f64>,
    pub memory_c: Option<f64>,
    pub power_w: Option<f64>,
    pub board_power_w: Option<f64>,
}

/// The ADLX objects, released before `ADLXTerminate`.
struct Objects {
    perf: Owned<PerfVtbl>,
    /// Each GPU with its PnP instance ID, as `IADLXGPU::PNPString` gives it.
    gpus: Vec<(String, Owned<GpuVtbl>)>,
}

/// An initialized ADLX, terminated and unloaded on drop.
pub struct Adlx {
    objects: ManuallyDrop<Objects>,
    terminate: TerminateFn,
    lib: HMODULE,
}

impl Adlx {
    /// `None` when the library is missing or refuses to initialize, which is
    /// every machine without an AMD driver.
    pub fn load() -> Option<Self> {
        let lib =
            unsafe { LoadLibraryExW(w!("amdadlx64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .ok()?;
        let loaded = Self::init(lib);
        if loaded.is_none() {
            // Nothing to do if freeing fails on the way out.
            let _ = unsafe { FreeLibrary(lib) };
        }
        loaded
    }

    fn init(lib: HMODULE) -> Option<Self> {
        let export = |name| unsafe { GetProcAddress(lib, name) };
        // SAFETY: each export has the `ADLX.h` signature its type names;
        // `GetProcAddress` only erases it to `Export`.
        let (query, init, terminate) = unsafe {
            (
                transmute::<Export, QueryFullVersionFn>(export(s!("ADLXQueryFullVersion"))?),
                transmute::<Export, InitializeFn>(export(s!("ADLXInitialize"))?),
                transmute::<Export, TerminateFn>(export(s!("ADLXTerminate"))?),
            )
        };
        // Initialize at the older of the DLL's version and the headers these
        // bindings were written from: an older driver's DLL refuses a newer
        // version, and a newer DLL must not be told gpur knows its additions.
        let mut version = 0u64;
        if unsafe { query(&mut version) } != ADLX_OK {
            return None;
        }
        let mut system = null_mut::<System>();
        if unsafe { init(version.min(SDK_VERSION), &mut system) } != ADLX_OK {
            return None;
        }
        if system.is_null() {
            unsafe { terminate() };
            return None;
        }
        match unsafe { Self::objects(system) } {
            Some(objects) => Some(Adlx {
                objects: ManuallyDrop::new(objects),
                terminate,
                lib,
            }),
            None => {
                unsafe { terminate() };
                None
            }
        }
    }

    /// SAFETY: `system` is the live `IADLXSystem` `ADLXInitialize` returned.
    unsafe fn objects(system: *mut System) -> Option<Objects> {
        let vtbl = unsafe { &*(*system).vtbl };
        let mut raw = null_mut();
        if unsafe { (vtbl.get_performance_monitoring_services)(system, &mut raw) } != ADLX_OK {
            return None;
        }
        let perf = unsafe { Owned::<PerfVtbl>::from_raw(raw) }?;
        let mut raw = null_mut();
        if unsafe { (vtbl.get_gpus)(system, &mut raw) } != ADLX_OK {
            return None;
        }
        let list = unsafe { Owned::<GpuListVtbl>::from_raw(raw) }?;
        let count = unsafe { (list.vtbl().size)(list.raw()) };
        let gpus = (0..count)
            .filter_map(|i| {
                let mut raw = null_mut();
                if unsafe { (list.vtbl().at_gpu_list)(list.raw(), i, &mut raw) } != ADLX_OK {
                    return None;
                }
                let gpu = unsafe { Owned::<GpuVtbl>::from_raw(raw) }?;
                let mut pnp: *const c_char = std::ptr::null();
                if unsafe { (gpu.vtbl().pnp_string)(gpu.raw(), &mut pnp) } != ADLX_OK
                    || pnp.is_null()
                {
                    return None;
                }
                // SAFETY: ADLX returns a NUL-terminated string it owns for as
                // long as the GPU object lives; copied out at once.
                let pnp = unsafe { CStr::from_ptr(pnp) }
                    .to_string_lossy()
                    .into_owned();
                Some((pnp, gpu))
            })
            .collect();
        Some(Objects { perf, gpus })
    }

    /// The GPU whose PnP instance ID is `instance_id`, compared without case
    /// since Windows does not keep one.
    pub fn gpu(&self, instance_id: &str) -> Option<usize> {
        self.objects
            .gpus
            .iter()
            .position(|(pnp, _)| pnp.eq_ignore_ascii_case(instance_id))
    }

    /// Current readings for GPU `index`, as returned by [`Adlx::gpu`].
    pub fn read(&self, index: usize) -> AdlxReading {
        let Some((_, gpu)) = self.objects.gpus.get(index) else {
            return AdlxReading::default();
        };
        let perf = &self.objects.perf;
        let mut raw = null_mut();
        if unsafe { (perf.vtbl().get_current_gpu_metrics)(perf.raw(), gpu.raw(), &mut raw) }
            != ADLX_OK
        {
            return AdlxReading::default();
        }
        let Some(metrics) = (unsafe { Owned::<MetricsVtbl>::from_raw(raw) }) else {
            return AdlxReading::default();
        };
        let mut raw = null_mut();
        let metrics1 = (unsafe {
            // `IID_IADLXGPUMetrics1`, which ADLX spells as a wide string.
            (metrics.base().query_interface)(metrics.raw(), w!("IADLXGPUMetrics1").0, &mut raw)
        } == ADLX_OK)
            .then(|| unsafe { Owned::<Metrics1Vtbl>::from_raw(raw) })
            .flatten();
        AdlxReading {
            hotspot_c: positive(get(metrics.vtbl().gpu_hotspot_temperature, metrics.raw())),
            power_w: positive(get(metrics.vtbl().gpu_power, metrics.raw())),
            board_power_w: positive(get(metrics.vtbl().gpu_total_board_power, metrics.raw())),
            memory_c: positive(
                metrics1
                    .as_ref()
                    .and_then(|m| get(m.vtbl().gpu_memory_temperature, m.raw())),
            ),
        }
    }
}

impl Drop for Adlx {
    fn drop(&mut self) {
        // ADLX objects first: terminating with any still held is an error that
        // leaves them pointing at freed memory.
        unsafe { ManuallyDrop::drop(&mut self.objects) };
        unsafe { (self.terminate)() };
        // Nothing to do if freeing fails while dropping.
        let _ = unsafe { FreeLibrary(self.lib) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_positive_finite_value_is_a_reading() {
        assert_eq!(positive(Some(57.5)), Some(57.5));
        for bad in [
            Some(0.0),
            Some(-1.0),
            Some(f64::NAN),
            Some(f64::INFINITY),
            None,
        ] {
            assert_eq!(positive(bad), None, "{bad:?}");
        }
    }
}
