//! HAL386 §11: ordinary controls, retained value publication and current-backdrop optics.
use halcyon::core::{
    animation::{Animation, AnimationSample, Easing, TransitionHandle},
    app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
    layout::{Alignment, Constraints, EdgeInsets, FlexParams, LayoutResult},
    math::{Point, RectF, Size},
    paint::{
        AnalyticSurfaceLight, Color, ColorStop, FrostedGlassAppearance, GlassSurfaceOptics,
        GlassSurfaceOpticsParameters, GradientDef, GradientKind, RoundedCorners,
        SmokedGlassParameters, SurfaceAnalytic, SurfaceEmission, SurfaceEmissionParameters,
        SurfaceGradient, SurfaceMicrograin,
    },
    widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
    widget_tree::{NodeId, WidgetTree},
};
use halcyon::{
    model::form_binder::FormBinder,
    prelude::{Flex, Label, ScrollArea},
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::{
        checkbox::Checkbox,
        radio_group::RadioId,
        radio_group_widget::{RadioGroup, RadioGroupId},
        slider::Slider,
    },
};

#[derive(Clone, Copy, Debug)]
#[repr(usize)]
enum K {
    Blur,
    Transmission,
    Refraction,
    Opacity,
    TintR,
    TintG,
    TintB,
    TintA,
    Corner,
    Width,
    Slope,
    Roughness,
    Reflectance,
    Reflection,
    Rim,
    RimFalloff,
    ReflectionR,
    ReflectionG,
    ReflectionB,
    ReflectionA,
    RimR,
    RimG,
    RimB,
    RimA,
    Az0,
    Elev0,
    Strength0,
    Cx0,
    Cy0,
    Rx0,
    Ry0,
    Az1,
    Elev1,
    Strength1,
    Cx1,
    Cy1,
    Rx1,
    Ry1,
    Grain,
    Scale,
    Face,
    Edge,
    Halo,
    EdgeWidth,
    HaloRadius,
    Falloff,
    Directionality,
    Direction,
    EmitR,
    EmitG,
    EmitB,
    EmitA,
    BodyWidth,
    BodySlope,
    BodyRoughness,
    Ambient,
    Diffuse,
    Specular,
    Uplift,
}
const COUNT: usize = K::Uplift as usize + 1;
struct Control {
    field: K,
    key: &'static str,
    label: &'static str,
    min: f32,
    max: f32,
    step: f32,
    initial: f32,
}
macro_rules! control {
    ($k:ident,$label:literal,$lo:expr,$hi:expr,$step:expr,$v:expr) => {
        Control {
            field: K::$k,
            key: stringify!($k),
            label: $label,
            min: $lo,
            max: $hi,
            step: $step,
            initial: $v,
        }
    };
}
const CONTROLS: &[Control] = &[
    control!(Blur, "Blur [Frosted]", 0.0, 24.0, 0.25, 9.0),
    control!(
        Transmission,
        "Transmission [Frosted]",
        0.0,
        1.0,
        0.005,
        0.94
    ),
    control!(
        Refraction,
        "Signed displacement [Frosted]",
        -32.0,
        32.0,
        0.5,
        0.0
    ),
    control!(Opacity, "Body opacity", 0.0, 1.0, 0.01, 1.0),
    control!(TintR, "Tint linear red", 0.0, 1.0, 0.005, 0.03),
    control!(TintG, "Tint linear green", 0.0, 1.0, 0.005, 0.04),
    control!(TintB, "Tint linear blue", 0.0, 1.0, 0.005, 0.06),
    control!(TintA, "Tint alpha [Frosted]", 0.0, 1.0, 0.01, 0.25),
    control!(Corner, "Corner radius", 0.0, 64.0, 0.5, 18.0),
    control!(Width, "Coating bevel width", 0.0, 32.0, 0.25, 1.25),
    control!(Slope, "Coating slope", 0.0, 0.98, 0.01, 0.9),
    control!(Roughness, "Coating roughness", 0.04, 1.0, 0.01, 0.35),
    control!(Reflectance, "Normal reflectance", 0.0, 1.0, 0.01, 0.1),
    control!(Reflection, "Reflection strength", 0.0, 1.0, 0.01, 0.55),
    control!(Rim, "Directed rim strength", 0.0, 1.0, 0.01, 0.7),
    control!(RimFalloff, "Rim falloff", 1.0, 8.0, 0.1, 1.5),
    control!(ReflectionR, "Reflection red", 0.0, 1.0, 0.01, 1.0),
    control!(ReflectionG, "Reflection green", 0.0, 1.0, 0.01, 1.0),
    control!(ReflectionB, "Reflection blue", 0.0, 1.0, 0.01, 1.0),
    control!(ReflectionA, "Reflection alpha", 0.0, 1.0, 0.01, 1.0),
    control!(RimR, "Rim red", 0.0, 1.0, 0.01, 0.8),
    control!(RimG, "Rim green", 0.0, 1.0, 0.01, 0.9),
    control!(RimB, "Rim blue", 0.0, 1.0, 0.01, 1.0),
    control!(RimA, "Rim alpha", 0.0, 1.0, 0.01, 1.0),
    control!(Az0, "Light 1 azimuth", -180.0, 180.0, 0.0, -126.8699),
    control!(Elev0, "Light 1 elevation", 1.0, 90.0, 0.0, 60.0),
    control!(Strength0, "Light 1 intensity", 0.0, 1.0, 0.01, 0.85),
    control!(Cx0, "Light 1 center X", 0.0, 1.0, 0.01, 0.25),
    control!(Cy0, "Light 1 center Y", 0.0, 1.0, 0.01, 0.15),
    control!(Rx0, "Light 1 radius X", 0.02, 2.0, 0.01, 1.0),
    control!(Ry0, "Light 1 radius Y", 0.02, 2.0, 0.01, 0.65),
    control!(Az1, "Light 2 azimuth", -180.0, 180.0, 0.0, 53.1301),
    control!(Elev1, "Light 2 elevation", 1.0, 90.0, 0.0, 60.0),
    control!(Strength1, "Light 2 intensity", 0.0, 1.0, 0.01, 0.25),
    control!(Cx1, "Light 2 center X", 0.0, 1.0, 0.01, 0.75),
    control!(Cy1, "Light 2 center Y", 0.0, 1.0, 0.01, 0.85),
    control!(Rx1, "Light 2 radius X", 0.02, 2.0, 0.01, 0.8),
    control!(Ry1, "Light 2 radius Y", 0.02, 2.0, 0.01, 0.8),
    control!(Grain, "Grain reference codes", 0.0, 8.0, 0.1, 0.6),
    control!(Scale, "Grain scale (target px)", 0.75, 3.0, 0.05, 1.5),
    control!(Face, "Emission face", 0.0, 1.0, 0.005, 0.025),
    control!(Edge, "Emission edge", 0.0, 1.0, 0.01, 0.2),
    control!(Halo, "Emission halo", 0.0, 1.0, 0.01, 0.1),
    control!(EdgeWidth, "Emission edge width", 0.25, 32.0, 0.25, 2.0),
    control!(HaloRadius, "Halo radius", 0.0, 96.0, 0.5, 18.0),
    control!(Falloff, "Emission falloff", 1.0, 8.0, 0.1, 2.0),
    control!(
        Directionality,
        "Emission directionality",
        0.0,
        1.0,
        0.01,
        0.6
    ),
    control!(Direction, "Emission angle", -180.0, 180.0, 0.0, 90.0),
    control!(EmitR, "Emission linear red", 0.0, 1.0, 0.01, 0.0),
    control!(EmitG, "Emission linear green", 0.0, 1.0, 0.01, 0.0),
    control!(EmitB, "Emission linear blue", 0.0, 1.0, 0.01, 0.0),
    control!(EmitA, "Emission alpha", 0.0, 1.0, 0.01, 1.0),
    control!(BodyWidth, "Body bevel [Smoked]", 0.0, 4.0, 0.5, 3.0),
    control!(BodySlope, "Body slope [Smoked]", 0.0, 0.9, 0.01, 0.7),
    control!(
        BodyRoughness,
        "Body roughness [Smoked]",
        0.04,
        1.0,
        0.01,
        0.4
    ),
    control!(Ambient, "Ambient [Smoked]", 0.0, 1.0, 0.01, 0.05),
    control!(Diffuse, "Diffuse [Smoked]", 0.0, 1.0, 0.01, 0.5),
    control!(Specular, "Specular [Smoked]", 0.0, 1.0, 0.01, 0.5),
    control!(Uplift, "Interior uplift [Smoked]", 0.0, 0.25, 0.005, 0.2),
];
#[derive(Clone, Debug, PartialEq)]
struct Request {
    values: [f32; COUNT],
    material: Option<u32>,
    background: Option<u32>,
    coating: bool,
    emission: bool,
}
impl Request {
    fn initial() -> Self {
        let mut values = [0.0; COUNT];
        for c in CONTROLS {
            values[c.field as usize] = c.initial;
        }
        let e = Color::from_srgb(0.82, 0.74, 0.56, 1.0);
        for (k, v) in [(K::EmitR, e.r), (K::EmitG, e.g), (K::EmitB, e.b)] {
            values[k as usize] = v;
        }
        Self {
            values,
            material: Some(1),
            background: Some(0),
            coating: true,
            emission: false,
        }
    }
    fn get(&self, k: K) -> f32 {
        self.values[k as usize]
    }
    fn checked(&self) -> Result<Material, String> {
        if !matches!(self.background, Some(0) | Some(1)) {
            return Err("Select a background".into());
        }
        let v = |k| self.get(k);
        let light = |az: K, el: K, strength: K, cx: K, cy: K, rx: K, ry: K| {
            let az = v(az).to_radians();
            let el = v(el).to_radians();
            AnalyticSurfaceLight::try_new(
                [az.cos() * el.cos(), az.sin() * el.cos(), el.sin()],
                Color::WHITE,
                v(strength),
                Point::new(v(cx), v(cy)),
                Point::new(v(rx), v(ry)),
                Point::new(1.0, 0.0),
            )
            .map_err(|e| e.to_string())
        };
        let lights = [
            light(
                K::Az0,
                K::Elev0,
                K::Strength0,
                K::Cx0,
                K::Cy0,
                K::Rx0,
                K::Ry0,
            )?,
            light(
                K::Az1,
                K::Elev1,
                K::Strength1,
                K::Cx1,
                K::Cy1,
                K::Rx1,
                K::Ry1,
            )?,
        ];
        let optics = if self.coating {
            Some(
                GlassSurfaceOptics::try_new(
                    GlassSurfaceOpticsParameters {
                        bevel_width: v(K::Width),
                        bevel_slope: v(K::Slope),
                        roughness: v(K::Roughness),
                        normal_reflectance: v(K::Reflectance),
                        reflection_strength: v(K::Reflection),
                        rim_strength: v(K::Rim),
                        rim_falloff: v(K::RimFalloff),
                    },
                    lights,
                    Color::from_linear(
                        v(K::ReflectionR),
                        v(K::ReflectionG),
                        v(K::ReflectionB),
                        v(K::ReflectionA),
                    ),
                    Color::from_linear(v(K::RimR), v(K::RimG), v(K::RimB), v(K::RimA)),
                )
                .map_err(|e| e.to_string())?,
            )
        } else {
            None
        };
        let emission = if self.emission {
            let angle = v(K::Direction).to_radians();
            Some(
                SurfaceEmission::try_new(
                    Color::from_linear(v(K::EmitR), v(K::EmitG), v(K::EmitB), v(K::EmitA)),
                    SurfaceEmissionParameters {
                        face_strength: v(K::Face),
                        edge_strength: v(K::Edge),
                        halo_strength: v(K::Halo),
                        edge_width: v(K::EdgeWidth),
                        halo_radius: v(K::HaloRadius),
                        falloff: v(K::Falloff),
                        directionality: v(K::Directionality),
                        direction: Point::new(angle.cos(), angle.sin()),
                    },
                )
                .map_err(|e| e.to_string())?,
            )
        } else {
            None
        };
        let grain = Some(
            SurfaceMicrograin::try_new(v(K::Scale), v(K::Grain) / 255.0, 387)
                .map_err(|e| e.to_string())?,
        );
        let tint = Color::from_linear(v(K::TintR), v(K::TintG), v(K::TintB), v(K::TintA));
        match self.material {
            Some(0) => Ok(Material::Smoked(
                SurfaceAnalytic::try_smoked_glass(
                    base(tint)?,
                    lights,
                    SmokedGlassParameters {
                        opacity: v(K::Opacity),
                        bevel_width: v(K::BodyWidth),
                        bevel_slope: v(K::BodySlope),
                        roughness: v(K::BodyRoughness),
                        ambient_strength: v(K::Ambient),
                        diffuse_strength: v(K::Diffuse),
                        specular_strength: v(K::Specular),
                        max_interior_uplift: v(K::Uplift),
                    },
                    None,
                )
                .map_err(|e| e.to_string())?
                .with_glass_optics(optics)
                .with_micrograin(grain)
                .with_surface_emission(emission),
            )),
            Some(1) => Ok(Material::Frosted(
                FrostedGlassAppearance::try_new(v(K::Blur), tint, v(K::Transmission))
                    .map_err(|e| e.to_string())?
                    .try_with_optics(optics, self.refraction(), v(K::Opacity))
                    .map_err(|e| e.to_string())?
                    .with_micrograin(grain)
                    .with_surface_emission(emission),
            )),
            _ => Err("Select Smoked or Frosted material".into()),
        }
    }
    fn refraction(&self) -> f32 {
        self.get(K::Refraction)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Material {
    None,
    Smoked(SurfaceAnalytic),
    Frosted(FrostedGlassAppearance),
}
fn base(tint: Color) -> Result<SurfaceGradient, String> {
    SurfaceGradient::new(GradientDef {
        kind: GradientKind::Linear,
        p0: (0.0, 0.0),
        p1: (0.0, 1.0),
        stops: [(0.0, 1.0), (0.3, 0.8), (1.0, 0.6)]
            .into_iter()
            .map(|(offset, gain)| ColorStop {
                offset,
                color: Color::from_linear(tint.r * gain, tint.g * gain, tint.b * gain, 1.0),
            })
            .collect(),
    })
    .map_err(|e| format!("Invalid base gradient: {e:?}"))
}
fn fixture_lights() -> [AnalyticSurfaceLight; 2] {
    let z = 0.75_f32.sqrt();
    [
        (
            [-0.3, -0.4, z],
            0.85,
            Point::new(0.25, 0.15),
            Point::new(1.0, 0.65),
        ),
        (
            [0.3, 0.4, z],
            0.25,
            Point::new(0.75, 0.85),
            Point::new(0.8, 0.8),
        ),
    ]
    .map(|(d, s, c, r)| {
        AnalyticSurfaceLight::try_new(d, Color::WHITE, s, c, r, Point::new(1.0, 0.0))
            .expect("constant admitted fixture light")
    })
}
fn fixed_profile(sigma: f32, transmission: f32, lens: bool, coated: bool) -> Material {
    let optics = if coated {
        Some(
            GlassSurfaceOptics::try_new(
                GlassSurfaceOpticsParameters {
                    bevel_width: if lens { 16.0 } else { 1.25 },
                    bevel_slope: if lens { 0.95 } else { 0.9 },
                    roughness: if lens { 0.2 } else { 0.35 },
                    normal_reflectance: 0.1,
                    reflection_strength: if lens { 0.7 } else { 0.55 },
                    rim_strength: if lens { 0.65 } else { 0.7 },
                    rim_falloff: 1.5,
                },
                fixture_lights(),
                Color::WHITE,
                Color::from_linear(0.8, 0.9, 1.0, 1.0),
            )
            .expect("constant admitted coating"),
        )
    } else {
        None
    };
    Material::Frosted(
        FrostedGlassAppearance::try_new(
            sigma,
            Color::from_linear(0.03, 0.04, 0.06, 0.25),
            transmission,
        )
        .expect("constant admitted glass")
        .try_with_optics(optics, if lens { 12.0 } else { 0.0 }, 1.0)
        .expect("constant admitted lens")
        .with_micrograin(Some(
            SurfaceMicrograin::try_new(1.5, 0.6 / 255.0, 387).expect("constant grain"),
        )),
    )
}
fn action_source() -> SurfaceAnalytic {
    SurfaceAnalytic::try_smoked_glass(
        base(Color::from_linear(0.008, 0.012, 0.019, 1.0)).expect("constant base"),
        fixture_lights(),
        SmokedGlassParameters {
            opacity: 1.0,
            bevel_width: 3.0,
            bevel_slope: 0.7,
            roughness: 0.4,
            ambient_strength: 0.05,
            diffuse_strength: 0.5,
            specular_strength: 0.5,
            max_interior_uplift: 0.2,
        },
        None,
    )
    .expect("constant dark face")
    .with_surface_emission(Some(
        SurfaceEmission::try_new(
            Color::from_srgb(0.82, 0.74, 0.56, 1.0),
            SurfaceEmissionParameters {
                face_strength: 0.025,
                edge_strength: 0.2,
                halo_strength: 0.1,
                edge_width: 2.0,
                halo_radius: 18.0,
                falloff: 2.0,
                directionality: 0.6,
                direction: Point::new(0.0, 1.0),
            },
        )
        .expect("constant source"),
    ))
}
fn text(c: &mut PaintContext, s: &str, x: f32, y: f32, size: f32, color: Color) {
    text_at_z(c, s, x, y, size, color, 100);
}
fn text_at_z(c: &mut PaintContext, s: &str, x: f32, y: f32, size: f32, color: Color, z: u32) {
    let run = c.text_engine.shape(s, size);
    c.text_engine.draw(&run, x, y, color, z, c.scene);
}
fn cell(r: RectF, index: usize) -> RectF {
    RectF::new(
        r.x + 12.0 + (index % 3) as f32 * 280.0,
        r.y + 64.0 + (index / 3) as f32 * 216.0,
        272.0,
        204.0,
    )
}
fn face(r: RectF) -> RectF {
    RectF::new(r.x + 16.0, r.y + 38.0, 240.0, 130.0)
}
macro_rules! downcast {
    () => {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    };
}
const CANVAS: Size = Size::new(864.0, 1480.0);

/// Ordinary layout only. Background and surface keep separate retained fragments.
struct Canvas {
    id: WidgetInternalId,
}
impl WidgetDowncast for Canvas {
    downcast!();
}
impl Widget for Canvas {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
    fn layout(
        &mut self,
        c: &mut LayoutContext,
        k: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        for &child in children {
            c.layout_child(child, Constraints::tight(CANVAS));
            c.set_child_rect(child, RectF::new(0.0, 0.0, CANVAS.width, CANVAS.height));
        }
        LayoutResult::new(k.constrain(CANVAS), CANVAS)
    }
}
struct Background {
    id: WidgetInternalId,
    kind: Option<u32>,
    started: bool,
    handle: Option<TransitionHandle>,
    phase: f32,
    milestone: u8,
    failed: bool,
}
impl Background {
    fn new(kind: Option<u32>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            kind,
            started: false,
            handle: None,
            phase: 0.0,
            milestone: 0,
            failed: false,
        }
    }
    fn set_kind(&mut self, kind: Option<u32>) -> bool {
        if self.kind == kind {
            false
        } else {
            self.kind = kind;
            true
        }
    }
}
impl WidgetDowncast for Background {
    downcast!();
}
impl Widget for Background {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn needs_update(&self) -> bool {
        !self.started || self.handle.is_some()
    }
    fn needs_animation(&self) -> bool {
        self.handle.is_some()
    }
    fn update(&mut self, _: f32, c: &mut UpdateContext) {
        if !self.started {
            self.started = true;
            self.handle = c.start_animation(Animation::new(0.0_f32, 1.0, 12.0, Easing::Linear));
            assert!(
                self.handle.is_some(),
                "HAL386 ordinary finite Timeline required"
            );
        }
        if let Some(h) = self.handle {
            match c.sample_animation::<f32>(h) {
                Some(AnimationSample::Active(v)) => self.phase = v,
                Some(AnimationSample::Completed(v)) => {
                    self.phase = v;
                    self.handle = None;
                }
                other => {
                    eprintln!("HAL_OPTICS_S2 background Timeline sample unavailable: {other:?}");
                    self.failed = true;
                    self.handle = None;
                }
            }
            c.invalidate_paint();
        }
        let next = if self.failed {
            4
        } else if self.handle.is_none() {
            3
        } else if self.phase >= 0.62 {
            2
        } else if self.phase >= 0.12 {
            1
        } else {
            0
        };
        if next > self.milestone {
            self.milestone = next;
            println!(
                "HAL_OPTICS_S2 background_state={} phase={} finite_complete={}",
                ["START", "A", "B", "IDLE", "ERROR"][next as usize],
                self.phase,
                self.handle.is_none() && !self.failed
            );
        }
    }
    fn layout(&mut self, _: &mut LayoutContext, k: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(k.constrain(CANVAS))
    }
    fn paint(&self, c: &mut PaintContext, r: RectF, _: &[NodeId]) {
        c.scene.push_rect(r, Color::from_hex(0x101925), 0, None);
        if !matches!(self.kind, Some(0) | Some(1)) {
            text(
                c,
                "Select a background",
                r.x + 14.0,
                r.y + 36.0,
                16.0,
                Color::WHITE,
            );
            return;
        }
        for i in 0..6 {
            let b = cell(r, i);
            let p = face(b);
            c.scene.begin_clip(b, None);
            c.scene.push_rect(
                b,
                if self.kind == Some(0) {
                    Color::from_hex(0x233349)
                } else {
                    Color::from_hex(0x263440)
                },
                1,
                None,
            );
            if self.kind == Some(0) {
                for (n, color) in [
                    (0, Color::from_hex(0x69b7db)),
                    (1, Color::from_hex(0xb97992)),
                ] {
                    let x = p.x - 38.0 + n as f32 * 135.0 + self.phase * 26.0;
                    let gradient = GradientDef {
                        kind: GradientKind::Radial,
                        p0: (0.35, 0.3),
                        p1: (0.95, 0.95),
                        stops: vec![
                            ColorStop { offset: 0.0, color },
                            ColorStop {
                                offset: 1.0,
                                color: Color::from_linear(
                                    color.r * 0.18,
                                    color.g * 0.18,
                                    color.b * 0.18,
                                    1.0,
                                ),
                            },
                        ],
                    };
                    c.scene.push_gradient_rect(
                        RectF::new(x, p.y - 28.0, 190.0, 190.0),
                        95.0,
                        &gradient,
                        2,
                        None,
                    );
                }
                c.scene.push_rect(
                    RectF::new(p.x + 78.0 + self.phase * 9.0, p.y + 18.0, 2.0, 91.0),
                    Color::from_hex(0xe6edf1),
                    3,
                    None,
                );
                c.scene.push_rect(
                    RectF::new(p.x + 45.0, p.y + 77.0, 125.0, 2.0),
                    Color::from_hex(0x152332),
                    3,
                    None,
                );
            } else {
                c.scene.push_rect(
                    RectF::new(p.x + 8.0 + self.phase * 12.0, p.y + 10.0, 194.0, 92.0),
                    Color::from_hex(0x536b79),
                    2,
                    None,
                );
                for row in 0..3 {
                    c.scene.push_rect(
                        RectF::new(p.x + 14.0, p.y + 26.0 + row as f32 * 26.0, 205.0, 1.0),
                        Color::from_hex(0x9aaab3),
                        3,
                        None,
                    );
                }
                text_at_z(
                    c,
                    "Inbox / Review notes",
                    p.x + 15.0,
                    p.y + 16.0,
                    14.0,
                    Color::WHITE,
                    3,
                );
                text_at_z(
                    c,
                    "Today     3 items",
                    p.x + 15.0,
                    p.y + 52.0,
                    13.0,
                    Color::WHITE,
                    3,
                );
                c.scene.push_circle(
                    Point::new(p.x + 180.0, p.y + 82.0),
                    6.0,
                    Color::from_hex(0x9dc4b5),
                    4,
                    None,
                );
            }
            c.scene.end_clip();
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Presentation {
    request: Request,
    checked: Result<Material, String>,
}
struct Preview {
    id: WidgetInternalId,
    value: Presentation,
    fixed: [Material; 5],
    action: SurfaceAnalytic,
    snapshot: Vec<String>,
}
impl Preview {
    fn new(value: Presentation) -> Self {
        let mut p = Self {
            id: WidgetInternalId::new(),
            value: value.clone(),
            fixed: [
                Material::None,
                fixed_profile(0.0, 0.985, false, true),
                fixed_profile(9.0, 0.94, false, true),
                fixed_profile(2.0, 0.97, true, true),
                fixed_profile(9.0, 0.94, false, false),
            ],
            action: action_source(),
            snapshot: Vec::new(),
        };
        p.describe();
        p
    }
    fn describe(&mut self) {
        self.snapshot.clear();
        let mut words = String::new();
        for c in CONTROLS {
            words.push_str(&format!(
                "{}={:.4}  ",
                c.key,
                self.value.request.get(c.field)
            ));
        }
        words.push_str("Light RGB=(1,1,1), rotations=(1,0); grain seed=387. ");
        words.push_str(&format!("Checked={:?}", self.value.checked));
        let mut line = String::new();
        for word in words.split_whitespace() {
            if line.len() + word.len() > 112 {
                self.snapshot.push(std::mem::take(&mut line));
            }
            line.push_str(word);
            line.push(' ');
        }
        if !line.is_empty() {
            self.snapshot.push(line);
        }
    }
    /// A presentation copy only; called by the Screen at its ordinary Update cut.
    fn set_value(&mut self, value: Presentation) -> bool {
        if self.value == value {
            return false;
        }
        self.value = value;
        self.describe();
        true
    }
}
impl WidgetDowncast for Preview {
    downcast!();
}
impl Widget for Preview {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, _: &mut LayoutContext, k: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(k.constrain(CANVAS))
    }
    fn paint(&self, c: &mut PaintContext, r: RectF, _: &[NodeId]) {
        text(
            c,
            "GLASS / MATERIAL LAB",
            r.x + 14.0,
            r.y + 12.0,
            22.0,
            Color::WHITE,
        );
        text(
            c,
            "Same geometry and current source. Scroll controls; all changes keep the mounted tree.",
            r.x + 14.0,
            r.y + 42.0,
            13.0,
            Color::from_hex(0xb7cad7),
        );
        for i in 0..6 {
            let b = cell(r, i);
            let p = face(b);
            c.scene.begin_clip(b, None);
            let candidate = if i < 5 {
                Ok(&self.fixed[i])
            } else {
                self.value.checked.as_ref()
            };
            let corners = RoundedCorners::uniform(if i == 5 {
                self.value.request.get(K::Corner)
            } else {
                18.0
            });
            match candidate {
                Ok(Material::None) => {}
                Ok(Material::Smoked(m)) => {
                    if let Err(e) =
                        c.scene
                            .push_analytic_surface(p, corners, m, 10 + i as u32, None)
                    {
                        eprintln!("HAL_OPTICS_S2 local paint refused: {e}");
                        text(c, "Appearance refused", p.x, p.y + 48.0, 14.0, Color::WHITE);
                    }
                }
                Ok(Material::Frosted(m)) => {
                    if let Err(e) = c
                        .scene
                        .push_frosted_glass(p, corners, m, 10 + i as u32, None)
                    {
                        eprintln!("HAL_OPTICS_S2 local paint refused: {e}");
                        text(c, "Appearance refused", p.x, p.y + 48.0, 14.0, Color::WHITE);
                    }
                }
                Err(_) => text(
                    c,
                    "INVALID: not painted",
                    p.x + 8.0,
                    p.y + 66.0,
                    15.0,
                    Color::from_hex(0xffb9a0),
                ),
            }
            text(
                c,
                [
                    "No material",
                    "Thin clear",
                    "Thin frosted",
                    "Lens-like / +12",
                    "S1 frost / no coating",
                    "EDITABLE",
                ][i],
                b.x + 16.0,
                b.y + 6.0,
                15.0,
                Color::WHITE,
            );
            text(
                c,
                "Sharp foreground",
                p.x + 18.0,
                p.y + 36.0,
                17.0,
                Color::WHITE,
            );
            text(
                c,
                "Native glyphs / no filtering",
                p.x + 18.0,
                p.y + 62.0,
                12.0,
                Color::WHITE,
            );
            c.scene.end_clip();
        }
        let button = RectF::new(r.x + 332.0, r.y + 552.0, 200.0, 44.0);
        if let Err(e) = c.scene.push_analytic_surface(
            button,
            RoundedCorners::uniform(8.0),
            &self.action,
            40,
            None,
        ) {
            eprintln!("HAL_OPTICS_S2 source refused: {e}");
        }
        text(
            c,
            "Continue",
            button.x + 60.0,
            button.y + 13.0,
            17.0,
            Color::WHITE,
        );
        text(
            c,
            "Connected face / edge / halo (display only)",
            r.x + 260.0,
            r.y + 617.0,
            14.0,
            Color::from_hex(0xcbd6df),
        );
        let status = match &self.value.checked {
            Ok(_) => "VALID: editable values rendered",
            Err(e) => e.as_str(),
        };
        text(
            c,
            status,
            r.x + 14.0,
            r.y + 656.0,
            15.0,
            if self.value.checked.is_ok() {
                Color::from_hex(0xa6dfcb)
            } else {
                Color::from_hex(0xffb9a0)
            },
        );
        text(
            c,
            "Frosted-only: blur, transmission, tint alpha, displacement. Smoked never reads the backdrop.",
            r.x + 14.0,
            r.y + 681.0,
            12.0,
            Color::WHITE,
        );
        for (row, line) in self.snapshot.iter().enumerate() {
            text(
                c,
                line,
                r.x + 14.0,
                r.y + 712.0 + row as f32 * 15.0,
                11.0,
                Color::from_hex(0xb7cad7),
            );
        }
    }
}

struct Lab {
    placeholder: Label,
    binder: FormBinder,
    request: Request,
    pending: Option<Presentation>,
    preview: Option<TreeWidgetId>,
    background: Option<TreeWidgetId>,
    publication_failed: bool,
}
impl Lab {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            binder: FormBinder::new(),
            request: Request::initial(),
            pending: None,
            preview: None,
            background: None,
            publication_failed: false,
        }
    }
}
fn add_scroll(cx: &mut ScreenFrameContext, parent: NodeId, index: i16) -> NodeId {
    cx.tree.add_child(
        parent,
        Box::new(ScrollArea::new_unwired().enable_horizontal_scrollbar(true)),
        None,
        index,
    )
}
fn wire_scroll(tree: &mut WidgetTree, scroll: NodeId, content: NodeId) {
    tree.node_mut(scroll)
        .expect("new ScrollArea mount")
        .widget_mut()
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .expect("qualified ScrollArea type")
        .wire_content(content);
}
impl Screen for Lab {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(
            Flex::row()
                .with_padding(EdgeInsets::all(12.0))
                .with_spacing(12.0)
                .with_align_items(Alignment::Stretch),
        ));
        let controls = add_scroll(cx, root, 0);
        cx.tree.set_flex(controls, FlexParams::fixed(330.0));
        let col = cx.tree.add_child(
            controls,
            Box::new(
                Flex::column()
                    .with_spacing(10.0)
                    .with_align_items(Alignment::Stretch),
            ),
            None,
            0,
        );
        wire_scroll(cx.tree, controls, col);
        cx.tree
            .add_child(col, Box::new(Label::new("EDITABLE MATERIAL")), None, 0);
        for (index, (key, options, selection)) in [
            (
                "material",
                [
                    (RadioId(0), "Smoked / no backdrop"),
                    (RadioId(1), "Frosted / current backdrop"),
                ],
                self.request.material,
            ),
            (
                "background",
                [
                    (RadioId(0), "Cool / warm shaded forms"),
                    (RadioId(1), "Ordinary interface content"),
                ],
                self.request.background,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut group = RadioGroup::with_labeled_options(
                RadioGroupId(if key == "material" { 386 } else { 385 }),
                &options,
            );
            group.set_selected(selection.map(RadioId));
            group.set_binding(key, self.binder.writer());
            cx.tree
                .add_child(col, Box::new(group), None, index as i16 + 1);
        }
        for (index, (key, label, checked)) in [
            (
                "coating",
                "Authored reflection and rim",
                self.request.coating,
            ),
            (
                "emission",
                "Independent surface emission",
                self.request.emission,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut check = Checkbox::checked(checked).with_label(label);
            check.set_binding(key, self.binder.writer());
            cx.tree
                .add_child(col, Box::new(check), None, index as i16 + 3);
        }
        for (index, control) in CONTROLS.iter().enumerate() {
            let mut slider = Slider::new(control.min, control.max)
                .with_label(control.label)
                .with_value(self.request.get(control.field))
                .with_value_display()
                .with_value_formatter(|v| format!("{v:.3}"));
            if control.step > 0.0 {
                slider = slider.with_step(control.step);
            }
            slider.set_binding(control.key, self.binder.writer());
            let tab = i16::try_from(index + 5).expect("finite control table fits tab order");
            let node = cx.tree.add_child(col, Box::new(slider), None, tab);
            cx.tree
                .set_agent_hint(node, format!("Glass material {}", control.key));
        }
        let area = add_scroll(cx, root, 1);
        cx.tree.set_flex(area, FlexParams::flexible(1.0));
        let canvas = cx.tree.add_child(
            area,
            Box::new(Canvas {
                id: WidgetInternalId::new(),
            }),
            None,
            0,
        );
        wire_scroll(cx.tree, area, canvas);
        let bg = cx.tree.add_child(
            canvas,
            Box::new(Background::new(self.request.background)),
            None,
            0,
        );
        let gfx = cx.tree.add_child(
            canvas,
            Box::new(Preview::new(Presentation {
                request: self.request.clone(),
                checked: self.request.checked(),
            })),
            None,
            1,
        );
        self.preview = Some(cx.tree.node(gfx).expect("new preview mount").id());
        self.background = Some(cx.tree.node(bg).expect("new background mount").id());
        &mut self.placeholder
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let mut changed = false;
        self.binder.bind(cx, |b| {
            for control in CONTROLS {
                if let Some(v) = b.f32(control.key).take() {
                    let target = &mut self.request.values[control.field as usize];
                    if *target != v {
                        *target = v;
                        changed = true;
                    }
                }
            }
            if let Some(v) = b.selection("material").take() {
                changed |= self.request.material != v;
                self.request.material = v;
            }
            if let Some(v) = b.selection("background").take() {
                changed |= self.request.background != v;
                self.request.background = v;
            }
            if let Some(v) = b.bool("coating").take() {
                changed |= self.request.coating != v;
                self.request.coating = v;
            }
            if let Some(v) = b.bool("emission").take() {
                changed |= self.request.emission != v;
                self.request.emission = v;
            }
        });
        if changed {
            let checked = self.request.checked();
            println!(
                "HAL_OPTICS_S2 requested={:?} validation={}",
                self.request,
                if checked.is_ok() { "valid" } else { "refused" }
            );
            self.pending = Some(Presentation {
                request: self.request.clone(),
                checked,
            });
        }
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        let Some(value) = self.pending.as_ref() else {
            return;
        };
        let nodes = self
            .preview
            .and_then(|id| tree.find_by_id(id))
            .zip(self.background.and_then(|id| tree.find_by_id(id)));
        let Some((preview, bg)) = nodes else {
            if !self.publication_failed {
                eprintln!("HAL386 preview mount unavailable; value not published");
                self.publication_failed = true;
            }
            return;
        };
        let matches = tree
            .node(preview)
            .is_some_and(|n| n.widget().as_any().is::<Preview>())
            && tree
                .node(bg)
                .is_some_and(|n| n.widget().as_any().is::<Background>());
        if !matches {
            if !self.publication_failed {
                eprintln!("HAL386 preview concrete type changed; value not published");
                self.publication_failed = true;
            }
            return;
        }
        let repaint = tree
            .node_mut(preview)
            .expect("qualified live preview")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Preview>()
            .expect("qualified concrete preview")
            .set_value(value.clone());
        let bgpaint = tree
            .node_mut(bg)
            .expect("qualified live background")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<Background>()
            .expect("qualified concrete background")
            .set_kind(value.request.background);
        // Both widget borrows have ended. This is Paint dirtiness, never Layout.
        if repaint {
            tree.mark_paint_dirty(preview);
        }
        if bgpaint {
            tree.mark_paint_dirty(bg);
        }
        self.pending = None;
        self.publication_failed = false;
        println!(
            "HAL_OPTICS_S2 published preview={} background={} rebuilt=false",
            repaint, bgpaint
        );
    }
}
fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    App::new(AppConfig::new("Glass Material Lab / HAL386 S2").with_size(1280.0, 820.0))
        .run(Lab::new());
}
