//! Cel shading: material em faixas (Toon) e contorno por malha virada do avesso (Contorno).
use bevy::{
    mesh::MeshVertexBufferLayoutRef, pbr::{MaterialPipeline, MaterialPipelineKey}, prelude::*,
    render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Toon {
    #[uniform(0)] pub cor: LinearRgba,
    #[uniform(0)] pub sombra: LinearRgba,
    #[uniform(0)] pub luz: Vec4,
    #[uniform(0)] pub ajuste: Vec4,
    #[uniform(0)] pub brilho: Vec4, // x = incandescencia, y = 1 se tem degrade
    #[texture(1)] #[sampler(2)] pub rampa: Option<Handle<Image>>,
}
impl Material for Toon {
    fn vertex_shader() -> ShaderRef { "shaders/toon.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/toon.wesl".into() }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None; Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Contorno {
    #[uniform(0)] pub cor: LinearRgba,
    #[uniform(0)] pub medida: Vec4,
}
impl Material for Contorno {
    fn vertex_shader() -> ShaderRef { "shaders/contorno.wesl".into() }
    fn fragment_shader() -> ShaderRef { "shaders/contorno.wesl".into() }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = Some(Face::Front); Ok(())
    }
}
