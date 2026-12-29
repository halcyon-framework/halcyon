//! Select a registered font face by family and style or by character coverage.
//!
//! [`FontResolver::resolve`] matches a font stack without examining text.
//! Use [`FontResolver::find_fallback_for_char`] for a separate character query.
//! Both return [`ResolvedFontFace`] metadata on success. Neither query loads
//! fonts or searches the operating system.

use crate::platform::font_manager::{FontFaceCatalog, FontFamily, FontManager, FontStack, FontWeight, ResolvedFontFace};

enum RegistryView<'a> {
    Manager(&'a FontManager),
    Catalog(&'a FontFaceCatalog),
}

/// Selects faces from a borrowed [`FontManager`] or [`FontFaceCatalog`].
///
/// Both views exclude dedicated UI faces from generic matching and fallback.
/// An exact desktop family request prefers application faces of that family.
///
/// Generic name heuristics, last-resort selection and character fallback use
/// the same score. Start with `900` minus the absolute numeric weight difference.
/// Add `1000` if the italic flags match and one point per 100 characters in
/// the stored coverage map, rounding down. The highest score wins, with ties
/// going to the lowest font ID.
pub struct FontResolver<'a> {
    view: RegistryView<'a>,
}

impl<'a> FontResolver<'a> {
    /// Borrow the manager without copying its registry. Matching uses the
    /// weight and italic flag supplied at registration.
    pub fn new(font_manager: &'a FontManager) -> Self {
        Self {
            view: RegistryView::Manager(font_manager),
        }
    }

    /// Borrow an immutable catalog without copying it.
    ///
    /// [`FontManager::face_catalog`] captures the weight and italic flag parsed
    /// from each face. These can differ from the registered values. Later
    /// registrations leave the snapshot unchanged.
    pub fn with_catalog(catalog: &'a FontFaceCatalog) -> Self {
        Self {
            view: RegistryView::Catalog(catalog),
        }
    }

    fn faces(&self) -> Vec<ResolvedFontFace> {
        let mut faces: Vec<ResolvedFontFace> = match self.view {
            RegistryView::Manager(manager) => manager
                .faces()
                .filter(|face| !manager.is_default_ui_medium(face.font_id) && !manager.is_ui_caption(face.font_id) && !manager.is_desktop_font(face.font_id))
                .map(|face| ResolvedFontFace::from_loaded(face))
                .collect(),
            RegistryView::Catalog(catalog) => catalog
                .faces()
                .filter(|face| {
                    let id = face.binding.font_id();
                    !catalog.is_default_ui_medium(id) && !catalog.is_ui_caption(id) && catalog.desktop_font(id).is_none()
                })
                .map(|face| face.resolved.clone())
                .collect(),
        };
        faces.sort_by_key(|face: &ResolvedFontFace| face.font_id);
        faces
    }

    fn find(&self, family: &str, weight: FontWeight, italic: bool) -> Option<ResolvedFontFace> {
        match self.view {
            RegistryView::Manager(manager) => manager.find(family, weight, italic).map(|face| ResolvedFontFace::from_loaded(&face)),
            RegistryView::Catalog(catalog) => catalog.find(family, weight, italic),
        }
    }

    /// Try the families in `stack` in order and return metadata for the first
    /// match, falling back to other registered faces if needed.
    ///
    /// Named families require a case-sensitive name match and the requested
    /// italic flag. The closest numeric weight wins, then the lowest font ID.
    /// A generic family first tries its exact category name by the same rules.
    /// If that fails, the resolver scores faces whose registered names suggest
    /// the category.
    ///
    /// If the stack is empty or no entry matches, the resolver tries `SansSerif`,
    /// `SystemUI`, `Serif` and `Monospace` in that order. As a last resort, it
    /// chooses the highest-scoring face across all families. It returns `None`
    /// only when no face is eligible.
    ///
    /// This query does not check whether the selected face covers any particular text.
    pub fn resolve(&self, stack: &FontStack, weight: FontWeight, italic: bool) -> Option<ResolvedFontFace> {
        for family in stack.iter() {
            if let Some(face) = self.resolve_family(family, weight, italic) {
                return Some(face);
            }
        }

        let fallback_order = [FontFamily::SansSerif, FontFamily::SystemUI, FontFamily::Serif, FontFamily::Monospace];

        for family in &fallback_order {
            if let Some(face) = self.resolve_family(family, weight, italic) {
                return Some(face);
            }
        }

        // The last resort scores style and coverage together, regardless of family.
        self.find_best_coverage_face(weight, italic)
    }

    /// Return metadata for the highest-scoring eligible face whose stored
    /// coverage map contains `ch`, or `None` if no such face exists.
    ///
    /// The lower font ID wins a tie. The coverage check uses only the stored
    /// map. Paragraph layout still has to shape and accept the entire source cluster.
    pub fn find_fallback_for_char(&self, ch: char, weight: FontWeight, italic: bool) -> Option<ResolvedFontFace> {
        let mut candidates: Vec<ResolvedFontFace> = self.faces().into_iter().filter(|face| face.coverage_map.covers(ch)).collect();

        if candidates.is_empty() {
            return None;
        }

        candidates.sort_by(|a, b| {
            let a_score = self.style_match_score(a, weight, italic);
            let b_score = self.style_match_score(b, weight, italic);
            b_score.cmp(&a_score).then_with(|| a.font_id.cmp(&b.font_id))
        });

        candidates.first().cloned()
    }

    /// Coverage only filters trials. The paragraph owner must still shape the
    /// entire source cluster; cmap coverage alone cannot attest a shaped run.
    pub(crate) fn fallback_candidates_for_cluster(&self, text: &str, weight: FontWeight, italic: bool) -> Vec<ResolvedFontFace> {
        let mut candidates: Vec<_> = self
            .faces()
            .into_iter()
            .filter(|face| text.chars().any(|ch| face.coverage_map.covers(ch)))
            .collect();
        candidates.sort_by(|a, b| {
            self.style_match_score(b, weight, italic)
                .cmp(&self.style_match_score(a, weight, italic))
                .then_with(|| a.font_id.cmp(&b.font_id))
        });
        candidates
    }

    /// Resolve a single FontFamily to a LoadedFontFace.
    fn resolve_family(&self, family: &FontFamily, weight: FontWeight, italic: bool) -> Option<ResolvedFontFace> {
        match family {
            FontFamily::Named(name) => self.find(name, weight, italic),
            FontFamily::Serif => self.find_generic_family("Serif", weight, italic),
            FontFamily::SansSerif => self.find_generic_family("SansSerif", weight, italic),
            FontFamily::Monospace => self.find_generic_family("Monospace", weight, italic),
            FontFamily::SystemUI => self.find_generic_family("SystemUI", weight, italic),
        }
    }

    /// Find a face matching a generic family classification.
    ///
    /// This searches for faces that have been tagged with generic family names
    /// or whose family names suggest the classification.
    fn find_generic_family(&self, generic: &str, weight: FontWeight, italic: bool) -> Option<ResolvedFontFace> {
        // First, try exact match on generic name
        if let Some(face) = self.find(generic, weight, italic) {
            return Some(face);
        }

        // Search for faces whose names suggest the generic category
        let candidates: Vec<_> = self
            .faces()
            .into_iter()
            .filter(|face| self.matches_generic_category(&face.family_name, generic))
            .collect();

        if candidates.is_empty() {
            return None;
        }

        // Find best style match
        let mut best: Option<(&ResolvedFontFace, i32)> = None;
        for face in &candidates {
            let score = self.style_match_score(face, weight, italic);
            if best.is_none() || score > best.as_ref().unwrap().1 {
                best = Some((face, score));
            }
        }

        best.map(|(face, _)| face.clone())
    }

    /// Check if a family name suggests a generic category.
    fn matches_generic_category(&self, family_name: &str, generic: &str) -> bool {
        let name_lower = family_name.to_lowercase();
        match generic {
            "Serif" => {
                name_lower.contains("serif") && !name_lower.contains("sans")
                    || name_lower.contains("times")
                    || name_lower.contains("georgia")
                    || name_lower.contains("palatino")
            }
            "SansSerif" => {
                name_lower.contains("sans")
                    || name_lower.contains("arial")
                    || name_lower.contains("helvetica")
                    || name_lower.contains("inter")
                    || name_lower.contains("roboto")
                    || name_lower.contains("noto sans")
            }
            "Monospace" => {
                name_lower.contains("mono")
                    || name_lower.contains("courier")
                    || name_lower.contains("consolas")
                    || name_lower.contains("menlo")
                    || name_lower.contains("code")
            }
            "SystemUI" => name_lower.contains("system") || name_lower.contains("segoe") || name_lower.contains("sf pro") || name_lower.contains("cantarell"),
            _ => false,
        }
    }

    /// Calculate a style match score for weight/italic matching.
    ///
    /// Higher score = better match.
    fn style_match_score(&self, face: &ResolvedFontFace, weight: FontWeight, italic: bool) -> i32 {
        let mut score = 0;

        // Italic match is worth more
        if face.italic == italic {
            score += 1000;
        }

        // Weight distance (closer = higher score)
        let weight_diff = (face.weight.to_value() as i32 - weight.to_value() as i32).abs();
        score += 900 - weight_diff; // Max 900 for exact match

        // Coverage bonus (more coverage = higher score)
        score += (face.coverage_map.coverage_count() / 100) as i32;

        score
    }

    /// Find the face with the best coverage as last resort.
    fn find_best_coverage_face(&self, weight: FontWeight, italic: bool) -> Option<ResolvedFontFace> {
        let mut best: Option<(ResolvedFontFace, i32)> = None;

        for face in self.faces() {
            let score = self.style_match_score(&face, weight, italic);
            if best.is_none() || score > best.as_ref().unwrap().1 {
                best = Some((face, score));
            }
        }

        best.map(|(face, _)| face)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn registered_textblock_fallback_ties_follow_stable_face_id() {
        let bytes = std::sync::Arc::new(std::fs::read("/System/Library/Fonts/Supplemental/Arial Unicode.ttf").unwrap());
        for names in [["Coverage A", "Coverage B"], ["Coverage B", "Coverage A"]] {
            let mut manager = FontManager::new();
            let a = manager.load_font_memory(bytes.clone(), Some(names[0].to_owned())).unwrap();
            let b = manager.load_font_memory(bytes.clone(), Some(names[1].to_owned())).unwrap();
            let expected = a.min(b);
            assert_eq!(
                FontResolver::new(&manager)
                    .find_fallback_for_char('\u{770b}', FontWeight::Regular, false)
                    .unwrap()
                    .font_id,
                expected
            );
            assert_eq!(
                FontResolver::with_catalog(&manager.face_catalog())
                    .find_fallback_for_char('\u{770b}', FontWeight::Regular, false)
                    .unwrap()
                    .font_id,
                expected
            );
        }
    }

    #[test]
    fn test_empty_font_manager_returns_none() {
        let manager = FontManager::new();
        let resolver = FontResolver::new(&manager);

        let stack = FontStack::single(FontFamily::named("Inter"));
        let result = resolver.resolve(&stack, FontWeight::Regular, false);
        assert!(result.is_none());
    }

    #[test]
    fn test_font_family_creation() {
        let named = FontFamily::named("Inter");
        assert_eq!(named, FontFamily::Named("Inter".to_string()));

        let sans = FontFamily::SansSerif;
        assert_eq!(sans, FontFamily::SansSerif);
    }

    #[test]
    fn test_font_stack_building() {
        let stack = FontStack::single(FontFamily::named("Inter"))
            .with_fallback(FontFamily::SansSerif)
            .with_fallback(FontFamily::SystemUI);

        assert_eq!(stack.0.len(), 3);
        assert_eq!(stack.0[0], FontFamily::Named("Inter".to_string()));
        assert_eq!(stack.0[1], FontFamily::SansSerif);
        assert_eq!(stack.0[2], FontFamily::SystemUI);
    }
}
