use std::sync::Arc;

use crate::{
    core::{
        math::{Point, RectF},
        scene::{ClipNode, RetainedFragmentNode, SceneNode},
        scene_identity::SceneNodeKey,
        text_engine::TextGenerationLease,
    },
    utils::id::TreeWidgetId,
};

use super::{PresentationLimits, PresentationSource};

/// Specific capability absent from the current source/operation admission profile.
/// This names missing support; it does not create an automatic retry or a running interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingPresentationCapability {
    /// Affine projection execution is outside the current profile.
    Affine,

    /// Isolated group opacity is outside the current profile.
    IsolatedOpacity,

    /// Required rounded or soft coverage has no admitted execution here.
    SoftMask,

    /// Logical member paint sources remain unadmitted.
    MemberSource,

    /// Resource-backed paint requires an admitted immutable content-generation path.
    ResourceContentLease,

    /// The producer or scene-node kind is outside the current certification profile.
    SourceProducer,

    /// Scroll, overlay or related scope constraints are not admitted by this profile.
    ScrollOrOverlay,

    /// Text requires an owner-provided exact font-generation lease.
    TextGeneration,

    /// No qualified execution-target/surface association is available.
    ExecutionTarget,
}

/// Typed refusal from the existing deferred, retained or execution-reconciliation gates.
/// The reason preserves the distinction between unsupported capability, invalid input
/// and unavailable evidence; it does not imply a semantic failure or display rollback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationFailure {
    /// The request needs the specified capability before this profile can admit it.
    PendingCapability(PendingPresentationCapability),

    /// Participant scope, owner relation or competing projection failed ownership admission.
    RefusedOwnership,

    /// Source values, causal ordering or a required source publication failed validation.
    RefusedSource,

    /// Bounds, coordinate lineage or the required paint coverage could not be preserved.
    RefusedCoverage,

    /// Capture would retain or contradict a current authority cue.
    RefusedCue,

    /// A finite count/storage/work limit or checked identifier/accounting operation was exhausted.
    RefusedBudget,

    /// A required resource generation or matching execution association is unavailable.
    UnavailableResource,

    /// The required frame publication was unavailable, including an advanced first sample.
    ExpiredFirstPublication,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct OccurrenceId(u64);

impl OccurrenceId {
    pub(crate) fn new(value: u64) -> Self {
        assert_ne!(value, 0);
        Self(value)
    }

    #[cfg(debug_assertions)]
    pub(crate) fn qualify(self, key: SceneNodeKey) -> SceneNodeKey {
        key.for_occurrence(self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceRole {
    Current,
    Historical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SourceGenerationId(pub(crate) u64);

/// Produced by the retained traversal, not by request authors. Widget membership
/// is provenance only; the generation holds no widget or semantic sidecar.
#[derive(Debug, Clone)]
pub(crate) struct CertifiedSource {
    pub address:              PresentationSource,
    pub generation:           SourceGenerationId,
    pub bounds:               RectF,
    pub paint:                Arc<[SceneNode]>,
    pub members:              Arc<[TreeWidgetId]>,
    pub host_path:            Arc<[TreeWidgetId]>,
    pub font:                 Option<TextGenerationLease>,
    pub scale_bits:           u32,
    pub structure_generation: u64,
    pub charge:               PresentationCharge,
    #[cfg(debug_assertions)]
    pub authored_affinity:    std::collections::HashMap<SceneNodeKey, u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PresentationCharge {
    pub nodes:      usize,
    pub cpu_bytes:  usize,
    pub text_bytes: usize,
    pub font_bytes: usize,
    pub depth:      usize,
    pub edges:      usize,
}

impl PresentationCharge {
    pub(crate) fn add(&mut self, other: Self) -> Result<(), PresentationFailure> {
        self.nodes = self.nodes.checked_add(other.nodes).ok_or(PresentationFailure::RefusedBudget)?;
        self.cpu_bytes = self.cpu_bytes.checked_add(other.cpu_bytes).ok_or(PresentationFailure::RefusedBudget)?;
        self.text_bytes = self.text_bytes.checked_add(other.text_bytes).ok_or(PresentationFailure::RefusedBudget)?;
        self.font_bytes = self.font_bytes.checked_add(other.font_bytes).ok_or(PresentationFailure::RefusedBudget)?;
        self.edges = self.edges.checked_add(other.edges).ok_or(PresentationFailure::RefusedBudget)?;
        self.depth = self.depth.max(other.depth);
        Ok(())
    }

    pub(crate) fn within(&self, limits: PresentationLimits) -> bool {
        self.nodes <= limits.nodes
            && self.cpu_bytes <= limits.cpu_bytes
            && self.text_bytes <= limits.text_bytes
            && self.font_bytes <= limits.font_bytes
            && self.depth <= limits.depth
            && self.edges <= limits.dependency_edges
    }
}

pub(crate) fn admit_paint_values(
    nodes: &[SceneNode],
    font: Option<&TextGenerationLease>,
    limits: PresentationLimits,
) -> Result<PresentationCharge, PresentationFailure> {
    fn visit(
        nodes: &[SceneNode],
        depth: usize,
        charge: &mut PresentationCharge,
        has_text: &mut bool,
        limits: PresentationLimits,
    ) -> Result<(), PresentationFailure> {
        if depth > limits.depth {
            return Err(PresentationFailure::RefusedBudget);
        }

        for node in nodes {
            charge.add(PresentationCharge {
                nodes: 1,
                cpu_bytes: std::mem::size_of::<SceneNode>(),
                depth,
                edges: 1,
                ..Default::default()
            })?;

            if !charge.within(limits) {
                return Err(PresentationFailure::RefusedBudget);
            }

            match node {
                SceneNode::RetainedFragment(fragment) => {
                    if fragment.paint_translation != (0.0, 0.0) {
                        return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::SourceProducer));
                    }

                    charge.add(PresentationCharge {
                        cpu_bytes: 2 * std::mem::size_of::<usize>(),
                        ..Default::default()
                    })?;
                    visit(&fragment.children, depth + 1, charge, has_text, limits)?;
                }
                SceneNode::Clip(clip) => {
                    if clip.rounded.is_some() {
                        return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::SoftMask));
                    }

                    valid_rect(clip.rect)?;
                    charge.add(PresentationCharge {
                        cpu_bytes: (clip.children.capacity() - clip.children.len()) * std::mem::size_of::<SceneNode>(),
                        ..Default::default()
                    })?;
                    visit(&clip.children, depth + 1, charge, has_text, limits)?;
                }
                SceneNode::Rect(rect) => {
                    valid_rect(rect.rect)?;
                    valid_color(rect.color)?;
                    valid_z(rect.z_index)?;
                }
                SceneNode::BorderRect(rect) => {
                    valid_rect(rect.rect)?;
                    valid_color(rect.fill_color)?;
                    valid_color(rect.border_color)?;
                    valid_z(rect.z_index)?;

                    if !rect.radius.is_finite() || rect.radius < 0.0 || !rect.border_width.is_finite() || rect.border_width < 0.0 {
                        return Err(PresentationFailure::RefusedSource);
                    }
                }
                SceneNode::RoundedRect(rect) => {
                    valid_rect(rect.rect)?;
                    valid_color(rect.color)?;
                    valid_z(rect.z_index)?;

                    if !rect.radius.is_finite() || rect.radius < 0.0 {
                        return Err(PresentationFailure::RefusedSource);
                    }
                }
                SceneNode::RoundedRectCorners(rect) => {
                    valid_color(rect.color)?;
                    valid_z(rect.z_index)?;

                    if !crate::core::scene::valid_rect_corners(rect.rect, rect.corners) {
                        return Err(PresentationFailure::RefusedSource);
                    }
                }
                SceneNode::BorderRectCorners(rect) => {
                    valid_color(rect.fill_color)?;
                    valid_color(rect.border_color)?;
                    valid_z(rect.z_index)?;

                    if !crate::core::scene::valid_rect_corners(rect.rect, rect.corners) || !rect.border_width.is_finite() || rect.border_width < 0.0 {
                        return Err(PresentationFailure::RefusedSource);
                    }
                }
                SceneNode::Text(text) => {
                    valid_color(text.color)?;
                    valid_z(text.z_index)?;

                    if !text.position.x.is_finite() || !text.position.y.is_finite() || !text.font_size.is_finite() || text.font_size <= 0.0 {
                        return Err(PresentationFailure::RefusedSource);
                    }

                    // The supported producer profile has no selection/caret cues.
                    if !text.backgrounds.is_empty() {
                        return Err(PresentationFailure::RefusedCue);
                    }

                    *has_text = true;
                    charge.add(PresentationCharge {
                        cpu_bytes: text.text.capacity(),
                        text_bytes: text.text.len(),
                        ..Default::default()
                    })?;
                }
                SceneNode::Image(_) => {
                    return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::ResourceContentLease));
                }
                SceneNode::Scroll(_) => {
                    return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::ScrollOrOverlay));
                }
                SceneNode::Layer(_) => {
                    return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::IsolatedOpacity));
                }
                _ => {
                    return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::SourceProducer));
                }
            }
        }

        Ok(())
    }

    // Charge complete paint values before accounting for their required font generation.
    let mut charge = PresentationCharge::default();
    let mut has_text = false;
    visit(nodes, 1, &mut charge, &mut has_text, limits)?;

    if has_text {
        charge.font_bytes = font
            .ok_or(PresentationFailure::PendingCapability(PendingPresentationCapability::TextGeneration))?
            .retained_bytes();
        charge.cpu_bytes = charge.cpu_bytes.checked_add(charge.font_bytes).ok_or(PresentationFailure::RefusedBudget)?;
    }

    if !charge.within(limits) {
        return Err(PresentationFailure::RefusedBudget);
    }

    Ok(charge)
}

pub(crate) fn valid_rect(rect: RectF) -> Result<(), PresentationFailure> {
    if [rect.x, rect.y, rect.width, rect.height, rect.x + rect.width, rect.y + rect.height]
        .iter()
        .all(|v| v.is_finite())
        && rect.width >= 0.0
        && rect.height >= 0.0
    {
        Ok(())
    } else {
        Err(PresentationFailure::RefusedCoverage)
    }
}

fn valid_color(color: crate::core::scene::Color) -> Result<(), PresentationFailure> {
    if [color.r, color.g, color.b, color.a].iter().all(|v| v.is_finite()) && (0.0..=1.0).contains(&color.a) {
        Ok(())
    } else {
        Err(PresentationFailure::RefusedSource)
    }
}

fn valid_z(z: u32) -> Result<(), PresentationFailure> {
    if z >= crate::core::scene::LAYER_OVERLAY {
        Err(PresentationFailure::PendingCapability(PendingPresentationCapability::ScrollOrOverlay))
    } else {
        Ok(())
    }
}

fn translate_rect(rect: RectF, offset: Point) -> Result<RectF, PresentationFailure> {
    let result = RectF::new(rect.x + offset.x, rect.y + offset.y, rect.width, rect.height);
    if [result.x, result.y, result.width, result.height].iter().all(|v| v.is_finite()) {
        Ok(result)
    } else {
        Err(PresentationFailure::RefusedCoverage)
    }
}

/// Called only after traversal has certified the closed source cut. External
/// barriers remain outside this value tree, at their original host scopes.
pub(crate) fn project_paint_values(
    source: &[SceneNode],
    occurrence: OccurrenceId,
    role: SourceRole,
    translation: Point,
) -> Result<Arc<[SceneNode]>, PresentationFailure> {
    if !translation.x.is_finite() || !translation.y.is_finite() {
        return Err(PresentationFailure::RefusedCoverage);
    }
    project_nodes(source, occurrence, role, translation, &mut 0)
}

fn project_nodes(
    source: &[SceneNode],
    occurrence: OccurrenceId,
    role: SourceRole,
    translation: Point,
    ordinal: &mut u64,
) -> Result<Arc<[SceneNode]>, PresentationFailure> {
    let mut projected = Vec::with_capacity(source.len());

    for node in source {
        // Qualify paint keys in the occurrence namespace without creating semantic identities.
        let key = node
            .key()
            .map_or_else(|| SceneNodeKey::anonymous_occurrence(occurrence.0, *ordinal), |key| key.for_occurrence(occurrence.0));
        *ordinal = ordinal.checked_add(1).ok_or(PresentationFailure::RefusedBudget)?;

        let value = match node {
            SceneNode::RetainedFragment(fragment) => {
                if fragment.paint_translation != (0.0, 0.0) {
                    return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::SourceProducer));
                }

                SceneNode::RetainedFragment(RetainedFragmentNode {
                    children:               project_nodes(&fragment.children, occurrence, role, translation, ordinal)?,
                    control_subtree_member: None,
                    modal_band:             fragment.modal_band,
                    paint_translation:      (0.0, 0.0),
                })
            }
            SceneNode::Clip(clip) => {
                if clip.rounded.is_some() {
                    return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::SoftMask));
                }

                let mut clip = clip.clone();

                if role == SourceRole::Historical {
                    clip.rect = translate_rect(clip.rect, translation)?;
                }

                clip.children = project_nodes(&clip.children, occurrence, role, translation, ordinal)?.to_vec();
                clip.key = Some(key);
                SceneNode::Clip(clip)
            }
            SceneNode::Rect(rect) => {
                let mut rect = rect.clone();
                rect.rect = translate_rect(rect.rect, translation)?;
                rect.key = Some(key);
                SceneNode::Rect(rect)
            }
            SceneNode::BorderRect(rect) => {
                let mut rect = rect.clone();
                rect.rect = translate_rect(rect.rect, translation)?;
                rect.key = Some(key);
                SceneNode::BorderRect(rect)
            }
            SceneNode::RoundedRect(rect) => {
                let mut rect = rect.clone();
                rect.rect = translate_rect(rect.rect, translation)?;
                rect.key = Some(key);
                SceneNode::RoundedRect(rect)
            }
            SceneNode::RoundedRectCorners(rect) => {
                if !crate::core::scene::valid_rect_corners(rect.rect, rect.corners) {
                    return Err(PresentationFailure::RefusedSource);
                }

                let mut rect = rect.clone();
                rect.rect = translate_rect(rect.rect, translation)?;

                if !crate::core::scene::valid_rect_corners(rect.rect, rect.corners) {
                    return Err(PresentationFailure::RefusedCoverage);
                }

                rect.key = Some(key);
                SceneNode::RoundedRectCorners(rect)
            }
            SceneNode::BorderRectCorners(rect) => {
                if !crate::core::scene::valid_rect_corners(rect.rect, rect.corners) || !rect.border_width.is_finite() || rect.border_width < 0.0 {
                    return Err(PresentationFailure::RefusedSource);
                }

                let mut rect = rect.clone();
                rect.rect = translate_rect(rect.rect, translation)?;

                if !crate::core::scene::valid_rect_corners(rect.rect, rect.corners) {
                    return Err(PresentationFailure::RefusedCoverage);
                }

                rect.key = Some(key);
                SceneNode::BorderRectCorners(rect)
            }
            SceneNode::Text(text) => {
                let mut text = text.clone();
                text.position.x += translation.x;
                text.position.y += translation.y;

                if !text.position.x.is_finite() || !text.position.y.is_finite() {
                    return Err(PresentationFailure::RefusedCoverage);
                }

                text.key = Some(key);
                SceneNode::Text(text)
            }
            SceneNode::Image(_) => {
                return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::ResourceContentLease));
            }
            SceneNode::Scroll(_) => {
                return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::ScrollOrOverlay));
            }
            SceneNode::Layer(_) => {
                return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::IsolatedOpacity));
            }
            _ => {
                return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::SourceProducer));
            }
        };

        projected.push(value);
    }

    Ok(projected.into())
}

/// A binary scissor has once-per-group coverage equivalent to the same binary
/// restriction on every contribution. This admits no soft/rounded mask algebra.
pub(crate) fn apply_presentation_mask(source: Arc<[SceneNode]>, mask: RectF) -> Arc<[SceneNode]> {
    Arc::from([SceneNode::Clip(ClipNode {
        rect:     mask,
        rounded:  None,
        children: vec![SceneNode::RetainedFragment(RetainedFragmentNode {
            children:               source,
            control_subtree_member: None,
            modal_band:             None,
            paint_translation:      (0.0, 0.0),
        })],
        z_index:  0,
        key:      None,
    })])
}

pub(crate) fn paint_values_equal(a: &[SceneNode], b: &[SceneNode]) -> bool {
    fn fill(node: &SceneNode) -> Option<(RectF, crate::core::scene::Color, [f32; 4], Option<SceneNodeKey>, u32)> {
        match node {
            SceneNode::RoundedRect(n) => Some((n.rect, n.color, [n.radius; 4], n.key, n.z_index)),
            SceneNode::RoundedRectCorners(n) => Some((n.rect, n.color, n.corners.to_array(), n.key, n.z_index)),
            _ => None,
        }
    }

    fn border(node: &SceneNode) -> Option<(RectF, crate::core::scene::Color, crate::core::scene::Color, f32, [f32; 4], Option<SceneNodeKey>, u32)> {
        match node {
            SceneNode::BorderRect(n) => Some((n.rect, n.fill_color, n.border_color, n.border_width, [n.radius; 4], n.key, n.z_index)),
            SceneNode::BorderRectCorners(n) => Some((n.rect, n.fill_color, n.border_color, n.border_width, n.corners.to_array(), n.key, n.z_index)),
            _ => None,
        }
    }

    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| match (a, b) {
            _ if fill(a).is_some() && fill(b).is_some() => fill(a) == fill(b),
            _ if border(a).is_some() && border(b).is_some() => border(a) == border(b),
            (SceneNode::RetainedFragment(a), SceneNode::RetainedFragment(b)) => {
                a.modal_band == b.modal_band && a.paint_translation == b.paint_translation && paint_values_equal(&a.children, &b.children)
            }
            (SceneNode::Clip(a), SceneNode::Clip(b)) => {
                a.rect == b.rect && a.rounded == b.rounded && a.key == b.key && a.z_index == b.z_index && paint_values_equal(&a.children, &b.children)
            }
            (SceneNode::Rect(a), SceneNode::Rect(b)) => a.rect == b.rect && a.color == b.color && a.key == b.key && a.z_index == b.z_index,
            (SceneNode::Text(a), SceneNode::Text(b)) => {
                a.text == b.text
                    && a.font_size == b.font_size
                    && a.color == b.color
                    && a.position == b.position
                    && a.key == b.key
                    && a.z_index == b.z_index
                    && a.backgrounds.is_empty()
                    && b.backgrounds.is_empty()
            }
            _ => false,
        })
}

#[cfg(test)]
mod per_corner_tests {
    use super::*;
    use crate::core::{
        paint::{self, PaintSink},
        scene::{BorderRectCornersNode, RoundedRectCornersNode, SceneBuilder},
    };

    #[test]
    fn per_corner_occurrence_admission_translation_and_family_values() {
        let limits = PresentationLimits {
            groups:                  1,
            queued_requests:         1,
            sources:                 1,
            source_widgets:          1,
            occurrences:             1,
            generations:             1,
            nodes:                   16,
            depth:                   4,
            dependency_edges:        16,
            cpu_bytes:               65536,
            text_bytes:              1024,
            font_bytes:              1024,
            resource_bytes:          0,
            in_flight_bytes:         65536,
            capture_nodes_per_frame: 16,
            max_duration_secs:       1.0,
            max_historical_age_ms:   1000,
        };
        let rect = RectF::new(1.25, 2.5, 40.0, 20.0);
        let corners = paint::RoundedCorners::new(1.0, 3.0, 7.0, 5.0);
        let key = SceneNodeKey::new(61);
        let edge_key = SceneNodeKey::new(62);
        let fill_color = paint::Color::from_hex(0xE0A020);
        let border_color = paint::Color::from_hex(0x387FC8);
        let make = |corners| {
            let mut scene = SceneBuilder::new();
            PaintSink::push_rounded_rect(&mut scene, rect, fill_color, corners, 3, Some(key));
            PaintSink::push_border_rounded_rect(&mut scene, rect, border_color, 1.5, corners, 4, Some(edge_key));
            scene.build().root
        };
        let source = make(corners);
        let charge = admit_paint_values(&source, None, limits).unwrap();
        assert_eq!(charge.nodes, 2);
        let projected = project_paint_values(&source, OccurrenceId(17), SourceRole::Historical, Point::new(4.5, -0.75)).unwrap();
        let [SceneNode::RoundedRectCorners(fill), SceneNode::BorderRectCorners(border)] = projected.as_ref() else {
            panic!()
        };
        let moved = RectF::new(5.75, 1.75, 40.0, 20.0);
        assert_eq!((fill.rect, fill.corners, fill.key, fill.z_index), (moved, corners, Some(key.for_occurrence(17)), 3));
        assert_eq!((border.rect, border.corners, border.key, border.z_index, border.border_width), (moved, corners, Some(edge_key.for_occurrence(17)), 4, 1.5));
        assert_eq!(fill.color, crate::core::scene::Color::from(fill_color));
        assert_eq!(border.fill_color, crate::core::scene::Color::TRANSPARENT);
        assert_eq!(border.border_color, crate::core::scene::Color::from(border_color));
        assert!(paint_values_equal(&source, &source.clone()));
        for slot in 0..4 {
            let mut values = corners.to_array();
            values[slot] += 0.25;
            let mutation = make(paint::RoundedCorners::new(values[0], values[1], values[3], values[2]));
            for family in 0..2 {
                let mut changed = source.clone();
                changed[family] = mutation[family].clone();
                assert!(!paint_values_equal(&source, &changed), "family {family}, corner {slot}");
                assert!(!paint_values_equal(&changed, &source), "reverse family {family}, corner {slot}");
                let unchanged = 1 - family;
                assert!(paint_values_equal(&source[unchanged..=unchanged], &changed[unchanged..=unchanged]));
            }
        }
        let scalar = make(paint::RoundedCorners::uniform(4.0));
        let expand_scalar = |nodes: &[SceneNode]| {
            nodes
                .iter()
                .map(|node| match node {
                    SceneNode::RoundedRect(n) => SceneNode::RoundedRectCorners(RoundedRectCornersNode {
                        rect:    n.rect,
                        color:   n.color,
                        corners: paint::RoundedCorners::uniform(n.radius),
                        key:     n.key,
                        z_index: n.z_index,
                    }),
                    SceneNode::BorderRect(n) => SceneNode::BorderRectCorners(BorderRectCornersNode {
                        rect:         n.rect,
                        fill_color:   n.fill_color,
                        border_color: n.border_color,
                        border_width: n.border_width,
                        corners:      paint::RoundedCorners::uniform(n.radius),
                        key:          n.key,
                        z_index:      n.z_index,
                    }),
                    _ => panic!(),
                })
                .collect::<Vec<_>>()
        };
        let expanded = expand_scalar(&scalar);
        assert!(paint_values_equal(&scalar, &expanded) && paint_values_equal(&expanded, &scalar));
        let zero = make(paint::RoundedCorners::uniform(0.0));
        let zero_corners = expand_scalar(&zero);
        assert!(paint_values_equal(&zero, &zero_corners) && paint_values_equal(&zero_corners, &zero));
        for (rect, translation) in [
            (RectF::new(0.0, 0.0, 2.0e38, 20.0), Point::new(2.0e38, 0.0)),
            (RectF::new(0.0, 0.0, 20.0, 2.0e38), Point::new(0.0, 2.0e38)),
        ] {
            let mut huge = SceneBuilder::new();
            let corners = paint::RoundedCorners::new(2.0, 0.0, 2.0, 0.0);
            PaintSink::push_rounded_rect(&mut huge, rect, paint::Color::WHITE, corners, 3, Some(key));
            PaintSink::push_border_rounded_rect(&mut huge, rect, paint::Color::WHITE, 1.5, corners, 4, Some(edge_key));
            let huge = huge.build();
            assert!(admit_paint_values(&huge.root, None, limits).is_ok(), "finite source edges are valid before translation");
            for node in &huge.root {
                assert!(matches!(
                    project_paint_values(std::slice::from_ref(node), OccurrenceId(17), SourceRole::Historical, translation),
                    Err(PresentationFailure::RefusedCoverage)
                ));
            }
            let mut legacy = SceneBuilder::new();
            let corners = paint::RoundedCorners::uniform(2.0);
            PaintSink::push_rounded_rect(&mut legacy, rect, paint::Color::WHITE, corners, 3, Some(key));
            PaintSink::push_border_rounded_rect(&mut legacy, rect, paint::Color::WHITE, 1.5, corners, 4, Some(edge_key));
            assert!(
                project_paint_values(&legacy.build().root, OccurrenceId(17), SourceRole::Historical, translation).is_ok(),
                "legacy scalar translation behavior is unchanged"
            );
        }
        for invalid in [
            paint::RoundedCorners::new(-1.0, 2.0, 3.0, 4.0),
            paint::RoundedCorners::new(1.0, 2.0, 3.0, 11.0),
            paint::RoundedCorners::new(1.0, f32::NAN, 3.0, 4.0),
        ] {
            let mut nodes = source.clone();
            let SceneNode::RoundedRectCorners(fill) = &mut nodes[0] else { panic!() };
            fill.corners = invalid;
            let SceneNode::BorderRectCorners(border) = &mut nodes[1] else { panic!() };
            border.corners = invalid;
            for node in nodes {
                assert!(matches!(admit_paint_values(std::slice::from_ref(&node), None, limits), Err(PresentationFailure::RefusedSource)));
                assert!(matches!(
                    project_paint_values(&[node], OccurrenceId(17), SourceRole::Historical, Point::new(0.0, 0.0)),
                    Err(PresentationFailure::RefusedSource)
                ));
            }
        }
    }
}
