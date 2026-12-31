//! Explicit passive offers retained by the tree's presentation owner.

use super::{TooltipSurface, measure_text};
use crate::{
    core::{
        layout_transition::InterpolatedVisualRects,
        math::RectF,
        text_engine::TextEngine,
        theme::Theme,
        widget::Widget,
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree},
    },
    model::tooltip::{TooltipPayload, passive_hint_rect},
};

#[derive(Default)]
pub(crate) struct HintPlacements {
    offers: Vec<Offer>,
}

#[derive(PartialEq, Eq)]
struct Offer {
    surface:   WidgetHandle<TooltipSurface>,
    workspace: WidgetHandle<dyn Widget>,
    target:    WidgetHandle<dyn Widget>,
    protected: Vec<WidgetHandle<dyn Widget>>,
}

impl WidgetTree {
    /// Offers the existing passive tooltip surface beside one explicit mounted target.
    ///
    /// The tree owns this placement relationship. Neither widget stores another
    /// widget's handle. All handles retain their exact tree and concrete mount.
    /// `protected` contains caller-declared essential controls or composed regions;
    /// use [`WidgetHandle::erase`] to combine their different widget types.
    /// The surface, target and protected regions must belong to `workspace` and
    /// share its actual allocated host.
    ///
    /// Returns `Ok(true)` when the declaration is accepted, not a visibility or
    /// authorization guarantee. An outside-workspace, cross-host or blank offer withdraws the
    /// previous placement and returns `Ok(false)`. A stale/foreign handle returns
    /// its existing access error and withdraws the old offer when the surface is live.
    /// Construction, settlement and retained Update are supported, never Layout/Paint.
    ///
    /// At the ordinary post-layout presentation cut, current clips, scroll and
    /// availability qualify placement. Unsettled transforms, hidden/retired targets,
    /// no-fit and overlap suppress it. Later fitting geometry restores it without
    /// input. Below, above, right and left use the measured stock surface, an eight
    /// unit gap and twelve unit workspace inset. Nothing navigates, focuses, captures
    /// or advances. Keep the instruction in normal flow and withdraw the offer while
    /// another overlay obscures its target. Equal declarations do no paint work.
    pub fn place_passive_hint<S: Widget + ?Sized, T: Widget + ?Sized>(
        &mut self,
        surface: &WidgetHandle<TooltipSurface>,
        workspace: &WidgetHandle<S>,
        target: &WidgetHandle<T>,
        content: TooltipPayload,
        protected: &[WidgetHandle<dyn Widget>],
    ) -> Result<bool, WidgetAccessError> {
        let surface_node = self.resolve_widget_for_mutation(surface)?;
        let validated = (|| {
            let workspace = self.resolve_widget(workspace)?;
            let target = self.resolve_widget(target)?;
            let host = self.allocated_host(surface_node).or(self.root());
            let mut inside = host.is_some()
                && self.allocated_host(workspace).or(self.root()) == host
                && self.allocated_host(target).or(self.root()) == host
                && self.is_descendant_or_same(surface_node, workspace)
                && self.is_descendant_or_same(target, workspace);
            for handle in protected {
                let node = self.resolve_widget(handle)?;
                inside &= self.is_descendant_or_same(node, workspace) && self.allocated_host(node).or(self.root()) == host;
            }
            Ok::<_, WidgetAccessError>(inside)
        })();
        let inside = match validated {
            Ok(inside) => inside,
            Err(error) => {
                self.clear_passive_hint(surface)?;
                return Err(error);
            }
        };
        let TooltipPayload::Text(text) = &content;
        if !inside || text.trim().is_empty() {
            self.clear_passive_hint(surface)?;
            return Ok(false);
        }
        let offer = Offer {
            surface:   surface.clone(),
            workspace: workspace.erase(),
            target:    target.erase(),
            protected: protected.to_vec(),
        };
        let index = self.hint_placements.offers.iter().position(|old| old.surface == *surface);
        let changed = index.is_none_or(|index| self.hint_placements.offers[index] != offer);
        if let Some(index) = index {
            if changed {
                self.hint_placements.offers[index] = offer;
            }
        } else {
            self.hint_placements.offers.push(offer);
        }
        if self.read_widget(surface, |hint| hint.payload.as_ref() != Some(&content))? {
            self.update_widget(surface, |hint, effects| {
                hint.set_content(content);
                effects.invalidate_paint();
            })?;
        }
        if changed {
            self.mark_paint_dirty(surface_node);
        }
        Ok(true)
    }

    /// Withdraws this exact surface's passive placement and hides it changed-only.
    ///
    /// Content and the last point remain available to the original caller-owned
    /// point API. No other offer, hover tooltip, controller or input owner changes.
    pub fn clear_passive_hint(&mut self, surface: &WidgetHandle<TooltipSurface>) -> Result<(), WidgetAccessError> {
        self.resolve_widget_for_mutation(surface)?;
        self.hint_placements.offers.retain(|offer| offer.surface != *surface);
        if self.read_widget(surface, |hint| hint.visible)? {
            self.update_widget(surface, |hint, effects| {
                hint.set_visible(false);
                effects.invalidate_paint();
            })?;
        }
        Ok(())
    }

    pub(crate) fn prepare_passive_hints(&mut self, root: NodeId, theme: &Theme, text: &mut dyn TextEngine, scale: f32, interpolated: &InterpolatedVisualRects) {
        if self.hint_placements.offers.is_empty() {
            return;
        }
        let mut offers = std::mem::take(&mut self.hint_placements.offers);
        offers.retain(|offer| {
            let Ok(surface) = self.resolve_widget(&offer.surface) else { return false };
            if !self.is_descendant_or_same(surface, root) {
                return true;
            }
            let nodes = (|| {
                let workspace = self.resolve_widget(&offer.workspace).ok()?;
                let target = self.resolve_widget(&offer.target).ok()?;
                let protected = offer
                    .protected
                    .iter()
                    .map(|handle| self.resolve_widget(handle).ok())
                    .collect::<Option<Vec<_>>>()?;
                Some((workspace, target, protected))
            })();
            let bounds = nodes.as_ref().and_then(|(workspace, target, protected)| {
                if !self.is_descendant_or_same(surface, *workspace) || !self.is_descendant_or_same(*target, *workspace) {
                    return None;
                }
                let host = self.allocated_host(surface).or(self.root())?;
                if [*workspace, *target]
                    .into_iter()
                    .chain(protected.iter().copied())
                    .any(|node| self.allocated_host(node).or(self.root()) != Some(host))
                {
                    return None;
                }
                let workspace_rect = visible(self, *workspace, *workspace, scale, interpolated, true)?;
                let target_rect = visible(self, *target, *workspace, scale, interpolated, true)?.intersection(&workspace_rect)?;
                let protected = protected
                    .iter()
                    .map(|node| visible(self, *node, *workspace, scale, interpolated, false))
                    .collect::<Option<Vec<_>>>()?;
                let size = self
                    .read_widget(&offer.surface, |surface| surface.payload.as_ref().map(|TooltipPayload::Text(caption)| measure_text(text, theme, caption)))
                    .ok()??;
                passive_hint_rect(target_rect, size, workspace_rect, &protected)
            });
            let Ok(changed) = self.read_widget(&offer.surface, |hint| {
                hint.visible != bounds.is_some() || bounds.is_some_and(|bounds| hint.anchor.x != bounds.x || hint.anchor.y != bounds.y)
            }) else {
                return false;
            };
            if changed {
                let hint = self.node_mut(surface).unwrap().widget.as_any_mut().downcast_mut::<TooltipSurface>().unwrap();
                hint.set_visible(bounds.is_some());
                if let Some(bounds) = bounds {
                    hint.set_anchor(crate::core::math::Point::new(bounds.x, bounds.y));
                }
                self.mark_paint_dirty(surface);
            }
            nodes.is_some()
        });
        self.hint_placements.offers = offers;
    }
}

fn visible(tree: &WidgetTree, node: NodeId, workspace: NodeId, scale: f32, interpolated: &InterpolatedVisualRects, require_enabled: bool) -> Option<RectF> {
    if !tree.is_descendant_or_same(node, workspace) {
        return None;
    }
    let mut ancestor = Some(node);
    while let Some(id) = ancestor {
        let current = tree.node(id)?;
        if tree.is_collapsed_split_child(id)
            || !tree.composite_presentation_visible(id)
            || (require_enabled && tree.admitted_widget_enabled(id) == Some(false))
            || interpolated.get(&current.id).is_some()
        {
            return None;
        }
        ancestor = current.parent;
    }
    let geometry = tree.own_presentation_geometry(node, scale)?;
    geometry
        .rect
        .translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1)
        .intersection(&geometry.clip)?
        .intersection(&geometry.root_viewport)
        .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
}

#[cfg(test)]
mod tests;
