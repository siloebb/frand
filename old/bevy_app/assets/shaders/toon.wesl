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
    cor: vec4<f32>,
    sombra: vec4<f32>,  // color of the part in shadow
    luz: vec4<f32>,     // xyz = direction to the light, w = 1 with no shadow at all (eye, mouth)
    ajuste: vec4<f32>,  // x = where the shadow starts, y = softness, z = bands (2 or 3), w = rim glow
    brilho: vec4<f32>,  // x = 1 if it has a texture, y = 1 if the color comes from the palette
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> m: Toon;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var paleta: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var paleta_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var sombras: texture_3d<f32>; // any color -> its color in shadow
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var sombras_s: sampler;

@if(MORPH_TARGETS)
fn deforma(entra: UncompressedVertex, inst: u32) -> UncompressedVertex {
    var v = entra;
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
fn vertex(entra: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let base = decompress_vertex(entra, entra.instance_index);
@if(MORPH_TARGETS)
    let v = deforma(base, entra.instance_index);
@else
    let v = base;

@if(SKINNED)
    let mundo = skinning::skin_model(v.joint_indices, v.joint_weights, entra.instance_index);
@else
    let mundo = mesh_functions::get_world_from_local(entra.instance_index);

@if(SKINNED)
    let normal = normalize(skinning::skin_normals(mundo, v.normal));
@else
    let normal = normalize(mesh_functions::mesh_normal_local_to_world(v.normal, entra.instance_index));

    out.world_position = mesh_functions::mesh_position_local_to_world(mundo, vec4(v.position, 1.0));
    out.world_normal = normal;
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = entra.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) frente: bool) -> @location(0) vec4<f32> {
    var cor = m.cor;
    var brilho = 0.0;
    var escura = m.sombra.rgb;
@if(VERTEX_UVS_A)
    if m.brilho.x > 0.5 { // the piece's own texture: the shadow comes from each point
        let t = textureSample(paleta, paleta_s, in.uv);
        if t.a < 0.5 { discard; }
        cor = vec4(cor.rgb * t.rgb, 1.0);
        escura = textureSampleLevel(sombras, sombras_s, (pow(cor.rgb, vec3(1.0 / 2.2)) * 32.0 + 0.5) / 33.0, 0.0).rgb;
    }
@if(VERTEX_UVS_A)
    if m.brilho.y > 0.5 { let p = textureSample(paleta, paleta_s, in.uv); cor = vec4(p.rgb, 1.0); brilho = p.a; } // in the alpha: how much it glows
    if m.luz.w > 0.5 { return vec4(cor.rgb * (1.0 + 4.0 * brilho), cor.a); }
    var n = normalize(in.world_normal);
    if !frente { n = -n; }
    let l = normalize(m.luz.xyz);
    let v = normalize(view.world_position.xyz - in.world_position.xyz);
    let nl = dot(n, l) * 0.5 + 0.5;
    let s = max(m.ajuste.y, fwidth(nl)); // never jagged
    let claro = smoothstep(m.ajuste.x - s, m.ajuste.x + s, nl);
    var tom = mix(escura, cor.rgb, claro);
    if m.ajuste.z > 2.5 { // third band: deeper shadow
        let x = m.ajuste.x - 0.24;
        let escurece = min(escura / max(cor.rgb, vec3(0.001)), vec3(1.0));
        tom = mix(tom * mix(escurece, vec3(1.0), 0.45), tom, smoothstep(x - s, x + s, nl));
    }
    // rim glow, only on the light side
    let nv = 1.0 - max(dot(n, v), 0.0);
    let f = max(fwidth(nv), 0.02);
    let borda = smoothstep(0.72 - f, 0.72 + f, nv) * claro * m.ajuste.w;
    return vec4(mix(tom, vec3(1.0), borda), cor.a);
}
