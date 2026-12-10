//! Adapters between `ephemeral-shader-exp` and `ephemeral-shader` types so
//! `ephemeral-gpu` can route translations to the experimental crate without
//! duplicating downstream pipeline or draw structures.

use crate::{HwStage, RootType, emit};

fn to_stable_stage(stage: HwStage) -> ephemeral_shader::HwStage {
    match stage {
        HwStage::Ls => ephemeral_shader::HwStage::Ls,
        HwStage::Hs => ephemeral_shader::HwStage::Hs,
        HwStage::Es => ephemeral_shader::HwStage::Es,
        HwStage::Gs => ephemeral_shader::HwStage::Gs,
        HwStage::Vs => ephemeral_shader::HwStage::Vs,
        HwStage::Ps => ephemeral_shader::HwStage::Ps,
        HwStage::Ms => ephemeral_shader::HwStage::Ms,
        HwStage::Cs => ephemeral_shader::HwStage::Cs,
    }
}

fn to_stable_root_type(root: RootType) -> ephemeral_shader::RootType {
    match root {
        RootType::Constants => ephemeral_shader::RootType::Constants,
        RootType::Descriptor => ephemeral_shader::RootType::Descriptor,
        RootType::Table => ephemeral_shader::RootType::Table,
        RootType::ImmediateSampler => ephemeral_shader::RootType::ImmediateSampler,
        RootType::ResourceHeap => ephemeral_shader::RootType::ResourceHeap,
        RootType::SamplerHeap => ephemeral_shader::RootType::SamplerHeap,
        RootType::Other(n) => ephemeral_shader::RootType::Other(n),
    }
}

fn to_stable_host_shader(s: emit::HostShader) -> ephemeral_shader::emit::HostShader {
    ephemeral_shader::emit::HostShader {
        stage: to_stable_stage(s.stage),
        dxil: s.dxil,
        user_data: s
            .user_data
            .into_iter()
            .map(|u| ephemeral_shader::emit::UserData {
                index: u.index,
                slot: u.slot,
                root: to_stable_root_type(u.root),
                dword: u.dword,
            })
            .collect(),
        samplers: s.samplers,
        static_samplers: s
            .static_samplers
            .into_iter()
            .map(|sm| ephemeral_shader::emit::StaticSampler {
                filter: sm.filter,
                address: sm.address,
                mip_lod_bias: sm.mip_lod_bias,
                max_anisotropy: sm.max_anisotropy,
                comparison: sm.comparison,
                border: sm.border,
                min_lod: sm.min_lod,
                max_lod: sm.max_lod,
            })
            .collect(),
        root_cbvs: s.root_cbvs,
        root_srvs: s.root_srvs,
        root_uavs: s.root_uavs,
        root_indexed_views: s
            .root_indexed_views
            .into_iter()
            .map(|v| ephemeral_shader::resource::RootIndexedView {
                table_slot: v.table_slot,
                constant_slot: v.constant_slot,
                constant_dword: v.constant_dword,
                byte_offset: v.byte_offset,
                shift: v.shift,
            })
            .collect(),
        half_views: s.half_views,
    }
}

/// Translates `container` with the experimental translator, returning the
/// shared `ephemeral_shader::emit::HostShader` representation.
pub fn translate_host(
    container: &[u8],
    wide_first: bool,
    masked: bool,
) -> Result<ephemeral_shader::emit::HostShader, String> {
    let run = || emit::with_wide_first(wide_first, || emit::translate(container));
    let translated = if masked {
        emit::with_pixel_mask(run)
    } else {
        run()
    }
    .map_err(|e| e.to_string())?;
    Ok(to_stable_host_shader(translated))
}

/// Translates a mesh shader container into raw vertex/index UAV compute code
/// (and an optional direct vertex shader when `EPHEMERAL_MESH_VS` applies)
/// using the experimental translator.
pub fn translate_mesh_as_compute_with_vs_host(
    container: &[u8],
) -> Result<
    (
        ephemeral_shader::emit::HostShader,
        Option<ephemeral_shader::emit::HostShader>,
        ephemeral_shader::emit::MeshAsCompute,
    ),
    String,
> {
    let (compute, vertex, layout) =
        emit::translate_mesh_as_compute_with_vs(container).map_err(|e| e.to_string())?;
    Ok((
        to_stable_host_shader(compute),
        vertex.map(to_stable_host_shader),
        ephemeral_shader::emit::MeshAsCompute {
            max_vertices: layout.max_vertices,
            max_primitives: layout.max_primitives,
            vertex_dwords: layout.vertex_dwords,
        },
    ))
}

/// Translates a mesh shader container into raw vertex/index UAV compute code
/// using the experimental translator.
pub fn translate_mesh_as_compute_host(
    container: &[u8],
) -> Result<
    (
        ephemeral_shader::emit::HostShader,
        ephemeral_shader::emit::MeshAsCompute,
    ),
    String,
> {
    let (compute, layout) =
        emit::translate_mesh_as_compute(container).map_err(|e| e.to_string())?;
    Ok((
        to_stable_host_shader(compute),
        ephemeral_shader::emit::MeshAsCompute {
            max_vertices: layout.max_vertices,
            max_primitives: layout.max_primitives,
            vertex_dwords: layout.vertex_dwords,
        },
    ))
}
