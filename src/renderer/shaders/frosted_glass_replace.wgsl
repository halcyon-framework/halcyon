// HAL085A / HAL385 §8.7: exact 1040-byte immutable record.
struct Globals {view_proj:mat4x4<f32>,surface_size:vec2<f32>,time_seconds:f32,flags:u32}
struct RoundedClip {
    rect_logical:vec4<f32>,radii_logical:vec4<f32>,
    inner_min:vec2<f32>,inner_max:vec2<f32>,outer_min:vec2<f32>,outer_max:vec2<f32>,
    aa_radius_logical:f32,pad0:f32,pad1:f32,pad2:f32,
}
struct FrostedGlassParams {
    rect:vec4<f32>,corners:vec4<f32>,tint:vec4<f32>,optics:vec4<f32>,
    target_size:vec4<u32>,visible:vec4<u32>,snapshot:vec4<u32>,control:vec4<u32>,
    grain:vec4<f32>,grain_seed:vec4<u32>,ancestor:RoundedClip,reserved:vec4<u32>,
    weights:array<vec4<f32>,49>,
}
@group(0) @binding(0) var<uniform> globals:Globals;
@group(1) @binding(0) var<uniform> material:FrostedGlassParams;
@group(1) @binding(1) var source:texture_2d<f32>;
@group(1) @binding(2) var second:texture_2d<f32>;
@vertex fn vs_main(@builtin(vertex_index) index:u32)->@builtin(position) vec4<f32> {
    let positions=array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(positions[index],0.0,1.0);
}
fn weight(k:i32)->f32 {let n=u32(abs(k));return material.weights[n/4u][n%4u];}

fn ancestor_coverage(world:vec2<f32>)->f32 {
    if material.control.y==0u {return 1.0;}
    let c=material.ancestor;let p=world-c.rect_logical.xy;let size=c.rect_logical.zw;
    let aa=c.aa_radius_logical;
    if any(p<c.outer_min) || any(p>c.outer_max) {return 0.0;}
    if all(p>=c.inner_min) && all(p<=c.inner_max) {return 1.0;}
    let tl=c.radii_logical.x;let tr=c.radii_logical.y;let bl=c.radii_logical.z;let br=c.radii_logical.w;
    var radius=0.0;var center=vec2(0.0);
    if p.x<tl && p.y<tl {radius=tl;center=vec2(tl);}
    else if p.x>size.x-tr && p.y<tr {radius=tr;center=vec2(size.x-tr,tr);}
    else if p.x<bl && p.y>size.y-bl {radius=bl;center=vec2(bl,size.y-bl);}
    else if p.x>size.x-br && p.y>size.y-br {radius=br;center=size-vec2(br);}
    if radius>0.0 {return 1.0-smoothstep(radius,radius+aa,distance(p,center));}
    var coverage=1.0;
    if p.x<aa {coverage=min(coverage,smoothstep(0.0,aa,p.x));}
    if p.y<aa {coverage=min(coverage,smoothstep(0.0,aa,p.y));}
    if p.x>size.x-aa {coverage=min(coverage,smoothstep(0.0,aa,size.x-p.x));}
    if p.y>size.y-aa {coverage=min(coverage,smoothstep(0.0,aa,size.y-p.y));}
    return coverage;
}
@fragment fn fs_main(@builtin(position) position:vec4<f32>)->@location(0) vec4<f32> {
    let global=vec2<i32>(position.xy);
    let b=textureLoad(source,global-vec2<i32>(material.snapshot.xy),0);
    let filtered=textureLoad(second,global-vec2<i32>(material.visible.xy),0);
    let world=position.xy/material.optics.z;
    let q=world-(material.rect.xy+material.rect.zw*0.5);
    var radius=material.corners.w;
    if q.x<0.0 {if q.y<0.0 {radius=material.corners.x;}else{radius=material.corners.z;}}
    else if q.y<0.0 {radius=material.corners.y;}
    let v=abs(q)-material.rect.zw*0.5+vec2(radius);
    let distance=length(max(v,vec2(0.0)))+min(max(v.x,v.y),0.0)-radius;
    let aa=max(fwidth(distance),0.5/material.optics.z);
    let m=(1.0-smoothstep(-aa,aa,distance))*ancestor_coverage(world);
    var tint=material.tint.rgb;
    if material.tint.a>0.0 && material.optics.x<1.0 && material.grain.y>0.0 {
        tint=micrograin_color(tint,(world-material.rect.xy)*material.optics.z,material.grain.xy,material.grain_seed.x);
    }
    let premul=vec4(tint*material.tint.a,material.tint.a);
    let g=material.optics.x*filtered+(1.0-material.optics.x)*premul;
    return (1.0-m)*b+m*g;
}
