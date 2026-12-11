//! The device titles get from device creation, laid out as their inlined
//! code expects: the object header, then device fields. Its table starts
//! like the PC device interface (IUnknown, the object methods, then the
//! device methods in PC order); console additions follow. Methods we have
//! not written log their table offset and fail, so a run shows what to
//! write next.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;

use crate::object::{
    self, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, HRESULT, Iid, Object, S_FALSE, S_OK, Table, This,
    guid, guid_text,
};
use crate::{
    descriptor, dxgi, fence, frame, list, pipeline, query, queue, resource, root, signature,
};

/// What D3D returns when none of the requested feature levels is supported.
const UNSUPPORTED: HRESULT = 0x887A_0004_u32 as i32;

/// The device interface id (the same as on PC). Titles also import it as
/// data.
pub static IID: Iid = guid(
    0x189819f1,
    0x1db6,
    0x4b57,
    [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
);

/// The levels the device answers to, as on PC: `ID3D12Device1` to
/// `ID3D12Device8`, and `ID3D12Device11`, which the title creates
/// its device as. Each level's table is the one before plus its methods.
const LEVEL_IIDS: [Iid; 9] = [
    guid(
        0x77acce80,
        0x638e,
        0x4e65,
        [0x88, 0x95, 0xc1, 0xf2, 0x33, 0x86, 0x86, 0x3e],
    ),
    guid(
        0x30baa41e,
        0xb15b,
        0x475c,
        [0xa0, 0xbb, 0x1a, 0xf5, 0xc5, 0xb6, 0x43, 0x28],
    ),
    guid(
        0x81dadc15,
        0x2bad,
        0x4392,
        [0x93, 0xc5, 0x10, 0x13, 0x45, 0xc4, 0xaa, 0x98],
    ),
    guid(
        0xe865df17,
        0xa9ee,
        0x46f9,
        [0xa4, 0x63, 0x30, 0x98, 0x31, 0x5a, 0xa2, 0xe5],
    ),
    guid(
        0x8b4f173b,
        0x2fea,
        0x4b80,
        [0x8f, 0x58, 0x43, 0x07, 0x19, 0x1a, 0xb9, 0x5d],
    ),
    guid(
        0xc70b221b,
        0x40e4,
        0x4a17,
        [0x89, 0xaf, 0x02, 0x5a, 0x07, 0x27, 0xa6, 0xdc],
    ),
    guid(
        0x5c014b53,
        0x68a1,
        0x4b9b,
        [0x8b, 0xd1, 0xdd, 0x60, 0x46, 0xb9, 0x35, 0x8b],
    ),
    guid(
        0x728f1fa2,
        0xea11,
        0x4a9f,
        [0x9b, 0x52, 0x9b, 0x42, 0xa4, 0x84, 0xd5, 0xc9],
    ),
    guid(
        0x5405c344,
        0xd457,
        0x444e,
        [0xb4, 0xdd, 0x23, 0x66, 0xe4, 0x5a, 0xee, 0x39],
    ),
];

/// Whether `iid` names the device: its first interface or a newer level.
pub(crate) fn is_device(iid: *const Iid) -> bool {
    object::is(iid, &[IID]) || object::is(iid, &LEVEL_IIDS)
}

/// The interface version these layouts were checked against (2.4). Both
/// Minecraft (March 2022) and the title (April 2026) pass it.
pub const CHECKED_VERSION: u32 = 0x0002_0004;

/// Feature level 12_2, what the console hardware supports.
const HIGHEST_FEATURE_LEVEL: u32 = 0xc200;

#[repr(C)]
pub struct Device {
    object: Object,
    /// GPU address of a null constant buffer; none yet.
    null_constant_buffer: u64,
    /// Byte 0 non-zero: calls the title would otherwise inline come to the
    /// table. The rest is reserved.
    out_of_line: [u32; 16],
}
const _: () = assert!(size_of::<Device>() == 0x58);

/// One device per process, as on the console.
pub(crate) static DEVICE: Device = Device {
    object: Object::new(&FUNCTIONS),
    null_constant_buffer: 0,
    out_of_line: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
};

pub(crate) fn device() -> This {
    (&raw const DEVICE).cast()
}

/// Device creation: `(adapter, parameters, iid, out)`. The parameters start
/// with the interface version; the rest (ring and scratch sizes, features
/// to leave out) does not matter to us yet.
pub extern "system" fn create(
    _adapter: *const c_void,
    parameters: *const u32,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    if parameters.is_null() || iid.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null; the title passes its parameters and an id.
    let (version, iid) = unsafe { (parameters.read(), &*iid) };
    tracing::info!(version = format_args!("{version:#x}"), "D3D12.X device");
    if version != CHECKED_VERSION {
        tracing::warn!(
            version = format_args!("{version:#x}"),
            "device layouts were checked against {CHECKED_VERSION:#x} only"
        );
    }
    if !is_device(iid) {
        tracing::warn!(iid = %guid_text(iid), "device created as an unknown interface");
        return E_NOINTERFACE;
    }
    if out.is_null() {
        return S_FALSE;
    }
    if *iid == LEVEL_IIDS[8] {
        NEWER.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    object::answer(object::DEVICE, iid, Some(device()), out)
}

/// Set when the title creates the device as `ID3D12Device11`. Its lists and
/// queues then have the newer layouts (two more methods each; see
/// `list` and `queue`), although the interface version stays 2.4.
/// shortcut: the creation interface is the only sign of the newer layouts
/// we have (the title, April 2026, versus Minecraft, March 2022);
/// look for a better one if a title breaks the rule.
static NEWER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn newer() -> bool {
    NEWER.load(std::sync::atomic::Ordering::Relaxed)
}

/// The device, or its DXGI side.
extern "system" fn query_interface(this: This, iid: *const Iid, out: *mut This) -> HRESULT {
    let found = if is_device(iid) {
        Some(this)
    } else if object::is(iid, &dxgi::DEVICE_IIDS) {
        Some(dxgi::device())
    } else {
        None
    };
    object::answer(object::DEVICE, iid, found, out)
}

/// What `D3D12ConfigureVirtualMemoryX` takes and fills in.
#[repr(C)]
pub struct VirtualMemory {
    flags: u32,
    /// GPU page table size in 4 MiB pages.
    page_table_pages: u32,
    /// Memory kept across title processes for the frame buffer.
    preserved_bytes: u32,
    /// Out: the range graphics addresses fall in.
    lowest: u64,
    highest: u64,
}
const _: () = assert!(size_of::<VirtualMemory>() == 0x20);

/// `d3d12_xs!D3D12ConfigureVirtualMemoryX`, called before any graphics
/// allocation. The inputs size console structures we do not have; the
/// range out is all of user space, since GPU addresses are CPU addresses.
pub extern "system" fn configure_virtual_memory(config: *mut VirtualMemory) -> HRESULT {
    // SAFETY: the title passes its configuration (null is tolerated).
    let Some(config) = (unsafe { config.as_mut() }) else {
        return E_INVALIDARG;
    };
    tracing::info!(
        flags = config.flags,
        page_table_pages = config.page_table_pages,
        preserved_bytes = config.preserved_bytes,
        "graphics virtual memory"
    );
    (config.lowest, config.highest) = user_space();
    S_OK
}

fn user_space() -> (u64, u64) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
        // SAFETY: plain data, filled in by the call.
        let mut info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer.
        unsafe { GetSystemInfo(&mut info) };
        (
            info.lpMinimumApplicationAddress as u64,
            info.lpMaximumApplicationAddress as u64,
        )
    }
    #[cfg(not(windows))]
    (0x1_0000, 0x7fff_fffe_ffff)
}

extern "system" fn node_count(_: This) -> u32 {
    1
}

/// Feature query 2: the highest of the requested feature levels we support.
#[repr(C)]
struct FeatureLevels {
    count: u32,
    requested: *const u32,
    highest: u32,
}

/// Feature query 0, what an RDNA 2 GPU reports. The console's layout has
/// one field more than PC's (index 11).
const OPTIONS: [u32; 16] = [
    1,  // double-precision shader operations
    1,  // output-merger logic operations
    2,  // minimum precision: 16-bit
    3,  // tiled resources tier
    3,  // resource binding tier
    1,  // stencil reference from pixel shaders
    1,  // typed UAV loads of more formats
    1,  // rasterizer-ordered views
    3,  // conservative rasterization tier
    40, // GPU address bits per resource
    0,  // 64 KiB standard swizzle
    0,  // console-only field
    0,  // cross-node sharing tier
    0,  // cross-adapter row-major textures
    1,  // viewport and render target index from any stage
    2,  // resource heap tier
];

extern "system" fn check_feature_support(
    _: This,
    feature: u32,
    data: *mut c_void,
    size: u32,
) -> HRESULT {
    const OPTIONS_QUERY: u32 = 0;
    const ARCHITECTURE: u32 = 1;
    const FEATURE_LEVELS: u32 = 2;
    const FORMAT_SUPPORT: u32 = 3;
    const MULTISAMPLE: u32 = 4;
    let expected = match feature {
        OPTIONS_QUERY => size_of_val(&OPTIONS),
        ARCHITECTURE => 16,
        FEATURE_LEVELS => size_of::<FeatureLevels>(),
        FORMAT_SUPPORT => 12,
        MULTISAMPLE => 16,
        _ => {
            tracing::warn!(feature, size, "device feature query not implemented");
            return E_NOTIMPL;
        }
    };
    if data.is_null() || size as usize != expected {
        return E_INVALIDARG;
    }
    match feature {
        OPTIONS_QUERY => {
            // SAFETY: checked size and non-null.
            unsafe { data.cast::<[u32; 16]>().write_unaligned(OPTIONS) };
            S_OK
        }
        ARCHITECTURE => {
            // SAFETY: checked size and non-null.
            let a = unsafe { &mut *data.cast::<[u32; 4]>() };
            if a[0] != 0 {
                return E_INVALIDARG; // one node only
            }
            // Not tile-based; unified, cache-coherent memory.
            a[1..].copy_from_slice(&[0, 1, 1]);
            S_OK
        }
        FORMAT_SUPPORT => {
            // SAFETY: checked size and non-null.
            let q = unsafe { &mut *data.cast::<[u32; 3]>() };
            // shortcut: every use of every format; answer from the host
            // device once there is one.
            q[1] = 0x7fff_ffff;
            q[2] = 0xffff;
            S_OK
        }
        MULTISAMPLE => {
            // SAFETY: checked size and non-null.
            let q = unsafe { &mut *data.cast::<[u32; 4]>() };
            // Format, sample count, flags in; one quality level out for the
            // counts the hardware has.
            q[3] = u32::from(matches!(q[1], 1 | 2 | 4 | 8));
            S_OK
        }
        _ => feature_levels(data),
    }
}

fn feature_levels(data: *mut c_void) -> HRESULT {
    // SAFETY: the caller checked size and non-null.
    let query = unsafe { &mut *data.cast::<FeatureLevels>() };
    if query.requested.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: the title passes `count` levels.
    let requested = unsafe { std::slice::from_raw_parts(query.requested, query.count as usize) };
    match requested
        .iter()
        .copied()
        .filter(|&l| l <= HIGHEST_FEATURE_LEVEL)
        .max()
    {
        Some(level) => {
            query.highest = level;
            S_OK
        }
        None => UNSUPPORTED,
    }
}

/// The remaining unknown device method, slot 0x1c8 (graphics pipeline
/// deserialization). The title calls it at `title+0x2477578` as `(this,
/// description, interface id, out)`, asks for `ID3D12PipelineState`, and on
/// success draws with the returned object. The console packet layout is not
/// decoded yet, so it returns `E_NOTIMPL` and leaves `out` null; the bounded
/// opt-in trace records safe samples to support a correct implementation.
/// Returning `S_OK` without making the pipeline would hand the title whatever
/// its stack held as an object.
extern "system" fn unknown_pipeline<const SLOT: usize>(
    _: This,
    desc: *const u8,
    _iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    use std::sync::atomic::{AtomicU32, Ordering};
    static CALLS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    let calls = CALLS[usize::from(SLOT == 0x218)].fetch_add(1, Ordering::Relaxed) + 1;
    if !out.is_null() {
        // SAFETY: the title's out pointer (a local of its own).
        unsafe { *out = std::ptr::null() };
    }
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let trace = *TRACE.get_or_init(|| {
        std::env::var_os("VICTORY_GRAPHICS_PSO_TRACE").is_some_and(|v| v == "1")
    });
    if SLOT == 0x1c8 {
        let capture = graphics_pso_capture_enabled();
        if log_unknown_pipeline_call(calls, trace) || (capture && calls <= GRAPHICS_PSO_CAPTURE_CALLS) {
            #[cfg(windows)]
            let description = read_graphics_pipeline_description(desc);
            #[cfg(not(windows))]
            let description = None;
            tracing::warn!(
                slot = format_args!("{:#x}", SLOT),
                calls,
                description = ?description,
                "a pipeline creation method that is not implemented: the title goes without this pipeline"
            );
            #[cfg(windows)]
            if capture {
                if let Some(description) = description {
                    capture_graphics_pipeline(calls, &description);
                }
            }
        }
    } else if log_unknown_pipeline_call(calls, trace) {
        // Keep the compute slot's existing bounded sample (sixteen 64-bit
        // words); its descriptor has a different layout from graphics.
        #[cfg(windows)]
        let words = |at: usize| -> Option<Vec<u64>> {
            let mut bytes = [0u8; 128];
            (at != 0 && crate::host::read_into(at as *const u8, &mut bytes)).then(|| {
                bytes.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect()
            })
        };
        #[cfg(not(windows))]
        let words = |_: usize| None::<Vec<u64>>;
        let description = words(desc as usize);
        let first = description.as_ref().and_then(|w| words(w[0] as usize));
        tracing::warn!(
            slot = format_args!("{:#x}", SLOT),
            calls,
            description = format_args!("{description:x?}"),
            first_points_at = format_args!("{first:x?}"),
            "a pipeline creation method that is not implemented: the title goes without this pipeline"
        );
    }
    E_NOTIMPL
}

/// The confirmed x64 console descriptor: root signature, packet and pipeline
/// metadata, then code and metadata pointer/size pairs for PS, VS, GS, ES, HS,
/// LS and FS. Keep this a diagnostic decoder only until a real packet has
/// been captured and its render state translated.
const GRAPHICS_PSO_DESCRIPTION_WORDS: usize = 33;
const GRAPHICS_PSO_CAPTURE_CALLS: u32 = 8;
const GRAPHICS_PSO_CAPTURE_PACKET_LIMIT: usize = 4 << 20;
const GRAPHICS_PSO_CAPTURE_CODE_LIMIT: usize = 4 << 20;
const GRAPHICS_PSO_CAPTURE_METADATA_LIMIT: usize = 1 << 20;
const GRAPHICS_PSO_CAPTURE_TOTAL_LIMIT: usize = 32 << 20;

fn graphics_pso_capture_call_allowed(calls: u32) -> bool {
    calls <= GRAPHICS_PSO_CAPTURE_CALLS
}

fn graphics_pso_blob_allowed(address: u64, bytes: usize, per_blob_limit: usize, written: usize) -> bool {
    address != 0
        && bytes != 0
        && bytes <= per_blob_limit
        && bytes <= GRAPHICS_PSO_CAPTURE_TOTAL_LIMIT.saturating_sub(written)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct GraphicsShaderDescription {
    code: u64,
    code_bytes: u64,
    metadata: u64,
    metadata_bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct GraphicsPipelineDescription {
    root_signature: u64,
    packet: u64,
    packet_bytes: u64,
    metadata: u64,
    metadata_bytes: u64,
    shaders: [GraphicsShaderDescription; 7],
}

fn decode_graphics_pipeline_description(words: &[u64; GRAPHICS_PSO_DESCRIPTION_WORDS]) -> GraphicsPipelineDescription {
    GraphicsPipelineDescription {
        root_signature: words[0],
        packet: words[1],
        packet_bytes: words[2],
        metadata: words[3],
        metadata_bytes: words[4],
        shaders: std::array::from_fn(|stage| {
            let word = 5 + stage * 4;
            GraphicsShaderDescription {
                code: words[word],
                code_bytes: words[word + 1],
                metadata: words[word + 2],
                metadata_bytes: words[word + 3],
            }
        }),
    }
}

#[cfg(windows)]
fn read_graphics_pipeline_description(desc: *const u8) -> Option<GraphicsPipelineDescription> {
    let mut bytes = [0u8; GRAPHICS_PSO_DESCRIPTION_WORDS * 8];
    if desc.is_null() || !crate::host::read_into(desc, &mut bytes) {
        return None;
    }
    let words = std::array::from_fn(|word| {
        let at = word * 8;
        u64::from_le_bytes([
            bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3],
            bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7],
        ])
    });
    Some(decode_graphics_pipeline_description(&words))
}

fn graphics_pso_capture_enabled() -> bool {
    static DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        std::env::var_os("VICTORY_GRAPHICS_PSO_CAPTURE_DIR")
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from)
    }).is_some()
}

#[cfg(windows)]
fn capture_graphics_pipeline(calls: u32, description: &GraphicsPipelineDescription) {
    use std::fmt::Write as _;
    use std::io::Write as _;
    use std::sync::Mutex;

    struct Budget {
        directory: std::path::PathBuf,
        written: usize,
    }
    static BUDGET: std::sync::OnceLock<Option<Mutex<Budget>>> = std::sync::OnceLock::new();
    let Some(budget) = BUDGET.get_or_init(|| {
        std::env::var_os("VICTORY_GRAPHICS_PSO_CAPTURE_DIR")
            .filter(|path| !path.is_empty())
            .map(|path| Mutex::new(Budget { directory: path.into(), written: 0 }))
    }).as_ref() else {
        return;
    };
    if !graphics_pso_capture_call_allowed(calls) {
        return;
    }
    let mut budget = budget.lock().unwrap_or_else(|e| e.into_inner());
    let directory = budget.directory.join(format!("graphics-pso-{calls:04}"));
    let mut report = format!("root_signature={:#x}\npacket={:#x} {} bytes\npipeline_metadata={:#x} {} bytes\n",
        description.root_signature, description.packet, description.packet_bytes,
        description.metadata, description.metadata_bytes);
    let _ = std::fs::create_dir_all(&directory);
    capture_graphics_pso_blob(
        &directory, "packet.bin", description.packet, description.packet_bytes,
        GRAPHICS_PSO_CAPTURE_PACKET_LIMIT, &mut budget.written, &mut report,
    );
    capture_graphics_pso_blob(
        &directory, "pipeline-metadata.bin", description.metadata, description.metadata_bytes,
        GRAPHICS_PSO_CAPTURE_METADATA_LIMIT, &mut budget.written, &mut report,
    );
    for (stage, shader) in ["ps", "vs", "gs", "es", "hs", "ls", "fs"].into_iter().zip(description.shaders) {
        let _ = writeln!(report, "{stage}_code={:#x} {} bytes", shader.code, shader.code_bytes);
        capture_graphics_pso_blob(
            &directory, &format!("{stage}-code.bin"), shader.code, shader.code_bytes,
            GRAPHICS_PSO_CAPTURE_CODE_LIMIT, &mut budget.written, &mut report,
        );
        capture_graphics_pso_blob(
            &directory, &format!("{stage}-metadata.bin"), shader.metadata, shader.metadata_bytes,
            GRAPHICS_PSO_CAPTURE_METADATA_LIMIT, &mut budget.written, &mut report,
        );
    }
    let path = directory.join("description.txt");
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            if let Err(error) = file.write_all(report.as_bytes()) {
                tracing::warn!(%error, path = %path.display(), "graphics PSO diagnostic report could not be written");
            }
        }
        Err(error) => tracing::warn!(%error, path = %path.display(), "graphics PSO diagnostic report could not be created"),
    }
}

#[cfg(windows)]
fn capture_graphics_pso_blob(
    directory: &std::path::Path,
    name: &str,
    address: u64,
    bytes: u64,
    per_blob_limit: usize,
    total: &mut usize,
    report: &mut String,
) {
    use std::fmt::Write as _;
    use std::io::Write as _;

    let Ok(bytes) = usize::try_from(bytes) else {
        let _ = writeln!(report, "{name}: skipped (size does not fit this process)");
        return;
    };
    if bytes == 0 {
        let _ = writeln!(report, "{name}: empty");
        return;
    }
    if !graphics_pso_blob_allowed(address, bytes, per_blob_limit, *total) {
        let _ = writeln!(report, "{name}: skipped (null pointer or capture size limit)");
        return;
    }
    let mut data = vec![0; bytes];
    if !crate::host::read_into(address as *const u8, &mut data) {
        let _ = writeln!(report, "{name}: skipped (title memory was not readable)");
        return;
    }
    let path = directory.join(name);
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => match file.write_all(&data) {
            Ok(()) => {
                *total += bytes;
                let _ = writeln!(report, "{name}: captured {bytes} bytes");
            }
            Err(error) => {
                let _ = std::fs::remove_file(&path);
                let _ = writeln!(report, "{name}: write failed ({error})");
            }
        },
        Err(error) => {
            let _ = writeln!(report, "{name}: create failed ({error})");
        }
    }
}

/// Keep normal logs sparse; an opt-in short capture retains the first 64
/// descriptions per method without allowing a bad title loop to flood logs.
fn log_unknown_pipeline_call(calls: u32, trace: bool) -> bool {
    calls <= 4 || calls.is_power_of_two() || (trace && calls <= 64)
}

/// The host device's state: the console's device is removed when the host's is
/// (VIctory 13185f5: the default answer, E_NOTIMPL, reads as a lost device).
extern "system" fn removed_reason(_: This) -> HRESULT {
    #[cfg(windows)]
    if let Some(host) = crate::host::host() {
        // SAFETY: a plain query.
        if let Err(e) = unsafe { host.device.GetDeviceRemovedReason() } {
            return e.code().0;
        }
    }
    S_OK
}

/// IUnknown 3, object methods 4, device methods 76 (0x18-0x290), then the
/// methods `ID3D12Device1` to `ID3D12Device8` add, in order: 3, 1, 3, 6, 9,
/// 1, 2, 9 (0x298-0x3a0, the console's own among them), then those of
/// `ID3D12Device9` to `ID3D12Device11`, whose console layout is unknown.
/// Every slot exists so that a call to one we have not written logs it.
static FUNCTIONS: Table<160> = {
    let mut f = object::d3d12_object(object::missing_table::<{ object::DEVICE }, 160>());
    f[0] = query_interface as *const (); // 0x00
    f[7] = node_count as *const (); // 0x38
    f[8] = queue::create as *const (); // 0x40
    f[9] = list::create_allocator as *const (); // 0x48
    f[12] = list::create_list as *const (); // 0x60
    f[10] = pipeline::create_graphics as *const (); // 0x50
    f[11] = pipeline::create_compute as *const (); // 0x58
    f[13] = check_feature_support as *const (); // 0x68
    f[14] = descriptor::create_heap as *const (); // 0x70
    f[15] = descriptor::increment_size as *const (); // 0x78
    f[16] = root::create as *const (); // 0x80
    f[17] = descriptor::create_cbv as *const (); // 0x88
    f[18] = descriptor::create_srv as *const (); // 0x90
    f[19] = descriptor::create_uav as *const (); // 0x98
    f[20] = descriptor::create_rtv as *const (); // 0xa0
    f[21] = descriptor::create_dsv as *const (); // 0xa8
    f[22] = descriptor::create_sampler as *const (); // 0xb0
    f[23] = descriptor::copy as *const (); // 0xb8
    f[24] = descriptor::copy_simple as *const (); // 0xc0
    f[25] = resource::allocation_info as *const (); // 0xc8
    f[26] = resource::custom_heap_properties as *const (); // 0xd0
    f[27] = resource::create_committed as *const (); // 0xd8
    f[28] = resource::create_heap as *const (); // 0xe0
    f[29] = resource::create_placed as *const (); // 0xe8
    f[36] = fence::create as *const (); // 0x120
    f[37] = removed_reason as *const (); // 0x128
    f[38] = resource::copyable_footprints as *const (); // 0x130
    f[39] = query::create as *const (); // 0x138
    f[41] = signature::create as *const (); // 0x148
    f[48] = queue::create_x as *const (); // 0x180
    f[57] = unknown_pipeline::<0x1c8> as *const (); // 0x1c8
    f[61] = descriptor::create_sampler_x as *const (); // 0x1e8
    f[62] = pipeline::create_compute_x as *const (); // 0x1f0
    f[67] = pipeline::deserialize::compute as *const (); // 0x218 DeserializeComputePipelineStateX
    f[69] = object::ignore as *const (); // 0x228 debug error filter
    f[70] = descriptor::create_placed_srv as *const (); // 0x230
    f[71] = descriptor::create_placed_uav as *const (); // 0x238
    f[73] = list::create_list_x as *const (); // 0x248
    f[74] = resource::register_page_pool as *const (); // 0x250
    f[75] = resource::unregister_page_pool as *const (); // 0x258
    // CreateCommittedResourceX: its description is PC's plus DCC options,
    // which we have no use for (the AMD upscaler's, on Series S).
    f[76] = resource::create_committed as *const (); // 0x260
    f[78] = frame::set_interval as *const (); // 0x270
    f[79] = frame::schedule as *const (); // 0x278
    f[80] = frame::wait as *const (); // 0x280
    f[81] = frame::statistics as *const (); // 0x288
    f[86] = pipeline::create_stream as *const (); // 0x2b0
    f[108] = resource::allocation_info2 as *const (); // 0x360
    f[127] = resource::create_committed3 as *const (); // 0x3f8
    f[133] = resource::create_at_address as *const (); // 0x428
    Table(f)
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::slot;

    #[test]
    fn graphics_pipeline_trace_is_bounded_and_keeps_default_samples() {
        assert!(log_unknown_pipeline_call(1, false));
        assert!(log_unknown_pipeline_call(8, false));
        assert!(!log_unknown_pipeline_call(7, false));
        assert!(log_unknown_pipeline_call(64, true));
        assert!(!log_unknown_pipeline_call(65, true));
    }

    #[test]
    fn graphics_pipeline_description_decodes_the_full_x64_layout() {
        assert_eq!(GRAPHICS_PSO_DESCRIPTION_WORDS * 8, 264);
        let words = std::array::from_fn(|word| 0x1000 + word as u64);
        let decoded = decode_graphics_pipeline_description(&words);
        assert_eq!(decoded.root_signature, 0x1000);
        assert_eq!((decoded.packet, decoded.packet_bytes), (0x1001, 0x1002));
        assert_eq!((decoded.metadata, decoded.metadata_bytes), (0x1003, 0x1004));
        assert_eq!(decoded.shaders[0], GraphicsShaderDescription {
            code: 0x1005, code_bytes: 0x1006, metadata: 0x1007, metadata_bytes: 0x1008,
        });
        assert_eq!(decoded.shaders[6], GraphicsShaderDescription {
            code: 0x101d, code_bytes: 0x101e, metadata: 0x101f, metadata_bytes: 0x1020,
        });
    }

    #[test]
    fn graphics_pipeline_capture_has_strict_per_blob_and_total_limits() {
        assert!(graphics_pso_capture_call_allowed(1));
        assert!(graphics_pso_capture_call_allowed(8));
        assert!(!graphics_pso_capture_call_allowed(9));
        assert!(graphics_pso_blob_allowed(1, GRAPHICS_PSO_CAPTURE_PACKET_LIMIT, GRAPHICS_PSO_CAPTURE_PACKET_LIMIT, 0));
        assert!(!graphics_pso_blob_allowed(1, GRAPHICS_PSO_CAPTURE_PACKET_LIMIT + 1, GRAPHICS_PSO_CAPTURE_PACKET_LIMIT, 0));
        assert!(graphics_pso_blob_allowed(1, 1, GRAPHICS_PSO_CAPTURE_CODE_LIMIT, GRAPHICS_PSO_CAPTURE_TOTAL_LIMIT - 1));
        assert!(!graphics_pso_blob_allowed(1, 2, GRAPHICS_PSO_CAPTURE_CODE_LIMIT, GRAPHICS_PSO_CAPTURE_TOTAL_LIMIT - 1));
        assert!(!graphics_pso_blob_allowed(0, 1, GRAPHICS_PSO_CAPTURE_CODE_LIMIT, 0));
        assert!(!graphics_pso_blob_allowed(1, 0, GRAPHICS_PSO_CAPTURE_CODE_LIMIT, 0));
    }

    fn create_as(iid: &Iid) -> (HRESULT, This) {
        let version = CHECKED_VERSION;
        let mut device = std::ptr::null();
        let hr = create(std::ptr::null(), &version, iid, &mut device);
        (hr, device)
    }

    #[test]
    fn creation_hands_out_the_device() {
        let (hr, device) = create_as(&IID);
        assert_eq!(hr, S_OK);
        assert_eq!(device, super::device());
        // The title tests byte 0x18 before inlining a device call.
        // SAFETY: the device is 0x58 bytes.
        assert_ne!(unsafe { device.cast::<u8>().add(0x18).read() }, 0);
        assert_eq!(create_as(&[0; 16]).0, E_NOINTERFACE);
        assert_eq!(
            slot::<extern "system" fn(This) -> u32>(device, 0x38)(device),
            1
        );
        let missing = slot::<extern "system" fn() -> HRESULT>(device, 0xf0);
        assert_eq!(missing(), E_NOTIMPL);
    }

    #[test]
    fn newer_device_levels_are_the_same_device() {
        // ID3D12Device11, as the title asks for it.
        let (hr, device) = create_as(&LEVEL_IIDS[8]);
        assert_eq!((hr, device), (S_OK, super::device()));
        let mut same = std::ptr::null();
        assert_eq!(query_interface(device, &LEVEL_IIDS[4], &mut same), S_OK);
        assert_eq!(same, device);
        // A Device8 method we have not written fails without crashing.
        let missing = slot::<extern "system" fn() -> HRESULT>(device, 0x3a0);
        assert_eq!(missing(), E_NOTIMPL);
    }

    #[test]
    fn compute_pipeline_deserialization_slot_uses_the_guarded_handler() {
        type Deserialize = extern "system" fn(
            This,
            *const pipeline::deserialize::ComputeParts,
            *const Iid,
            *mut This,
        ) -> HRESULT;
        let method = slot::<Deserialize>(device(), 0x218);
        assert_eq!(
            method as *const (),
            pipeline::deserialize::compute as *const ()
        );
    }

    /// A device child, and the DXGI device, hand out the device as any
    /// interface the device itself answers to.
    #[test]
    fn the_device_is_found_at_every_level_through_others() {
        type Get = extern "system" fn(This, *const Iid, *mut This) -> HRESULT;
        let fence_iid = &crate::fence::FENCE_IIDS[0];
        let mut fence = std::ptr::null();
        assert_eq!(
            crate::fence::create(std::ptr::null(), 0, 0, fence_iid, &mut fence),
            S_OK
        );
        let get_device = slot::<Get>(fence, 0x38);
        let dxgi = dxgi::device();
        let query = slot::<Get>(dxgi, 0);
        for iid in std::iter::once(&IID).chain(&LEVEL_IIDS) {
            let mut found = std::ptr::null();
            assert_eq!(get_device(fence, iid, &mut found), S_OK, "{iid:02x?}");
            assert_eq!(found, device());
            let mut found = std::ptr::null();
            assert_eq!(query(dxgi, iid, &mut found), S_OK, "{iid:02x?}");
            assert_eq!(found, device());
        }
        // What the device is not, it is not through them either.
        let mut found = device();
        assert_eq!(get_device(fence, fence_iid, &mut found), E_NOINTERFACE);
        assert!(found.is_null());
        slot::<extern "system" fn(This) -> u32>(fence, 0x10)(fence);
    }

    /// The host's: a fence's `GetDevice` for `ID3D12Device5`.
    #[cfg(windows)]
    #[test]
    fn the_hosts_children_hand_out_newer_device_levels() {
        use windows::Win32::Graphics::Direct3D12::{
            D3D12_FENCE_FLAG_NONE, ID3D12Device5, ID3D12Fence,
        };
        let Some(host) = crate::host::host() else {
            return; // no host GPU here
        };
        // SAFETY: plain calls on the host device and its fence.
        unsafe {
            let fence: ID3D12Fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let mut device: Option<ID3D12Device5> = None;
            assert!(fence.GetDevice(&mut device).is_ok());
            assert!(device.is_some());
        }
    }

    #[test]
    fn virtual_memory_configuration_reports_user_space() {
        let mut config = VirtualMemory {
            flags: 0,
            page_table_pages: 7,
            preserved_bytes: 0,
            lowest: 0,
            highest: 0,
        };
        assert_eq!(configure_virtual_memory(&mut config), S_OK);
        assert!(0 < config.lowest && config.lowest < config.highest);
        let heap = Box::new(0u8);
        assert!((config.lowest..=config.highest).contains(&(&raw const *heap as u64)));
        assert_eq!(configure_virtual_memory(std::ptr::null_mut()), E_INVALIDARG);
    }

    #[test]
    fn feature_levels_pick_the_highest_supported() {
        type Check = extern "system" fn(This, u32, *mut c_void, u32) -> HRESULT;
        let device = device();
        let check = slot::<Check>(device, 0x68);
        let query = |levels: &[u32], size| {
            let mut query = FeatureLevels {
                count: levels.len() as u32,
                requested: levels.as_ptr(),
                highest: 0,
            };
            let hr = check(device, 2, (&raw mut query).cast(), size);
            (hr, query.highest)
        };
        let levels = [0xb000, 0xb100, 0xc000, 0xc100, 0xd000];
        assert_eq!(query(&levels, 0x18), (S_OK, 0xc100));
        assert_eq!(query(&levels, 0x10).0, E_INVALIDARG);
        assert_eq!(query(&levels[4..], 0x18).0, UNSUPPORTED);
    }
}
