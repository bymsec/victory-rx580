//! Console pipelines handed back with a shader's native code and metadata.
//!
//! `DeserializeComputePipelineStateX` (device method 0x218) identifies its
//! shader by the console digest in the metadata. When that exact container was
//! already seen, use the runtime's ordinary compute pipeline path. A missing
//! or malformed digest keeps the existing `E_NOTIMPL` fallback.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use crate::object::{Iid, This, E_INVALIDARG, E_NOTIMPL, HRESULT};

use super::Shader;

type Hash = [u8; 16];

/// `D3D12XBOX_DESERIALIZE_SHADER`, in the console's field order.
#[repr(C)]
struct ShaderParts {
    _code: usize,
    _code_size: usize,
    meta: usize,
    meta_size: usize,
}

/// `D3D12XBOX_DESERIALIZE_COMPUTE_PIPELINE_STATE`.
#[repr(C)]
pub(crate) struct ComputeParts {
    _root: usize,
    _packet: usize,
    _packet_size: usize,
    _meta: usize,
    _meta_size: usize,
    cs: ShaderParts,
}

static SEEN: Mutex<Option<HashMap<Hash, Arc<Shader>>>> = Mutex::new(None);
static MADE: AtomicU32 = AtomicU32::new(0);
static MISSED: AtomicU32 = AtomicU32::new(0);
const MAX_METADATA: usize = 1 << 20;

/// Remember the native digest carried by a shader container, if it has one.
pub(super) fn note(shader: &Arc<Shader>) {
    if shader.stage != "compute" {
        return;
    }
    use victory_shader::{Container, FourCC};

    let Ok(container) = Container::parse(&shader.container) else {
        return;
    };
    let Some(digest) = container
        .part(FourCC::HASH)
        .and_then(|part| part.data.get(4..20))
        .and_then(|bytes| bytes.try_into().ok())
    else {
        return;
    };
    SEEN.lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .entry(digest)
        .or_insert_with(|| shader.clone());
}

/// The console digest is tagged 0x43, 0x1c bytes from the metadata's end.
fn metadata_hash(meta: &[u8]) -> Option<Hash> {
    let tag = meta.len().checked_sub(0x20)?;
    if meta.get(tag..tag + 4)? != [0x43, 0, 0, 0] {
        return None;
    }
    meta.get(tag + 4..tag + 20)?.try_into().ok()
}

fn find(hash: &Hash) -> Option<Arc<Shader>> {
    SEEN.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()?
        .get(hash)
        .filter(|shader| shader.stage == "compute")
        .cloned()
}

/// Device method 0x218: reconstruct a compute pipeline only when its metadata
/// digest matches an exact shader container already supplied by the title.
pub(crate) extern "system" fn compute(
    _: This,
    desc: *const ComputeParts,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    if !out.is_null() {
        // SAFETY: the title passes its output pointer.
        unsafe { *out = std::ptr::null() };
    }
    if out.is_null() {
        return E_INVALIDARG;
    }
    let Some(desc) = read_description(desc) else {
        return E_INVALIDARG;
    };
    if desc.cs.meta == 0 || desc.cs.meta_size < 0x20 || desc.cs.meta_size > MAX_METADATA {
        note_miss(None);
        return E_NOTIMPL;
    }
    let Some(hash) = read_metadata_hash(desc.cs.meta, desc.cs.meta_size) else {
        note_miss(None);
        return E_NOTIMPL;
    };
    let Some(shader) = find(&hash) else {
        note_miss(Some(hash));
        return E_NOTIMPL;
    };

    let made = MADE.fetch_add(1, Relaxed) + 1;
    if made <= 4 || made.is_power_of_two() {
        tracing::info!(made, shader = %shader.hash, "a deserialized compute pipeline reused its matching shader container");
    }
    super::hand_out(
        vec![shader],
        #[cfg(windows)]
        None,
        iid,
        out,
    )
}

/// Only the final 32 bytes carry the tag and digest, so copy that small tail
/// instead of trusting or allocating for the title-provided metadata length.
#[cfg(windows)]
fn read_metadata_hash(address: usize, size: usize) -> Option<Hash> {
    let tail = address.checked_add(size.checked_sub(0x20)?)?;
    let mut bytes = [0; 0x20];
    crate::host::read_into(tail as *const u8, &mut bytes)
        .then(|| metadata_hash(&bytes))
        .flatten()
}

#[cfg(not(windows))]
fn read_metadata_hash(_: usize, _: usize) -> Option<Hash> {
    None
}

/// Read the title-owned ABI struct through the runtime's guarded copy path.
#[cfg(windows)]
fn read_description(desc: *const ComputeParts) -> Option<ComputeParts> {
    if desc.is_null() {
        return None;
    }
    let mut value = std::mem::MaybeUninit::<ComputeParts>::uninit();
    // SAFETY: the destination is a local struct whose complete byte range is
    // writable; the runtime guards the title-owned source address.
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(
            value.as_mut_ptr().cast::<u8>(),
            std::mem::size_of::<ComputeParts>(),
        )
    };
    crate::host::read_into(desc.cast(), bytes).then(|| {
        // SAFETY: read_into succeeded for every byte of this plain integer
        // ABI struct, so it is fully initialized.
        unsafe { value.assume_init() }
    })
}

#[cfg(not(windows))]
fn read_description(_: *const ComputeParts) -> Option<ComputeParts> {
    None
}

fn note_miss(hash: Option<Hash>) {
    let missed = MISSED.fetch_add(1, Relaxed) + 1;
    if missed <= 4 || missed.is_power_of_two() {
        tracing::warn!(missed, ?hash, "a deserialized compute pipeline had no matching shader container; preserving the title fallback");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container(hash: Hash) -> Vec<u8> {
        let total = 0x20 + 4 + 8 + 20;
        let mut bytes = Vec::with_capacity(total);
        bytes.extend_from_slice(b"DXBC");
        bytes.extend_from_slice(&[0; 16]);
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&(total as u32).to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&0x24u32.to_le_bytes());
        bytes.extend_from_slice(b"HASH");
        bytes.extend_from_slice(&20u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&hash);
        bytes
    }

    fn metadata(hash: Hash) -> Vec<u8> {
        let mut bytes = vec![0; 0x20];
        bytes[..4].copy_from_slice(&[0x43, 0, 0, 0]);
        bytes[4..20].copy_from_slice(&hash);
        bytes
    }

    #[test]
    fn metadata_digest_matches_the_container_hash_part() {
        let digest = [0xa7; 16];
        let bytes = container(digest);
        let meta = metadata(digest);
        assert_eq!(metadata_hash(&meta), Some(digest));
        note(&super::super::shader("compute", &bytes));
        assert!(find(&digest).is_some());
    }

    #[test]
    fn malformed_metadata_is_refused() {
        assert_eq!(metadata_hash(&[]), None);
        assert_eq!(metadata_hash(&[0; 0x20]), None);
        assert_eq!(read_metadata_hash(0, 0), None);
    }

    #[test]
    fn compute_description_matches_the_console_abi_size() {
        assert_eq!(
            std::mem::size_of::<ComputeParts>(),
            9 * std::mem::size_of::<usize>()
        );
    }

    #[test]
    fn only_compute_containers_are_eligible_for_reuse() {
        let digest = [0x19; 16];
        let vertex = container(digest);
        note(&super::super::shader("vertex", &vertex));
        assert!(find(&digest).is_none());

        // The vertex-stage container with this digest was not indexed; the
        // compute-stage version is the one this entry point may hand out.
        let mut compute = container(digest);
        compute[4] = 1;
        note(&super::super::shader("compute", &compute));
        assert_eq!(find(&digest).unwrap().stage, "compute");
    }

    #[cfg(windows)]
    #[test]
    fn compute_slot_hands_out_only_a_matching_seen_container() {
        use super::super::PIPELINE_IIDS;

        let digest = [0x5d; 16];
        let bytes = container(digest);
        let metadata = metadata(digest);
        note(&super::super::shader("compute", &bytes));
        let desc = ComputeParts {
            _root: 0,
            _packet: 0,
            _packet_size: 0,
            _meta: 0,
            _meta_size: 0,
            cs: ShaderParts {
                _code: 0,
                _code_size: 0,
                meta: metadata.as_ptr() as usize,
                meta_size: metadata.len(),
            },
        };
        let mut pipeline = std::ptr::null();
        assert_eq!(
            compute(std::ptr::null(), &desc, &PIPELINE_IIDS[0], &mut pipeline),
            crate::object::S_OK
        );
        assert!(!pipeline.is_null());
        crate::object::slot::<extern "system" fn(This) -> u32>(pipeline, 0x10)(pipeline);
    }

    #[cfg(windows)]
    #[test]
    fn compute_slot_preserves_fallback_on_an_unknown_hash() {
        let metadata = metadata([0xee; 16]);
        let desc = ComputeParts {
            _root: 0,
            _packet: 0,
            _packet_size: 0,
            _meta: 0,
            _meta_size: 0,
            cs: ShaderParts {
                _code: 0,
                _code_size: 0,
                meta: metadata.as_ptr() as usize,
                meta_size: metadata.len(),
            },
        };
        let mut pipeline = std::ptr::null();
        assert_eq!(
            compute(
                std::ptr::null(),
                &desc,
                &super::super::PIPELINE_IIDS[0],
                &mut pipeline
            ),
            E_NOTIMPL
        );
        assert!(pipeline.is_null());
    }

    #[cfg(windows)]
    #[test]
    fn invalid_description_and_metadata_addresses_fall_back_safely() {
        let mut pipeline = std::ptr::null();
        assert_eq!(
            compute(
                std::ptr::null(),
                1usize as *const ComputeParts,
                &super::super::PIPELINE_IIDS[0],
                &mut pipeline,
            ),
            E_INVALIDARG
        );
        assert!(pipeline.is_null());

        let desc = ComputeParts {
            _root: 0,
            _packet: 0,
            _packet_size: 0,
            _meta: 0,
            _meta_size: 0,
            cs: ShaderParts {
                _code: 0,
                _code_size: 0,
                meta: 1,
                meta_size: 0x20,
            },
        };
        assert_eq!(
            compute(
                std::ptr::null(),
                &desc,
                &super::super::PIPELINE_IIDS[0],
                &mut pipeline,
            ),
            E_NOTIMPL
        );
        assert!(pipeline.is_null());
    }
}
