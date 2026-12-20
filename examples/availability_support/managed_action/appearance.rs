//! Application-owned styles for the ordinary managed control, using HAL-425D.
use halcyon::core::{
    appearance::*,
    layout::Padding,
    math::RectF,
    paint::{Color, RoundedCorners},
    theme::Theme,
    widget::PaintContext,
};

pub const CONTROL_OWNER: ProductAppearanceOwner = ProductAppearanceOwner(42504);
pub const CONTROL_COMPONENT: ComponentAddress = ComponentAddress::Product {
    owner: CONTROL_OWNER,
    key:   1,
};
pub const CONTROL_MARK: VisualPart = VisualPart::Product {
    owner: CONTROL_OWNER,
    key:   1,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSkin {
    Solid,
    Outline,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlAppearanceError {
    Contract(AppearanceProblem),
    Preparation(ComponentStylePreparationFailure),
    WrongPart,
    ConfigurationMismatch,
    UnsupportedSurface,
}

/// One complete requested selection. The two repeated mark occurrences use the
/// same prepared part and derive their distinct facts from the operation owner.
#[derive(Debug, Clone, PartialEq)]
pub struct ManagedActionAppearance {
    pub body:  PreparedComponentStyle,
    pub marks: PreparedComponentStyle,
}

impl ManagedActionAppearance {
    pub fn try_new(body: PreparedComponentStyle, marks: PreparedComponentStyle) -> Result<Self, ControlAppearanceError> {
        let value = Self { body, marks };
        value.validate()?;
        Ok(value)
    }

    pub(super) fn validate(&self) -> Result<(), ControlAppearanceError> {
        if self.body.selector().address()
            != (AppearanceAddress {
                component: CONTROL_COMPONENT,
                part:      VisualPart::Body,
            })
            || self.marks.selector().address()
                != (AppearanceAddress {
                    component: CONTROL_COMPONENT,
                    part:      CONTROL_MARK,
                })
        {
            return Err(ControlAppearanceError::WrongPart);
        }
        if self.body.configuration() != self.marks.configuration() {
            return Err(ControlAppearanceError::ConfigurationMismatch);
        }
        self.body.validate_selection(None).map_err(ControlAppearanceError::Contract)?;
        self.marks
            .validate_selection(Some(ProductSelectionFact {
                owner:    CONTROL_OWNER,
                selected: false,
            }))
            .map_err(ControlAppearanceError::Contract)?;
        if self.body.paint_values().chain(self.marks.paint_values()).any(|paint| {
            !matches!(paint.surface, AppearanceSurface::Solid(_)) || paint.underlay.is_some_and(|surface| !matches!(surface, AppearanceSurface::Solid(_)))
        }) {
            return Err(ControlAppearanceError::UnsupportedSurface);
        }
        Ok(())
    }

    pub fn from_theme(theme: &Theme, skin: ControlSkin, padding: Padding, generation: u64) -> Result<Self, ControlAppearanceError> {
        let body = AppearanceSelector::new(
            AppearanceAddress {
                component: CONTROL_COMPONENT,
                part:      VisualPart::Body,
            },
            AppearanceVariant::Default,
            vec![],
        )
        .map_err(ControlAppearanceError::Contract)?;
        let mark = AppearanceSelector::new(
            AppearanceAddress {
                component: CONTROL_COMPONENT,
                part:      CONTROL_MARK,
            },
            AppearanceVariant::Default,
            vec![],
        )
        .map_err(ControlAppearanceError::Contract)?;
        let contract = ComponentAppearanceContract::new(
            CONTROL_COMPONENT,
            vec![
                ComponentAppearancePart {
                    part:            VisualPart::Body,
                    selectors:       vec![body.clone()],
                    selection_owner: None,
                },
                ComponentAppearancePart {
                    part:            CONTROL_MARK,
                    selectors:       vec![mark.clone()],
                    selection_owner: Some(CONTROL_OWNER),
                },
            ],
        )
        .map_err(ControlAppearanceError::Contract)?;
        let colors = &theme.colors;
        let (surface, content, radius) = match skin {
            ControlSkin::Solid => (colors.accents.primary, Color::WHITE, 2.0),
            ControlSkin::Outline => (colors.surfaces.content, colors.typography.primary, 11.0),
        };
        let paint = |surface, content| ComponentPaintValues {
            surface: AppearanceSurface::Solid(surface),
            radius,
            content_color: content,
            underlay: Some(AppearanceSurface::Solid(colors.surfaces.level2)),
            border: Some(AppearanceStroke {
                color: colors.borders.strong,
                width: 1.0,
            }),
            overlay: Some(AppearanceStroke {
                color: colors.accents.primary.with_alpha(0.35),
                width: 2.0,
            }),
        };
        let base = paint(surface, content);
        let disabled = paint(colors.surfaces.level2, colors.typography.muted);
        let body_values = ComponentAppearanceValues {
            metrics:  Some(ComponentAppearanceMetrics { padding }),
            resting:  Some(base.clone()),
            hovered:  Some(paint(surface.lerp(colors.accents.hover, 0.25), content)),
            pressed:  Some(paint(surface.lerp(colors.borders.strong, 0.35), content)),
            disabled: Some(disabled.clone()),
            selected: None,
            focus:    Some(AppearanceStroke {
                color: colors.borders.focus,
                width: 2.0,
            }),
        };
        let unselected = paint(surface, content);
        let mark_values = ComponentAppearanceValues {
            metrics:  Some(ComponentAppearanceMetrics { padding: Padding::all(2.0) }),
            resting:  Some(unselected.clone()),
            hovered:  Some(unselected.clone()),
            pressed:  Some(unselected),
            disabled: Some(disabled),
            selected: Some(paint(colors.accents.hover, Color::WHITE)),
            focus:    None,
        };
        let configuration = ComponentAppearanceConfiguration::new(
            AppearanceConfigurationId {
                owner: AppearanceConfigurationOwner::Product(CONTROL_OWNER),
                generation,
            },
            contract,
            vec![
                ComponentAppearanceDefinition {
                    selector: body.clone(),
                    values:   body_values,
                },
                ComponentAppearanceDefinition {
                    selector: mark.clone(),
                    values:   mark_values,
                },
            ],
            vec![],
        )
        .map_err(ControlAppearanceError::Contract)?;
        let mut prepared = configuration
            .prepare_styles(&[
                ComponentStyleRequest {
                    selector: body,
                    instance: ComponentInstanceAppearance::default(),
                    fallback: AppearanceFallbackPolicy::Reject,
                },
                ComponentStyleRequest {
                    selector: mark,
                    instance: ComponentInstanceAppearance::default(),
                    fallback: AppearanceFallbackPolicy::Reject,
                },
            ])
            .map_err(ControlAppearanceError::Preparation)?
            .into_iter();
        Self::try_new(prepared.next().expect("two prepared styles"), prepared.next().expect("two prepared styles"))
    }

    pub fn body(&self) -> &PreparedComponentStyle {
        &self.body
    }
    pub fn marks(&self) -> &PreparedComponentStyle {
        &self.marks
    }

    pub(super) fn resolve(
        &self,
        framework: FrameworkAppearanceFacts,
        facts: ComponentAppearanceFacts,
        selected: [bool; 2],
    ) -> Result<ManagedActionAppearanceSnapshot, UnresolvedAppearance> {
        let resolve = |style: &PreparedComponentStyle, selection| match style.resolve(ComponentAppearanceInput::new(framework, facts, selection)) {
            AppearanceValueResolution::Resolved(value) => Ok(value),
            AppearanceValueResolution::Unresolved(failure) => Err(failure),
        };
        Ok(ManagedActionAppearanceSnapshot {
            body:  resolve(&self.body, None)?,
            marks: [
                resolve(
                    &self.marks,
                    Some(ProductSelectionFact {
                        owner:    CONTROL_OWNER,
                        selected: selected[0],
                    }),
                )?,
                resolve(
                    &self.marks,
                    Some(ProductSelectionFact {
                        owner:    CONTROL_OWNER,
                        selected: selected[1],
                    }),
                )?,
            ],
        })
    }
}

/// Read-only inspection of the exact complete Update publication.
#[derive(Debug, Clone, PartialEq)]
pub struct ManagedActionAppearanceSnapshot {
    body:  ResolvedComponentAppearance,
    marks: [ResolvedComponentAppearance; 2],
}

impl ManagedActionAppearanceSnapshot {
    pub fn body(&self) -> &ResolvedComponentAppearance {
        &self.body
    }
    pub fn marks(&self) -> &[ResolvedComponentAppearance; 2] {
        &self.marks
    }
    pub(super) fn same_paint(&self, other: &Self) -> bool {
        std::iter::once(&self.body)
            .chain(&self.marks)
            .zip(std::iter::once(&other.body).chain(&other.marks))
            .all(|(a, b)| a.paint_values() == b.paint_values() && a.composition() == b.composition())
    }
}

pub(super) fn paint_layers(cx: &mut PaintContext, rect: RectF, resolved: &ResolvedComponentAppearance, side: ContentSide, body: bool) {
    let radius = resolved.radius().min(rect.width.max(0.0) * 0.5).min(rect.height.max(0.0) * 0.5);
    for layer in resolved.composition().iter().filter(|layer| layer.role.content_side() == side) {
        let z = match layer.role {
            AppearanceRole::Underlay => {
                if body {
                    0
                } else {
                    3
                }
            }
            AppearanceRole::Surface => {
                if body {
                    1
                } else {
                    4
                }
            }
            AppearanceRole::Border => {
                if body {
                    2
                } else {
                    5
                }
            }
            AppearanceRole::Overlay => {
                if body {
                    8
                } else {
                    7
                }
            }
            AppearanceRole::FocusCue => 9,
        };
        match &layer.primitive {
            AppearancePrimitive::Surface(AppearanceSurface::Solid(color)) => cx.scene.push_rounded_rect(rect, *color, RoundedCorners::uniform(radius), z, None),
            AppearancePrimitive::Stroke(stroke) => {
                cx.scene
                    .push_border_rounded_rect(rect, stroke.color, stroke.width, RoundedCorners::uniform(radius), z, None)
            }
            _ => unreachable!("solid profile is admitted before installation"),
        }
    }
}
