//! The vertex shader that draws a mesh program run as compute
//! ([`super::translate_mesh_as_compute`]) on hosts without mesh shaders.
//! The compute shader leaves each group's vertices in the root UAV
//! `SLOT_MESH_VERTICES` (`vertex_dwords` dwords a vertex, dword `row * 4 +
//! column` of the vertex signature) and their triangles as indices. The
//! draw uses `SV_VertexID` to read an index and then a vertex from the
//! two root UAVs, and outputs it with the
//! mesh program's vertex signature, register for register, so it links with
//! the title's pixel shader.

use super::bitcode::{Attr, Bin, Cast, Term};
use super::container::SigElement;
use super::shader::{SLOT_MESH_INDICES, SLOT_MESH_VERTICES, Shader};
use crate::ShaderError;
use crate::dxbc::{Container, FourCC};

/// The vertex shader (a DXIL container) for the mesh program whose mesh
/// translation is `ms` (its [`super::HostShader::dxil`], for the vertex
/// signature) and whose compute translation has `vertex_dwords` dwords a
/// vertex ([`super::MeshAsCompute::vertex_dwords`]).
pub fn mesh_vertex_shader(ms: &[u8], vertex_dwords: u32) -> Result<Vec<u8>, ShaderError> {
    let c = Container::parse(ms)?;
    let outputs = match c.part(FourCC::OSG1) {
        Some(part) => super::signature(part.data)?,
        None => Vec::new(),
    };
    super::trace::event(
        "mesh.vertex",
        format_args!("stride_dwords={vertex_dwords} outputs={outputs:?}"),
    );
    build(outputs, vertex_dwords)
}

fn build(mut outputs: Vec<SigElement>, vertex_dwords: u32) -> Result<Vec<u8>, ShaderError> {
    let unsupported = |what| ShaderError::Unsupported { offset: 0, what };
    if outputs.iter().any(|e| e.row.is_none()) {
        return Err(unsupported("a mesh vertex output without a register"));
    }
    if super::lower::mesh_vertex_dwords(&outputs) != vertex_dwords {
        return Err(unsupported(
            "a mesh vertex signature unlike its compute translation's",
        ));
    }
    for e in &mut outputs {
        // Interpolation as a vertex shader's outputs are declared (`rect.rs`).
        e.interp = match (e.kind, e.comp) {
            (3, _) => 4,
            (0 | 6 | 7, 9) => 2,
            (0, _) => 1,
            _ => 0,
        };
        e.usage = (1 << e.cols) - 1;
    }
    let mut s = Shader::new(false);
    s.inputs = vec![SigElement {
        name: "SV_VertexID".into(),
        index: 0,
        kind: 1,
        comp: 5,
        interp: 0,
        row: Some(0),
        col: 0,
        cols: 1,
        usage: 1,
        half: false,
    }];
    s.outputs = outputs.clone();
    let b = s.entry;
    let (i32t, void) = (s.t.i32, s.t.void);
    let res = s.m.named_struct("dx.types.ResRet.i32", vec![i32t; 5]);
    let iu = s.m.undef(i32t);
    let args = [s.m.i32(0), s.m.i32(0), s.m.i8(0), iu];
    let index = s.op(b, "loadInput.i32", Attr::ReadNone, i32t, 4, &args);
    // A plain (not indexed) draw: vertex n of the draw is index n of the
    // compute shader's index buffer, which names the vertex. Both buffers
    // stay unordered-access views (root UAVs), so nothing changes state
    // between the compute shader and the draw.
    let indices = s.root_uav_handle(SLOT_MESH_INDICES);
    let k3 = s.m.i32(3);
    let k12 = s.m.i32(12);
    let k0 = s.m.i32(0);
    let k1 = s.m.i32(1);
    let tri = s.m.bin(b, Bin::UDiv, index, k3);
    let corner = s.m.bin(b, Bin::URem, index, k3);
    let tri_at = s.m.bin(b, Bin::Mul, tri, k12);
    let align = s.m.i32(4);
    let mask3 = s.m.i8(7);
    let tri_r = s.op(
        b,
        "rawBufferLoad.i32",
        Attr::ReadOnly,
        res,
        139,
        &[indices, tri_at, iu, mask3, align],
    );
    let i0 = s.m.extract(b, tri_r, 0);
    let i1 = s.m.extract(b, tri_r, 1);
    let i2 = s.m.extract(b, tri_r, 2);
    let d01 = s.m.cmp(b, super::bitcode::pred::EQ, i0, i1);
    let d12 = s.m.cmp(b, super::bitcode::pred::EQ, i1, i2);
    let d02 = s.m.cmp(b, super::bitcode::pred::EQ, i0, i2);
    let d12_02 = s.m.bin(b, Bin::Or, d12, d02);
    let is_deg = s.m.bin(b, Bin::Or, d01, d12_02);
    let deg = s.m.new_block();
    let live = s.m.new_block();
    s.m.terminate(b, Term::CondBr(is_deg, deg, live));

    // Unused/degenerate meshlet primitives skip all vertex attribute loads
    // and emit quiet NaN in `SV_Position` so the rasterizer culls them.
    let fqnan = s.m.f32(0x7fc0_0000);
    let izero = s.m.i32(0);
    for (id, e) in outputs.iter().enumerate() {
        for col in 0..e.cols {
            let (name, v) = if e.comp == 9 {
                ("storeOutput.f32", fqnan)
            } else {
                ("storeOutput.i32", izero)
            };
            let args = [s.m.i32(id as u32), k0, s.m.i8(col), v];
            s.op(deg, name, Attr::NoUnwind, void, 5, &args);
        }
    }
    s.m.terminate(deg, Term::Ret);

    let c0 = s.m.cmp(live, super::bitcode::pred::EQ, corner, k0);
    let c1 = s.m.cmp(live, super::bitcode::pred::EQ, corner, k1);
    let v12 = s.m.select(live, c1, i1, i2);
    let vertex = s.m.select(live, c0, i0, v12);
    let stride = s.m.i32(vertex_dwords * 4);
    let base = s.m.bin(live, Bin::Mul, vertex, stride);
    let vertices = s.root_uav_handle(SLOT_MESH_VERTICES);
    for (id, e) in outputs.iter().enumerate() {
        let dword = super::lower::mesh_vertex_dword(e, 0).expect("checked above");
        let offset = s.m.i32(dword * 4);
        let at = s.m.bin(live, Bin::Add, base, offset);
        let mask = s.m.i8(((1u8 << e.cols) - 1) & 0xf);
        let r = s.op(
            live,
            "rawBufferLoad.i32",
            Attr::ReadOnly,
            res,
            139,
            &[vertices, at, iu, mask, align],
        );
        for col in 0..e.cols {
            let word = s.m.extract(live, r, u32::from(col));
            let (name, v) = if e.comp == 9 {
                (
                    "storeOutput.f32",
                    s.m.cast(live, Cast::Bitcast, word, s.t.f32),
                )
            } else {
                ("storeOutput.i32", word)
            };
            let args = [s.m.i32(id as u32), k0, s.m.i8(col), v];
            s.op(live, name, Attr::NoUnwind, void, 5, &args);
        }
    }
    s.m.terminate(live, Term::Ret);
    Ok(s.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(name: &str, index: u32, kind: u8, comp: u8, row: u32, cols: u8) -> SigElement {
        SigElement {
            name: name.into(),
            index,
            kind,
            comp,
            interp: 0,
            row: Some(row),
            col: 0,
            cols,
            usage: 0,
            half: false,
        }
    }

    #[test]
    fn mesh_scratch_keeps_packed_columns_and_sparse_rows() {
        let position = element("SV_Position", 0, 3, 9, 0, 4);
        let mut uv = element("TEXCOORD", 0, 0, 9, 3, 2);
        uv.col = 2;
        assert_eq!(
            super::super::lower::mesh_vertex_dword(&position, 3),
            Some(3)
        );
        assert_eq!(super::super::lower::mesh_vertex_dword(&uv, 0), Some(14));
        assert_eq!(super::super::lower::mesh_vertex_dword(&uv, 1), Some(15));
        let outputs = [position, uv];
        assert_eq!(super::super::lower::mesh_vertex_dwords(&outputs), 16);
        assert!(build(outputs.into(), 16).is_ok());
    }

    /// A position, a float interpolant and an integer one: a vertex shader
    /// with those outputs and one vertex-id input, which the validator,
    /// where there is one, accepts; a layout unlike the outputs' is refused.
    #[test]
    fn the_mesh_vertex_stage_is_a_vertex_shader() {
        let outputs = vec![
            element("SV_Position", 0, 3, 9, 0, 4),
            element("TEXCOORD", 0, 0, 9, 1, 4),
            element("TEXCOORD", 1, 0, 5, 2, 2),
        ];
        let vs = build(outputs.clone(), 12).unwrap();
        let c = Container::parse(&vs).unwrap();
        // Program version: vertex (1), shader model 6.6.
        assert_eq!(c.part(FourCC::DXIL).unwrap().data[..4], [0x66, 0, 1, 0]);
        let sig = |fourcc| super::super::signature(c.part(fourcc).unwrap().data).unwrap();
        let (ins, outs) = (sig(FourCC::ISG1), sig(FourCC::OSG1));
        assert_eq!((ins.len(), ins[0].kind), (1, 1));
        assert_eq!(outs.len(), 3);
        for (a, b) in outs.iter().zip(&outputs) {
            assert_eq!(
                (&a.name, a.index, a.row, a.cols, a.comp),
                (&b.name, b.index, b.row, b.cols, b.comp)
            );
        }
        assert!(build(outputs, 8).is_err());
        #[cfg(windows)]
        if let Ok(mut v) = super::super::validator::Validator::load(
            super::super::validator::Validator::default_path().as_deref(),
        ) {
            v.validate(&mut vs.clone()).unwrap();
        }
    }
}
