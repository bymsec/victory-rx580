//! The geometry shader that produces the pixel shader's emulated
//! barycentrics (`VICTORYBARY`) and per-corner attributes (`VICTORYV1_*`,
//! `VICTORYV2_*`) for a graphics pipeline whose vertex shader does not write
//! them.
//!
//! On an unsupported host the translated pixel shader reads those inputs; the
//! emulated-mesh pass-through vertex stage writes them from scratch memory, but
//! a normal (non-mesh) vertex shader has neither the corner identity nor the
//! registers. A triangle geometry stage sees the primitive's three vertices, so
//! it can: a barycentric basis per emitted vertex (interpolated by the
//! rasterizer, exactly as the console's own weights) and each attribute at
//! input vertex 1 and 2, constant across the emitted triangle.
//!
//! The stage binds nothing and is only built at pipeline creation, from the two
//! translated shaders; it is not part of `translate`'s output.

use super::bitcode::{Attr, Term, V};
use super::container::SigElement;
use super::lower::{EMULATED_BARYCENTRICS, EMULATED_CORNER};
use super::shader::{Geometry, Shader};
use crate::dxbc::{Container, FourCC};
use crate::ShaderError;

/// Vertices emitted per primitive: one triangle.
const VERTICES: u32 = 3;

/// The scalars a geometry shader may emit per invocation (vertices times
/// output components).
const MAX_SCALARS: u32 = 1024;

/// The geometry stage for a pipeline whose pixel shader `ps_dxil` declares
/// `VICTORYBARY` / `VICTORYV1_*` / `VICTORYV2_*` inputs that the translated
/// vertex shader `vs_dxil` does not write. `Ok(None)` when there is nothing to
/// produce.
/// Vrai si le pixel shader déclare des entrées `VICTORYBARY` / `VICTORYV*`
/// qui nécessitent un geometry shader producteur de barycentriques.
pub fn ps_needs_bary_gs(ps_dxil: &[u8]) -> bool {
    let Ok(c) = Container::parse(ps_dxil) else {
        return false;
    };
    let Some(part) = c.part(FourCC::ISG1) else {
        return false;
    };
    let Ok(inputs) = super::signature(part.data) else {
        return false;
    };
    inputs.iter().any(|e| {
        e.kind == 0
            && (e.name == EMULATED_BARYCENTRICS || e.name.starts_with(EMULATED_CORNER))
    })
}

pub fn bary_producer_gs(vs_dxil: &[u8], ps_dxil: &[u8]) -> Result<Option<Vec<u8>>, ShaderError> {
    if !ps_needs_bary_gs(ps_dxil) {
        return Ok(None);
    }
    let vs_outputs = signature_of(vs_dxil, FourCC::OSG1)?;
    let ps_inputs = signature_of(ps_dxil, FourCC::ISG1)?;
    build(vs_outputs, ps_inputs).map(Some)
}

/// The rows of a container's `fourcc` part (`Vec::new` when it has none).
fn signature_of(dxil: &[u8], fourcc: FourCC) -> Result<Vec<SigElement>, ShaderError> {
    let c = Container::parse(dxil)?;
    match c.part(fourcc) {
        Some(part) => super::signature(part.data),
        None => Ok(Vec::new()),
    }
}

/// [`bary_producer_gs`] from the vertex shader's outputs and the pixel
/// shader's inputs. The geometry shader's inputs are the vertex shader's
/// outputs; its outputs are the pixel shader's inputs, so it links with both.
fn build(mut inputs: Vec<SigElement>, mut outputs: Vec<SigElement>) -> Result<Vec<u8>, ShaderError> {
    let unsupported = |what| ShaderError::Unsupported { offset: 0, what };
    if inputs.iter().any(|e| e.row.is_none()) {
        return Err(unsupported(
            "a barycentric pipeline with a vertex output without a register",
        ));
    }
    for e in &mut inputs {
        // Interpolation as `emit_program` declares a vertex shader's
        // outputs; a geometry shader's inputs carry the same modes.
        e.interp = match (e.kind, e.comp) {
            (3, _) => 4,
            (0 | 6 | 7, 9) => 2,
            (0, _) => 1,
            _ => 0,
        };
        e.usage = (1 << e.cols) - 1;
    }
    if outputs.iter().any(|e| e.row.is_none()) {
        return Err(unsupported(
            "a barycentric pixel input without a register",
        ));
    }
    for e in &mut outputs {
        // Every column of every output is written (below), so the signature
        // declares them all used, as `rect_list_gs` does; without the mask the
        // driver refuses to link the stage to the pixel shader's inputs.
        e.usage = (1 << e.cols) - 1;
        e.interp = if e.kind == 0 && e.name == EMULATED_BARYCENTRICS {
            2
        } else if e.kind == 0 && e.name.starts_with(EMULATED_CORNER) {
            1
        } else {
            match (e.kind, e.comp) {
                (3, _) => 4,
                (0 | 6 | 7, 9) => 2,
                (0, _) => 1,
                _ => 0,
            }
        };
    }
    // A geometry shader must write a position; a pixel shader need not read
    // one, so add the vertex shader's in a free row.
    if !outputs.iter().any(|e| e.kind == 3) {
        let Some(position) = inputs
            .iter()
            .find(|e| e.kind == 3 && e.comp == 9)
            .cloned()
        else {
            return Err(unsupported("a barycentric pipeline without SV_Position"));
        };
        let row = inputs
            .iter()
            .chain(outputs.iter())
            .filter_map(|e| e.row)
            .max()
            .unwrap_or(0)
            + 1;
        outputs.push(SigElement {
            row: Some(row),
            ..position
        });
    }

    // The same element key as `mesh_emu_vs_for_ps`: a named user element by
    // name (case-insensitive) and index, a system value by kind and index.
    let same = |a: &SigElement, b: &SigElement| -> bool {
        if a.kind != 0 || b.kind != 0 {
            a.kind == b.kind && a.index == b.index
        } else {
            a.name.eq_ignore_ascii_case(&b.name) && a.index == b.index
        }
    };

    /// Where one output element's columns come from.
    #[derive(Clone, Copy)]
    enum Source {
        /// A barycentric basis: at emitted vertex `k`, component `k` is one.
        Bary,
        /// Column `col` of a vertex shader output, at the emitted vertex or
        /// (for a corner attribute) at one fixed input vertex.
        Input { id: usize, vertex: Option<u32> },
        /// The geometry shader's own primitive number.
        Primitive,
        /// Zero: the vertex shader has no such element.
        Zero,
    }

    let mut sources = Vec::with_capacity(outputs.len());
    let mut primitive = None;
    for (id, o) in outputs.iter().enumerate() {
        let source = if o.kind == 0 && o.name == EMULATED_BARYCENTRICS {
            if o.cols < 3 {
                return Err(unsupported(
                    "a barycentric input narrower than three components",
                ));
            }
            if o.comp != 9 {
                return Err(unsupported("a barycentric input that is not float"));
            }
            Source::Bary
        } else if o.kind == 0 && o.name.starts_with(EMULATED_CORNER) {
            let rest = o
                .name
                .strip_prefix(EMULATED_CORNER)
                .unwrap_or_default();
            let (k, name) = rest
                .split_once('_')
                .ok_or_else(|| unsupported("a corner input without a vertex number"))?;
            let k: u32 = k
                .parse()
                .map_err(|_| unsupported("a corner input without a vertex number"))?;
            if !(1..=2).contains(&k) {
                return Err(unsupported("a corner input from a vertex other than 1 or 2"));
            }
            let target = SigElement {
                name: name.into(),
                ..o.clone()
            };
            match inputs.iter().position(|v| same(v, &target)) {
                Some(iid) => Source::Input {
                    id: iid,
                    vertex: Some(k),
                },
                None => Source::Zero,
            }
        } else if o.kind == 10 && !inputs.iter().any(|v| same(v, o)) {
            if o.comp == 9 {
                return Err(unsupported("a primitive id that is not an integer"));
            }
            let clash = outputs.iter().enumerate().any(|(other, p)| {
                other != id && p.row == o.row && p.col < o.col + o.cols && o.col < p.col + p.cols
            });
            if clash {
                return Err(unsupported(
                    "a primitive id that shares a register with another output",
                ));
            }
            primitive.get_or_insert(id);
            Source::Primitive
        } else if let Some(iid) = inputs.iter().position(|v| same(v, o)) {
            Source::Input { id: iid, vertex: None }
        } else {
            Source::Zero
        };
        sources.push(source);
    }

    let mut s = Shader::new(false);
    s.geometry = Some(Geometry {
        max_vertices: VERTICES,
    });
    s.inputs = inputs;
    let scalars: u32 = outputs.iter().map(|e| u32::from(e.cols)).sum();
    if scalars * VERTICES > MAX_SCALARS {
        return Err(unsupported(
            "a barycentric pipeline with more output components than a geometry shader emits",
        ));
    }
    s.outputs = outputs;
    let b = s.entry;

    // Every input of the three vertices: [element][column][vertex].
    let mut corners: Vec<Vec<[V; 3]>> = Vec::new();
    for id in 0..s.inputs.len() {
        let mut columns = Vec::new();
        for col in 0..s.inputs[id].cols {
            columns.push([0, 1, 2].map(|vertex| load(&mut s, id, col, vertex)));
        }
        corners.push(columns);
    }
    // The primitive number, once, for the output that carries it.
    let number = primitive.map(|_| s.op(b, "primitiveID.i32", Attr::ReadNone, s.t.i32, 108, &[]));

    let shapes: Vec<(bool, u8)> = s.outputs.iter().map(|o| (o.comp == 9, o.cols)).collect();
    let stream = s.m.i8(0);
    for vertex in 0..VERTICES as usize {
        for (id, &(float, cols)) in shapes.iter().enumerate() {
            let name = if float {
                "storeOutput.f32"
            } else {
                "storeOutput.i32"
            };
            for col in 0..cols {
                let value = match sources[id] {
                    Source::Bary => {
                        if u32::from(col) == vertex as u32 && col < 3 {
                            s.m.f32(0x3f80_0000)
                        } else {
                            s.m.f32(0)
                        }
                    }
                    Source::Primitive => number.unwrap_or_else(|| s.m.i32(0)),
                    Source::Zero => zero(&mut s, float),
                    Source::Input { id: iid, vertex: at } => {
                        let at = at.map(|k| k as usize).unwrap_or(vertex);
                        match corners.get(iid).and_then(|c| c.get(col as usize)) {
                            Some(v) => v[at],
                            None => zero(&mut s, float),
                        }
                    }
                };
                let args = [s.m.i32(id as u32), s.m.i32(0), s.m.i8(col), value];
                s.op(b, name, Attr::NoUnwind, s.t.void, 5, &args);
            }
        }
        s.op(b, "emitStream", Attr::NoUnwind, s.t.void, 97, &[stream]);
        // The strip ends after the triangle.
        if vertex == VERTICES as usize - 1 {
            s.op(b, "cutStream", Attr::NoUnwind, s.t.void, 98, &[stream]);
        }
    }
    s.m.terminate(b, Term::Ret);
    Ok(s.finish())
}

/// Column `col` of input `id` at vertex `vertex` of the triangle.
fn load(s: &mut Shader, id: usize, col: u8, vertex: u32) -> V {
    let (name, ty) = if s.inputs[id].comp == 9 {
        ("loadInput.f32", s.t.f32)
    } else {
        ("loadInput.i32", s.t.i32)
    };
    let args = [
        s.m.i32(id as u32),
        s.m.i32(0),
        s.m.i8(col),
        s.m.i32(vertex),
    ];
    let entry = s.entry;
    s.op(entry, name, Attr::ReadNone, ty, 4, &args)
}

fn zero(s: &mut Shader, float: bool) -> V {
    if float {
        s.m.f32(0)
    } else {
        s.m.i32(0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::bitcode::Term;
    use super::super::container::SigElement;
    use super::super::shader::Shader;
    use super::*;

    /// A signature element with no interpolation decided.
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

    /// A shader whose signatures are `ins`/`outs`, ending in `ret`.
    #[allow(clippy::type_complexity)]
    fn shader_with(
        pixel: bool,
        ins: &[(&str, u32, u8, u8, u32, u8)],
        outs: &[(&str, u32, u8, u8, u32, u8)],
    ) -> Vec<u8> {
        let mut s = Shader::new(pixel);
        s.inputs = ins
            .iter()
            .map(|&(n, i, k, c, r, w)| element(n, i, k, c, r, w))
            .collect();
        s.outputs = outs
            .iter()
            .map(|&(n, i, k, c, r, w)| element(n, i, k, c, r, w))
            .collect();
        s.m.terminate(s.entry, Term::Ret);
        s.finish()
    }

    #[test]
    fn a_pixel_shader_without_barycentrics_needs_no_stage() {
        let vs = shader_with(
            false,
            &[("SV_Position", 0, 3, 9, 0, 4)],
            &[("SV_Position", 0, 3, 9, 0, 4)],
        );
        let ps = shader_with(
            true,
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("TEXCOORD", 0, 0, 9, 1, 2),
            ],
            &[("SV_Target", 0, 16, 9, 0, 4)],
        );
        assert!(bary_producer_gs(&vs, &ps).unwrap().is_none());
    }

    #[test]
    fn a_barycentric_pixel_shader_gets_a_geometry_stage() {
        use crate::dxbc::{Container, FourCC};
        let vs = shader_with(
            false,
            &[("SV_Position", 0, 3, 9, 0, 4)],
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("TEXCOORD", 0, 0, 9, 1, 2),
            ],
        );
        let ps = shader_with(
            true,
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("TEXCOORD", 0, 0, 9, 1, 2),
                ("VICTORYBARY", 0, 0, 9, 2, 3),
            ],
            &[("SV_Target", 0, 16, 9, 0, 4)],
        );
        let gs = bary_producer_gs(&vs, &ps).unwrap().expect("stage");
        let c = Container::parse(&gs).unwrap();
        // Program version: geometry (2), shader model 6.6.
        assert_eq!(c.part(FourCC::DXIL).unwrap().data[..4], [0x66, 0, 2, 0]);
        let sig = |f| super::super::signature(c.part(f).unwrap().data).unwrap();
        let (ins, outs) = (sig(FourCC::ISG1), sig(FourCC::OSG1));
        // Input == vertex shader output; output == pixel shader input. The
        // container carries no interpolation mode (design §6.2).
        assert_eq!(ins.len(), 2);
        assert_eq!(outs.len(), 3);
        assert_eq!(
            (outs[2].name.as_str(), outs[2].cols, outs[2].interp),
            ("VICTORYBARY", 3, 0)
        );
        #[cfg(windows)]
        if let Ok(mut v) = super::super::validator::Validator::load(
            super::super::validator::Validator::default_path().as_deref(),
        ) {
            v.validate(&mut gs.clone())
                .expect("the barycentric geometry stage validates");
        }
    }

    #[test]
    fn corner_attributes_are_read_at_the_other_vertices() {
        let vs = shader_with(
            false,
            &[("SV_Position", 0, 3, 9, 0, 4)],
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("TEXCOORD", 0, 0, 9, 1, 2),
            ],
        );
        let ps = shader_with(
            true,
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("TEXCOORD", 0, 0, 9, 1, 2),
                ("VICTORYV1_TEXCOORD", 0, 0, 9, 2, 2),
                ("VICTORYV2_TEXCOORD", 0, 0, 9, 3, 2),
            ],
            &[("SV_Target", 0, 16, 9, 0, 4)],
        );
        let gs = bary_producer_gs(&vs, &ps).unwrap().expect("stage");
        #[cfg(windows)]
        if let Ok(mut v) = super::super::validator::Validator::load(
            super::super::validator::Validator::default_path().as_deref(),
        ) {
            v.validate(&mut gs.clone())
                .expect("the corner attributes validate");
        }
    }

    #[test]
    fn a_corner_attribute_missing_from_the_vertex_shader_is_zero_not_a_panic() {
        let vs = shader_with(
            false,
            &[("SV_Position", 0, 3, 9, 0, 4)],
            &[("SV_Position", 0, 3, 9, 0, 4)],
        );
        let ps = shader_with(
            true,
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("VICTORYV1_COLOR", 0, 0, 9, 1, 4),
            ],
            &[("SV_Target", 0, 16, 9, 0, 4)],
        );
        assert!(bary_producer_gs(&vs, &ps).unwrap().is_some());
    }

    #[test]
    fn corner_attributes_alone_still_need_the_stage() {
        let vs = shader_with(
            false,
            &[("SV_Position", 0, 3, 9, 0, 4)],
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("TEXCOORD", 0, 0, 9, 1, 2),
            ],
        );
        let ps = shader_with(
            true,
            &[
                ("SV_Position", 0, 3, 9, 0, 4),
                ("VICTORYV1_TEXCOORD", 0, 0, 9, 2, 2),
            ],
            &[("SV_Target", 0, 16, 9, 0, 4)],
        );
        assert!(bary_producer_gs(&vs, &ps).unwrap().is_some());
    }

    /// A shader whose signature elements carry explicit interpolation modes.
    #[allow(clippy::type_complexity)]
    fn mode_shader(
        pixel: bool,
        ins: &[(&str, u32, u8, u8, u32, u8, u8)],
        outs: &[(&str, u32, u8, u8, u32, u8, u8)],
    ) -> Vec<u8> {
        let mut s = Shader::new(pixel);
        s.inputs = ins
            .iter()
            .map(|&(n, i, k, c, r, w, m)| SigElement {
                interp: m,
                ..element(n, i, k, c, r, w)
            })
            .collect();
        s.outputs = outs
            .iter()
            .map(|&(n, i, k, c, r, w, m)| SigElement {
                interp: m,
                ..element(n, i, k, c, r, w)
            })
            .collect();
        s.m.terminate(s.entry, Term::Ret);
        s.finish()
    }

    /// Diagnostic: the same geometry emitter with matched modes, to separate
    /// signature-linking rules from the emitter's shape.
    #[test]
    #[cfg(windows)]
    fn geometry_link_build_for_diagnosis() {
        use super::super::bitcode::{Attr, Term};
        use super::super::host::Host;
        use crate::native::HwStage;
        let Ok(host) = Host::new(false) else {
            return;
        };
        let (vs, _) = bary_shaders();
        // A pixel shader that reads the vertex shader's two outputs and writes
        // the target: the exact shape of the rectangle stage.
        let mut ps = Shader::new(true);
        ps.inputs = vec![
            SigElement {
                interp: 4,
                usage: 15,
                ..element("SV_Position", 0, 3, 9, 0, 4)
            },
            SigElement {
                interp: 2,
                usage: 15,
                ..element("COLOR", 0, 0, 9, 1, 4)
            },
        ];
        ps.outputs = vec![SigElement {
            usage: 15,
            ..element("SV_Target", 0, 16, 9, 0, 4)
        }];
        {
            let b = ps.entry;
            for col in 0..4 {
                let args = [ps.m.i32(1), ps.m.i32(0), ps.m.i8(col), ps.m.undef(ps.t.i32)];
                let v = ps.op(b, "loadInput.f32", Attr::ReadNone, ps.t.f32, 4, &args);
                let args = [ps.m.i32(0), ps.m.i32(0), ps.m.i8(col), v];
                ps.op(b, "storeOutput.f32", Attr::NoUnwind, ps.t.void, 5, &args);
            }
            ps.m.terminate(b, Term::Ret);
        }
        let wrap = |stage, dxil| super::super::HostShader {
            stage,
            dxil,
            user_data: Vec::new(),
            samplers: Vec::new(),
            static_samplers: Vec::new(),
            root_cbvs: Vec::new(),
            root_srvs: Vec::new(),
            root_uavs: Vec::new(),
            root_indexed_views: Vec::new(),
            mesh_emulation: None,
        };
        let (v, p) = (wrap(HwStage::Vs, vs.dxil), wrap(HwStage::Ps, ps.finish()));
        let root = host.root_signature(&v, &p).unwrap();
        let without = host.pipeline_with(&root, &v.dxil, &p.dxil);
        println!("without a stage: {without:?}");
        let ins = signature_of(&v.dxil, FourCC::OSG1).unwrap();
        let outs = signature_of(&p.dxil, FourCC::ISG1).unwrap();
        let gs = build(ins, outs).unwrap();
        let with = host.pipeline_with_gs(&root, &v.dxil, Some(&gs), &p.dxil);
        println!("with our stage: {with:?}");
        let rect = super::super::rect_list_gs(&v.dxil, Some(&p.dxil)).unwrap();
        let rect = host.pipeline_with_gs(&root, &v.dxil, Some(&rect), &p.dxil);
        println!("with the rectangle stage: {rect:?}");
        let rect_gs = super::super::rect_list_gs(&v.dxil, Some(&p.dxil)).unwrap();
        let _ = std::fs::write(
            "C:/Jeux/GTA 6/experimental/victory-rx580/target/diag-ours.gs.dxil",
            &gs,
        );
        let _ = std::fs::write(
            "C:/Jeux/GTA 6/experimental/victory-rx580/target/diag-rect.gs.dxil",
            &rect_gs,
        );
    }

    /// and a pixel shader that reads the emulated barycentrics and rebuilds
    /// the attribute: `A0 + i (A1 - A0) + j (A2 - A0)`, as `vertex_input`
    /// does.
    #[cfg(windows)]
    fn bary_shaders() -> (super::super::HostShader, super::super::HostShader) {
        use super::super::bitcode::{Attr, Bin, Term};
        use crate::native::HwStage;

        let position = SigElement {
            interp: 4,
            usage: 15,
            ..element("SV_Position", 0, 3, 9, 0, 4)
        };
        let attr = |row| SigElement {
            interp: 2,
            usage: 15,
            ..element("COLOR", 0, 0, 9, row, 4)
        };
        let mut vs = Shader::new(false);
        vs.inputs = vec![
            SigElement {
                interp: 0,
                usage: 15,
                ..element("POSITION", 0, 0, 9, 0, 4)
            },
            SigElement {
                interp: 0,
                usage: 15,
                ..element("COLOR", 0, 0, 9, 1, 4)
            },
        ];
        vs.outputs = vec![position.clone(), attr(1)];
        {
            let b = vs.entry;
            for (from, to) in [(0, 0), (1, 1)] {
                for col in 0..4 {
                    let args = [
                        vs.m.i32(from),
                        vs.m.i32(0),
                        vs.m.i8(col),
                        vs.m.undef(vs.t.i32),
                    ];
                    let v = vs.op(b, "loadInput.f32", Attr::ReadNone, vs.t.f32, 4, &args);
                    let args = [vs.m.i32(to), vs.m.i32(0), vs.m.i8(col), v];
                    vs.op(b, "storeOutput.f32", Attr::NoUnwind, vs.t.void, 5, &args);
                }
            }
            vs.m.terminate(b, Term::Ret);
        }
        let mut ps = Shader::new(true);
        ps.inputs = vec![
            SigElement {
                interp: 4,
                usage: 0,
                ..position
            },
            SigElement {
                interp: 2,
                ..attr(1)
            },
            SigElement {
                interp: 2,
                ..element("VICTORYBARY", 0, 0, 9, 2, 3)
            },
            SigElement {
                interp: 1,
                ..element("VICTORYV1_COLOR", 0, 0, 9, 3, 4)
            },
            SigElement {
                interp: 1,
                ..element("VICTORYV2_COLOR", 0, 0, 9, 4, 4)
            },
        ];
        ps.outputs = vec![SigElement {
            usage: 15,
            ..element("SV_Target", 0, 16, 9, 0, 4)
        }];
        {
            let b = ps.entry;
            let load = |s: &mut Shader, id: u32, col: u8| {
                let args = [s.m.i32(id), s.m.i32(0), s.m.i8(col), s.m.undef(s.t.i32)];
                s.op(b, "loadInput.f32", Attr::ReadNone, s.t.f32, 4, &args)
            };
            let (i, j) = (load(&mut ps, 2, 1), load(&mut ps, 2, 2));
            for col in 0..4 {
                let a0 = load(&mut ps, 1, col);
                let a1 = load(&mut ps, 3, col);
                let a2 = load(&mut ps, 4, col);
                let d1 = ps.m.bin(b, Bin::Sub, a1, a0);
                let d2 = ps.m.bin(b, Bin::Sub, a2, a0);
                let i1 = ps.m.bin(b, Bin::Mul, i, d1);
                let j2 = ps.m.bin(b, Bin::Mul, j, d2);
                let sum = ps.m.bin(b, Bin::Add, i1, j2);
                let v = ps.m.bin(b, Bin::Add, a0, sum);
                let args = [ps.m.i32(0), ps.m.i32(0), ps.m.i8(col), v];
                ps.op(b, "storeOutput.f32", Attr::NoUnwind, ps.t.void, 5, &args);
            }
            ps.m.terminate(b, Term::Ret);
        }
        let host = |stage, s: Shader| super::super::HostShader {
            stage,
            dxil: s.finish(),
            user_data: Vec::new(),
            samplers: Vec::new(),
            static_samplers: Vec::new(),
            root_cbvs: Vec::new(),
            root_srvs: Vec::new(),
            root_uavs: Vec::new(),
            root_indexed_views: Vec::new(),
            mesh_emulation: None,
        };
        (host(HwStage::Vs, vs), host(HwStage::Ps, ps))
    }

    /// With the stage, every covered texel carries the attribute rebuilt
    /// from the interpolated barycentrics and the two corner inputs; a
    /// triangle whose corners are `e0`, `e1`, `e2` gets `(1-i-j, i, j, 1)`.
    #[test]
    #[cfg(windows)]
    fn barycentrics_are_correct() {
        use super::super::host::{Draw, Host};
        let Ok(host) = Host::new(false) else {
            eprintln!("no SM 6.6 device; skipped");
            return;
        };
        let (vs, ps) = bary_shaders();
        let _ = std::fs::write(
            "C:/Jeux/GTA 6/experimental/victory-rx580/target/diag-real.ps.dxil",
            &ps.dxil,
        );
        let _ = std::fs::write(
            "C:/Jeux/GTA 6/experimental/victory-rx580/target/diag-real.vs.dxil",
            &vs.dxil,
        );
        if let Ok(mut v) = super::super::validator::Validator::load(
            super::super::validator::Validator::default_path().as_deref(),
        ) {
            v.validate(&mut vs.dxil.clone()).unwrap();
            v.validate(&mut ps.dxil.clone()).unwrap();
        }
        let gs = bary_producer_gs(&vs.dxil, &ps.dxil)
            .unwrap()
            .expect("stage");
        if let Ok(mut v) = super::super::validator::Validator::load(
            super::super::validator::Validator::default_path().as_deref(),
        ) {
            v.validate(&mut gs.clone()).unwrap();
        }
        let root = host.root_signature(&vs, &ps).unwrap();
        // Clips to (-1,-1), (1,-1), (-1,1) with w = 1; the attribute's three
        // corners are the three unit vectors.
        let vertices: Vec<f32> = [
            (-1.0f32, -1.0f32, 1.0f32, 0.0, 0.0, 1.0),
            (1.0, -1.0, 0.0, 1.0, 0.0, 1.0),
            (-1.0, 1.0, 0.0, 0.0, 1.0, 1.0),
        ]
        .iter()
        .flat_map(|&(x, y, r, g, b, a)| [x, y, 0.5, 1.0, r, g, b, a])
        .collect();
        let size = (16, 16);
        let draw = |gs: Option<&[u8]>| -> Result<Vec<[f32; 4]>, String> {
            let pso = host.pipeline_with_gs(&root, &vs.dxil, gs, &ps.dxil)?;
            let d = Draw {
                roots: Vec::new(),
                textures: &[],
                samplers: &[],
                vertices: &vertices,
                stride: 32,
                size,
                mesh_groups: 0,
            };
            host.draw(&root, &pso, &d)
        };
        let got = draw(Some(&gs[..])).expect("the pipeline with the geometry stage");
        let (w, h) = size;
        for y in 0..h {
            for x in 0..w {
                let xn = (x as f32 + 0.5) / (w as f32 / 2.0) - 1.0;
                let yn = 1.0 - (y as f32 + 0.5) / (h as f32 / 2.0);
                let (i, j) = ((xn + 1.0) / 2.0, (yn + 1.0) / 2.0);
                let texel = got[(y * w + x) as usize];
                if i + j < 1.0 - 1e-3 {
                    let want = [1.0 - i - j, i, j, 1.0];
                    assert!(
                        texel.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4),
                        "texel ({x},{y}) is {texel:?}, not {want:?}"
                    );
                } else if i + j > 1.0 + 1e-3 {
                    assert_eq!(texel, [0.0; 4], "texel ({x},{y}) outside the triangle");
                }
            }
        }
        // Without the stage the pixel shader reads inputs the vertex shader
        // never writes: creation should refuse (as the runtime does) or the
        // picture must differ.
        match draw(None) {
            Ok(plain) => assert_ne!(plain, got, "the geometry stage is required"),
            Err(_) => {}
        }
    }
}
