---
doc-id: halcyon-guide-shared-depth-viewport
class: first-class
authority: explanatory-non-binding
halcyon-revision: 29388647dd6dc9e5bbea177c94b09425194b16c4
verified-at: 2026-12-26
governing-specs:
  - SPEC-HAL-266A
  - SPEC-HAL-295A
  - SPEC-HAL-357
---

# Render two objects in one viewport and test what you can pick

A drawing plane passes through a solid object. At one moment part of the
grid should hide the object. A moment later the object should hide the
grid. Drawing two complete images in a fixed order cannot give the right
answer everywhere. The two objects need a common camera and depth buffer.

By the end of this exercise you will be able to change one object's
motion, account for the work it causes on the GPU and test which version
of the scene a pointer query can use. The final test runs without a window.

Use [Spatial Domains](../../examples/spatial_domains_3d.rs) in the native
`0.292.0-beta` source checkout with default features and a working GPU.
Start at the repository root.

~~~sh
cargo run --locked --example spatial_domains_3d
~~~

Watch where the amber grid intersects the blue cube. The camera and cube
stay fixed. Resize the window. Notice which parts of the scene change
because of motion and which change because of the viewport's shape.

## Build the world once

A **domain** here is a local coordinate system and the content described
in it. The grid uses `Planar2` with two local axes. The cube uses
`Spatial3`. Each has an **embedding**, which places that local coordinate
system in the shared world using an origin, orientation and uniform scale.

Follow the example in construction order.

1. [Get the GPU resources](../../examples/spatial_domains_3d.rs#L262-L272)
   from the running app. If they are unavailable the example installs
   a diagnostic label. The window and the other labels still have a
   meaningful layout.
2. [Build the composition](../../examples/spatial_domains_3d.rs#L298-L345).
   Register geometry and appearance programs with one `Context3D`.
   Use the returned handles in draw packets. The grid is double-sided so
   you can see it from either side. The cube uses single-sided geometry.
3. [Create both states and a frame](../../examples/spatial_domains_3d.rs#L98-L112).
   Each state places one domain. The frame supplies the complete set of
   states for that composition. `Viewport3D::new_domain_composition`
   takes that frame, the view and a sample count.
4. [Delegate layout, preparation and paint](../../examples/spatial_domains_3d.rs#L164-L209)
   to the embedded viewport. The outer widget owns the animation. In
   particular it exposes both `custom_render_admission` and
   `custom_render_participant_mut`, and forwards unmount to the viewport.

## Move the plane without rebuilding the cube

In a working copy, change the speed factor in
[`advance`](../../examples/spatial_domains_3d.rs#L128-L151) from `0.62` to
`0.31`. Run the example again. At the same update intervals the plane now
takes twice as many updates to traverse its path. Long intervals contribute
at most 0.05 seconds per update, so this is a simulation step limit.

Starting at 1, predict which revision numbers change after one successful
step. Then check your answers against the rest of the method.

| What the number describes | Before | After | Why |
| --- | --- | --- | --- |
| Composition structure | 1 | 1 | Same domains, geometry and draw packets |
| Grid state | 1 | 2 | New embedding |
| Cube state | 1 | 1 | Same retained state |
| Model frame | 1 | 2 | One of the frame's states changed |
| View | 1 | 1 | Camera and projection parameters stayed fixed |

Here is the part of `advance` that supplies both states. The surrounding
method computes the next phase and checks revision increments first.

~~~rust
let frame = self
    .context
    .admit_domain_frame(
        &self.composition,
        DomainFrame3Descriptor::new(next_model_revision, vec![moving_planar_state, self.fixed_spatial_state.clone()]),
    )
    .map_err(|error| error.to_string())?;
self.viewport
    .set_domain_composition_request(Viewport3DViewRevision::new(1), self.view, frame, SampleCount3D::FOUR)
    .map_err(|error| error.to_string())?;
self.phase = next_phase;
self.planar_revision = next_planar_revision;
self.model_revision = next_model_revision;
~~~

The example updates its own counters only after the request succeeds.
A positive step invalidates paint. There is no new widget subtree, new
camera or second copy of the cube's vertices in this loop. If the step
fails, [`update`](../../examples/spatial_domains_3d.rs#L170-L187) logs the
error and stops requesting animation updates.

## Follow one frame onto the GPU

The viewport has a requested state and a prepared result per target.
A request can succeed before the new image exists. This distinction
will matter when we query the scene.

| Stage | Work to look for |
| --- | --- |
| Update | The application sets the requested frame. |
| After layout | [The tree](../../src/core/widget_tree.rs) derives target metrics in `prepare_custom_render_participants_in_root` from the final rectangle and viewport and calls the participant. |
| Preparation | [`Viewport3D`](../../src/three_d/viewport.rs#L4176-L4214) checks the target and selects active or inactive handling. For a changed active frame it can encode new GPU work. |
| Paint | [The widget](../../src/three_d/viewport.rs#L4430-L4441) adds a target-bound image to the scene using its presentation ID. |

### Which size does the camera use?

Suppose a 400 × 300 logical-pixel viewport sits on a target at scale 2.
If only the left half is visible, the full render extent remains 800 × 600.
With aligned edges, the visible coverage is 400 × 600. Use the full
extent for the projection and rays. Using the clipped width would change
the aspect ratio as you scrolled the viewport out of sight.

[`CustomRenderActivity`](../../src/renderer/custom_render_prepare.rs#L32-L81)
carries both physical values for an active target. Coverage also depends
on absolute position and clipping. An inactive target has no usable
visible coverage or no extent. The test below checks what happens to a
ray in that case.

### Where does a custom renderer fit?

Read the [viewport's recording code](../../src/three_d/viewport.rs#L3332-L3411).
It uses [`CustomRenderPass`](https://github.com/halcyon-framework/halcyon/blob/c20ed51eb13e789db5087a7d47970740800a6e9e/src/renderer/custom_render_pass.rs#L682-L736)
as an offscreen producer. The device creates resources and an encoder.
The encoder records commands. The queue receives the finished commands.

1. `begin_frame` acquires the back texture's view and a command encoder.
   A live consumer of the back content can prevent reuse with `ContentPinned`.
2. [`encoder_and_view`](https://github.com/halcyon-framework/halcyon/blob/c20ed51eb13e789db5087a7d47970740800a6e9e/src/renderer/custom_render_pass.rs#L1056-L1071)
   lends both to the producer. This is where rendering code can record
   work for that image. The viewport supplies its depth attachment and,
   when needed, a multisample attachment.
3. `submit_and_swap` submits the work, exchanges front and back and queues
   front registration. Submission, GPU completion and display on a
   monitor are three distinct events.

An external renderer that can record compatible commands into that
encoder and image can use this boundary. It needs resources compatible
with the device, target format and sample count. To share occlusion
across objects, arrange for their draws to use the same depth field.
A separate image for each object has already lost that information by
the time the UI composites it.

## Query the frame that actually prepared

Suppose a user clicks while the next frame is waiting. Using the newest
requested transform could select something that has already moved away
from the cursor in that version. Start with the compatible committed
state of the target the user interacted with.

Add both blocks below at module scope in your copy of
[`examples/spatial_domains_3d.rs`](../../examples/spatial_domains_3d.rs),
just before `fn main()`. Keep the existing imports, constants and demo type.
The first block finds the ray through the center of the sole target and
intersects it with the grid's local plane.

~~~rust
#[cfg(test)]
use halcyon::three_d::{CommittedDomain3, DomainAssociation3Error, PlanarDomainHit3, PlanarRayAccess3};

#[cfg(test)]
fn center_hit(viewport: &Viewport3D) -> Result<Option<(CommittedDomain3, PlanarDomainHit3)>, DomainAssociation3Error> {
    let Some(target) = viewport.current_prepared_target() else {
        return Ok(None);
    };
    let Some((association, ray)) = target.committed_domain_ray(PLANAR_DOMAIN, 0.5, 0.5)? else {
        return Ok(None);
    };

    let hit = ray.intersect_planar(PlanarRayAccess3::TwoSided)?;
    Ok(hit.map(|point| (association, point)))
}
~~~

The returned point lies on a mathematical plane. It may fall beyond the
drawn grid or behind the cube. For a tool that selects a visible item,
also test its bounds and visibility. The [intersection calculation](../../src/three_d/domain.rs#L1000-L1029)
can return no hit for a parallel ray or an intersection behind the ray's
origin. Asking a spatial domain for a planar intersection is an error.

Keep the association alongside the hit. It identifies the committed state
used for the calculation. In a multi-target tool, choose the matching
surface from [`target_statuses()`](../../src/three_d/viewport.rs#L2711-L2732).
`current_prepared_target()` refers to the latest prepared surface, which
is sufficient for this single-target exercise.

### Prove the timing without a window

This test creates a real headless renderer and a compositor surface ID.
It supplies a fixed set of metrics to isolate the participant. In an
application the tree provides those metrics. There is no native window
and the test never asks the OS to present an image.

~~~rust
#[test]
fn hit_follows_preparation() {
    use halcyon::{
        compositor::{Compositor, SceneKey},
        renderer::{CustomRenderActivity, PhysicalExtent, PhysicalRect, wgpu_renderer::WgpuRenderer},
    };

    let renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("headless GPU required");
    let mut demo = SharedSpatialDomainsDemo::new(renderer.gpu_resources()).unwrap();
    let rect = RectF::new(0.0, 0.0, 96.0, 72.0);
    let mut compositor = Compositor::new(rect);
    let extent = PhysicalExtent::new(96, 72);
    let mut metrics = CustomRenderTargetMetrics {
        surface_id: compositor.create_surface(0, rect, SceneKey::BASE),
        app_frame_attempt: None,
        final_logical_rect: rect,
        final_logical_viewport: rect,
        target_logical_extent: rect.size(),
        scale_factor: 1.0,
        target_physical_extent: extent,
        activity: CustomRenderActivity::Active {
            physical_render_extent: extent,
            physical_composition_coverage: PhysicalRect::new(0, 0, 96, 72),
        },
    };

    assert!(center_hit(&demo.viewport).unwrap().is_none());
    demo.prepare_custom_render(&metrics);
    let (first, _) = center_hit(&demo.viewport).unwrap().expect("initial plane");

    assert!(demo.advance(0.016).unwrap());
    assert!(demo.viewport.current_prepared_target().unwrap().is_current_domain_association(&first));

    demo.prepare_custom_render(&metrics);
    let (second, _) = center_hit(&demo.viewport).unwrap().expect("moved plane");
    assert_ne!(first.domain_state_revision(), second.domain_state_revision());
    assert_eq!(first.view_revision(), second.view_revision());
    assert!(!demo.viewport.current_prepared_target().unwrap().is_current_domain_association(&first));

    metrics.activity = CustomRenderActivity::Inactive;
    demo.prepare_custom_render(&metrics);
    assert!(center_hit(&demo.viewport).unwrap().is_none());
    demo.on_unmount();
}
~~~

~~~sh
cargo test --locked --example spatial_domains_3d hit_follows_preparation
~~~

Expect one test to run. The untouched example contains no such test.
A failure at `headless GPU required` means the renderer could not acquire
the adapter or device. You need a working graphics backend to run it.

1. Before preparation, there is no target to query.
2. After preparation, the first hit is valid. `advance` requests a new
   frame. The first association is still current.
3. Preparing the changed frame commits a different grid state with the
   same view revision. The old association is now stale.
4. An inactive target no longer yields a hit.

For deferred work, check `is_current_domain_association` again at the
point of use. If the check fails, discard the hit or repeat the query
against the appropriate target.

## Diagnose the expensive and the misleading cases

Run the repository's [domain tests](../../src/tests/three_d_domain.rs)
and follow the observations below. Unlike the new test above, several
built-in cases return early if [GPU setup](../../src/tests/three_d_domain.rs#L676-L681)
is unavailable. A green run alone cannot establish that those cases
exercised the GPU.

~~~sh
cargo test --locked --lib tests::three_d_domain:: -- --test-threads=1
~~~

| Question | Controlled observation |
| --- | --- |
| Is the depth shared? | [The pixel test](../../src/tests/three_d_domain.rs#L711-L732) uses simpler red and blue geometry. Moving the red plane from Z = −1 to −4 past fixed blue geometry at −3 changes the center pixel from red to blue. |
| Did a camera move rewrite the objects? | [The update test](../../src/tests/three_d_domain.rs#L854-L912) first repeats the same request with unchanged audit counters. A camera move adds one view-block write. A subsequent plane move adds one object-block write. These counts describe this fixture. |
| Can a failed frame change what I pick? | [The failure case](../../src/tests/three_d_domain.rs#L912-L927) requests model revision 3 with an unrepresentable translation. `FailedWithLastGood` retains revision 2 and its ray for the compatible target. |
| Can I keep the hit across a resize? | [Recovery and resize](../../src/tests/three_d_domain.rs#L927-L948) first invalidate the earlier association by committing revision 4. A change from 96 × 72 to 128 × 96 invalidates the recovered association again. |

## Scope and further reading

The original example compiled on macOS arm64 at the pinned revision.
The added test passed there, as did all eight domain tests in a separate
check requiring GPU setup. The moving grid walkthrough is manual. The
speed and the plane selection policy are example choices (authority
**none**, implementation **implemented** in the exercise).

| Binding contract | Implemented operation covered here |
| --- | --- |
| [HAL-357 sections 3–8](../specs/SPEC-HAL-357-Shared-3D-Spatial-Domain-Composition.md) | [Domain states and frames](../../src/three_d/domain.rs#L452-L490), [committed associations and rays](../../src/three_d/viewport.rs#L413-L455) |
| [HAL-266A](../specs/SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md) | [Participant preparation](https://github.com/halcyon-framework/halcyon/blob/16744cc7ecc744a5da053e101624b4beac06ad2e/src/renderer/custom_render_prepare.rs#L456-L469) |
| [HAL-295A](../specs/SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md) | [Offscreen frame, submission and swap](https://github.com/halcyon-framework/halcyon/blob/c20ed51eb13e789db5087a7d47970740800a6e9e/src/renderer/custom_render_pass.rs#L682-L736) |

For a different example of matching a result to the state it belongs to,
try [background analysis](background-jobs.md). For the larger rendering
pipeline see the [dated compositor reference](rendering-and-compositor.md).
