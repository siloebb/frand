// Cel shading: banded light, tinted shadow, rim glow.
import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_functions,
    skinning,
    morph::{layer_count, weight_at, morph_position},
    forward_io::{Vertex, UncompressedVertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Toon {
    color: vec4<f32>,
    shadow: vec4<f32>,  // color of the part in shadow
    light: vec4<f32>,     // xyz = direction to the light, w = 1 with no shadow at all (eye, mouth)
    tweak: vec4<f32>,  // x = where the shadow starts, y = softness, z = bands (2 or 3), w = rim glow
    glow: vec4<f32>,  // x = 1 if it has a texture, y = 1 if the color comes from the palette
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> m: Toon;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var palette: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var palette_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var shadows: texture_3d<f32>; // any color -> its color in shadow
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var shadows_s: sampler;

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
    }
    return v;
}

// Same as Bevy's, but the shape key moves the point and NOT the normal: the face shadow does not shake when blinking and talking.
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

    out.world_position = mesh_functions::mesh_position_local_to_world(world, vec4(v.position, 1.0));
    out.world_normal = normal;
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vin.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front_face: bool) -> @location(0) vec4<f32> {
    var color = m.color;
    var shine = 0.0;
    var dark = m.shadow.rgb;
@if(VERTEX_UVS_A)
    if m.glow.x > 0.5 { // the piece's own texture: the shadow comes from each point
        let t = textureSample(palette, palette_s, in.uv);
        if t.a < 0.5 { discard; }
        color = vec4(color.rgb * t.rgb, 1.0);
        dark = textureSampleLevel(shadows, shadows_s, (pow(color.rgb, vec3(1.0 / 2.2)) * 32.0 + 0.5) / 33.0, 0.0).rgb;
    }
@if(VERTEX_UVS_A)
    if m.glow.y > 0.5 { let p = textureSample(palette, palette_s, in.uv); color = vec4(p.rgb, 1.0); shine = p.a; } // in the alpha: how much it glows
    if m.light.w > 0.5 { return vec4(color.rgb * (1.0 + 4.0 * shine), color.a); }
    var n = normalize(in.world_normal);
    if !front_face { n = -n; }
    let l = normalize(m.light.xyz);
    let v = normalize(view.world_position.xyz - in.world_position.xyz);
    let nl = dot(n, l) * 0.5 + 0.5;
    let s = max(m.tweak.y, fwidth(nl)); // never jagged
    let lit = smoothstep(m.tweak.x - s, m.tweak.x + s, nl);
    var tone = mix(dark, color.rgb, lit);
    if m.tweak.z > 2.5 { // third band: deeper shadow
        let x = m.tweak.x - 0.24;
        let darkens = min(dark / max(color.rgb, vec3(0.001)), vec3(1.0));
        tone = mix(tone * mix(darkens, vec3(1.0), 0.45), tone, smoothstep(x - s, x + s, nl));
    }
    // rim glow, only on the light side
    let nv = 1.0 - max(dot(n, v), 0.0);
    let f = max(fwidth(nv), 0.02);
    let rim = smoothstep(0.72 - f, 0.72 + f, nv) * lit * m.tweak.w;
    return vec4(mix(tone, vec3(1.0), rim), color.a);
}
