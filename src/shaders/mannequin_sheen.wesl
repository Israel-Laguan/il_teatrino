// Fresnel rim light + soft matte subsurface wrap sheen extension for canonical mannequin `skin` materials.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions,
};

struct MannequinSheenUniform {
    // .rgb = rim color, .a = rim strength
    rim_color: vec4<f32>,
    // .rgb = warm subsurface tint, .a = subsurface strength
    sss_color: vec4<f32>,
    rim_power: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sheen: MannequinSheenUniform;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    var out: FragmentOutput;
    out.color = pbr_functions::apply_pbr_lighting(pbr_input);

    let n = normalize(pbr_input.N);
    let v = normalize(pbr_input.V);
    let ndotv = clamp(dot(n, v), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, max(sheen.rim_power, 0.5));
    let up_wrap = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);

    let rim = sheen.rim_color.rgb * (sheen.rim_color.a * fresnel);
    let sss = sheen.sss_color.rgb * (sheen.sss_color.a * (0.35 + 0.65 * up_wrap) * (0.45 + 0.55 * (1.0 - ndotv)));
    let tint = pbr_input.material.base_color.rgb;
    out.color = vec4<f32>(out.color.rgb + (rim + sss) * tint, out.color.a);

    out.color = pbr_functions::main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
