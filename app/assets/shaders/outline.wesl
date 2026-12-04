// Outline: the same mesh, fattened along the normal and turned inside out.
// Copy of Bevy's mesh.wesl (morph + bones) with the push at the end.
import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_functions,
    skinning,
    morph::{layer_count, weight_at, morph_position, morph_normal},
    forward_io::{Vertex, UncompressedVertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Outline {
    color: vec4<f32>,
    measure: vec4<f32>, // x = pixels, y = maximum in the world, z = 1 if it has a texture
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> m: Outline;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tex_s: sampler;

@if(MORPH_TARGETS)
fn deform(vin: UncompressedVertex, inst: u32) -> UncompressedVertex {
    var v = vin;
    let i = v.index - mesh[inst].first_vertex_index;
    let d = mesh[inst].morph_descriptor_index;
    let n = layer_count(d);
    for (var k: u32 = 0u; k < n; k++) {
        let w = weight_at(k, d);
        if w == 0.0 { continue; }
        v.position += w * morph_position(i, k, d);
        v.normal += w * morph_normal(i, k, d);
    }
    return v;
}

@vertex
fn vertex(vin: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let base = decompress_vertex(vin, vin.instance_index);
@if(MORPH_TARGETS)
    let v = deform(base, vin.instance_index);
@else
    let v = base;

@if(SKINNED)
    let world = skinning::skin_model(v.joint_indices, v.joint_weights, vin.instance_index);
@else
    let world = mesh_functions::get_world_from_local(vin.instance_index);

@if(SKINNED)
    let normal = normalize(skinning::skin_normals(world, v.normal));
@else
    let normal = normalize(mesh_functions::mesh_normal_local_to_world(v.normal, vin.instance_index));

    var p = mesh_functions::mesh_position_local_to_world(world, vec4(v.position, 1.0));
    let depth = position_world_to_clip(p.xyz).w;
    let pixel = 2.0 * depth / (view.clip_from_view[1][1] * view.viewport.w);
    // where the shape key moves (eyelid, lip) the outline vanishes: it poked through the skin there
    let still = 1.0 - smoothstep(0.0005, 0.004, length(v.position - base.position));
    p = vec4(p.xyz + normal * min(m.measure.x * pixel, m.measure.y) * still, 1.0);
    out.world_position = p;
    out.world_normal = normal;
    out.position = position_world_to_clip(p.xyz);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vin.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
@if(VERTEX_UVS_A)
    if m.measure.z > 0.5 { let t = textureSample(tex, tex_s, in.uv); if t.a < 0.5 { discard; } return vec4(m.color.rgb * t.rgb, 1.0); }
    return m.color;
}
