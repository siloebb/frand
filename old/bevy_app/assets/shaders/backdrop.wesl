// Backdrop: a rectangle the size of the screen, always behind everything. Two-color gradient and, on top, an image.
import bevy_pbr::render::{
    forward_io::{Vertex, UncompressedVertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::view,
};

struct Fundo {
    cima: vec4<f32>,
    baixo: vec4<f32>,
    ajuste: vec4<f32>, // x = 1 if there is an image
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> m: Fundo;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var imagem: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var imagem_s: sampler;

@vertex
fn vertex(entra: Vertex) -> VertexOutput {
    let v = decompress_vertex(entra, entra.instance_index);
    var out: VertexOutput;
    out.position = vec4(v.position.xy * 2.0, 0.0, 1.0); // 0 = as far as possible
    out.world_position = vec4(v.position, 1.0);
    out.world_normal = vec3(0.0, 0.0, 1.0);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = entra.instance_index;
    return out;
}

fn para_tela(c: vec3<f32>) -> vec3<f32> { return pow(c, vec3(1.0 / 2.2)); }

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var cor = m.cima.rgb;
    if any(m.cima.rgb != m.baixo.rgb) {
        // mixes the way the eye sees, with a very fine grain so the gradient does not band
        let p = in.position.xy;
        let grao = fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5;
        let c = mix(para_tela(m.cima.rgb), para_tela(m.baixo.rgb), in.uv.y) + grao / 255.0;
        cor = pow(clamp(c, vec3(0.0), vec3(1.0)), vec3(2.2));
    }
    if m.ajuste.x > 0.5 {
        // covers the screen without stretching: cuts what is left over
        let tela = view.viewport.z / view.viewport.w;
        let d = vec2<f32>(textureDimensions(imagem));
        let foto = d.x / d.y;
        let uv = 0.5 + (in.uv - 0.5) * vec2(min(tela / foto, 1.0), min(foto / tela, 1.0));
        let t = textureSampleLevel(imagem, imagem_s, uv, 0.0);
        cor = mix(cor, t.rgb, t.a);
    }
    return vec4(cor, 1.0);
}
