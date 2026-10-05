use halcyon::core::appearance::{AppearanceImageSource, AppearanceSurface};
use halcyon::core::math::RectF;
use halcyon::core::paint::{
    Color, ColorStop, GradientDef, GradientKind, PaintSink, SurfaceFill, SurfaceGradient,
    SurfaceImage,
};
use halcyon::core::scene::{ImageTextureSource, SceneBuilder, SceneNode};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountingAllocator;
thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.with(|count| {
            if let Some(n) = count.get() {
                count.set(Some(n + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        COUNT.with(|count| {
            if let Some(n) = count.get() {
                count.set(Some(n + 1));
            }
        });
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn gradient() -> GradientDef {
    GradientDef {
        kind: GradientKind::Linear,
        stops: vec![
            ColorStop {
                offset: 0.0,
                color: Color::from_srgb(0.2, 0.4, 0.8, 0.5),
            },
            ColorStop {
                offset: 1.0,
                color: Color::from_srgb(0.8, 0.4, 0.2, 1.0),
            },
        ],
        p0: (0.0, 0.0),
        p1: (1.0, 1.0),
    }
}

#[test]
fn surface_fill_solid_emits_one_existing_rect_without_material_allocation() {
    let rect = RectF::new(2.0, 3.0, 40.0, 20.0);
    let color = Color::from_srgb(0.2, 0.4, 0.8, 0.5);
    let fill = SurfaceFill::Solid(color);
    let mut scene = SceneBuilder::new();
    PaintSink::push_rect(&mut scene, rect, color, 7, None);
    COUNT.with(|count| count.set(Some(0)));
    scene.push_surface_fill(rect, &fill.clone(), 7, None);
    let allocations = COUNT.with(|count| count.replace(None).unwrap());
    assert_eq!(allocations, 0);
    let scene = scene.build();
    assert_eq!(scene.root.len(), 2);
    let (SceneNode::Rect(old), SceneNode::Rect(new)) = (&scene.root[0], &scene.root[1]) else {
        panic!("Solid must use the existing Rect primitive");
    };
    assert_eq!(old.rect, new.rect);
    assert_eq!(old.color, new.color);
    assert_eq!(old.z_index, new.z_index);
    assert_eq!(old.key, new.key);
}

#[test]
fn surface_fill_gradient_is_bounded_immutable_and_uses_existing_definition() {
    let mut authored = gradient();
    let frozen = SurfaceGradient::new(authored.clone()).unwrap();
    authored.stops[0].color = Color::WHITE;
    assert_ne!(frozen.definition(), &authored);
    let clone = frozen.clone();
    assert!(std::ptr::eq(frozen.definition(), clone.definition()));
    let mut scene = SceneBuilder::new();
    scene.push_surface_fill(
        RectF::new(0.0, 0.0, 40.0, 20.0),
        &SurfaceFill::Gradient(frozen.clone()),
        3,
        None,
    );
    let scene = scene.build();
    let SceneNode::GradientRect(node) = &scene.root[0] else {
        panic!("existing GradientRect required")
    };
    assert_eq!(&node.gradient, frozen.definition());
    assert_eq!(node.radius, 0.0);
    let appearance: AppearanceSurface = SurfaceFill::Gradient(frozen);
    assert!(matches!(appearance, SurfaceFill::Gradient(_)));
}

#[test]
fn surface_fill_gradient_rejects_unrepresentable_stop_sequences_before_paint() {
    let mut value = gradient();
    value.stops.truncate(1);
    assert!(SurfaceGradient::new(value).is_err());
    let mut value = gradient();
    value.stops = vec![value.stops[0]; 9];
    assert!(SurfaceGradient::new(value).is_err());
    let mut value = gradient();
    value.stops.swap(0, 1);
    assert!(SurfaceGradient::new(value).is_err());
}

#[test]
fn surface_fill_image_preserves_current_binding_uv_and_straight_tint() {
    let tint = Color::from_srgb(0.5, 0.7, 0.9, 0.5);
    let image = SurfaceImage {
        source: 42,
        uv_rect: RectF::new(0.25, 0.0, 0.5, 1.0),
        tint,
    };
    let mut scene = SceneBuilder::new();
    scene.push_surface_fill(
        RectF::new(0.0, 0.0, 40.0, 20.0),
        &SurfaceFill::Image(image),
        3,
        None,
    );
    let scene = scene.build();
    let SceneNode::Image(node) = &scene.root[0] else {
        panic!("existing Image required")
    };
    assert_eq!(node.texture_source, ImageTextureSource::Registered(42));
    assert_eq!(node.uv_rect, image.uv_rect);
    assert_eq!(node.tint, tint.into());
    let request: AppearanceSurface = SurfaceFill::Image(SurfaceImage {
        source: AppearanceImageSource::CurrentBinding { texture_id: 42 },
        uv_rect: image.uv_rect,
        tint,
    });
    assert!(matches!(request, SurfaceFill::Image(_)));
}
