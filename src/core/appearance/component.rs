//! HAL-425D's ordinary discrete component/part profile over the common resolver.

use super::*;

/// One declared visual part. Its selectors have the same exact component/part
/// address. Repeated occurrences supply their own owner-derived selection facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentAppearancePart {
    pub part:            VisualPart,
    pub selectors:       Vec<AppearanceSelector>,
    pub selection_owner: Option<ProductAppearanceOwner>,
}

/// Immutable exact declaration for one application component and its used parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentAppearanceContract {
    component: ComponentAddress,
    parts:     Vec<ComponentAppearancePart>,
}

impl ComponentAppearanceContract {
    pub fn new(component: ComponentAddress, mut parts: Vec<ComponentAppearancePart>) -> Result<Self, AppearanceProblem> {
        if !matches!(component, ComponentAddress::Product { .. }) {
            return Err(AppearanceProblem::UnknownAddress);
        }
        let count: usize = parts.iter().map(|part| part.selectors.len()).sum();
        if parts.is_empty() || parts.len() > MAX_APPEARANCE_SELECTORS || count > MAX_APPEARANCE_SELECTORS {
            return Err(AppearanceProblem::DeclarationLimit);
        }
        parts.sort_by_key(|part| part.part);
        if parts.windows(2).any(|pair| pair[0].part == pair[1].part) {
            return Err(AppearanceProblem::DuplicatePart);
        }
        if !parts.iter().any(|part| part.part == VisualPart::Body) {
            return Err(AppearanceProblem::MissingBody);
        }
        for part in &mut parts {
            if part.selectors.is_empty() {
                return Err(AppearanceProblem::DeclarationLimit);
            }
            if part
                .selectors
                .iter()
                .any(|selector| selector.address() != (AppearanceAddress { component, part: part.part }))
            {
                return Err(AppearanceProblem::UnknownAddress);
            }
            part.selectors.sort();
            if part.selectors.windows(2).any(|pair| pair[0] == pair[1]) {
                return Err(AppearanceProblem::DuplicateSelector);
            }
        }
        Ok(Self { component, parts })
    }

    pub fn component(&self) -> ComponentAddress {
        self.component
    }
    pub fn parts(&self) -> &[ComponentAppearancePart] {
        &self.parts
    }

    fn rule(&self, selector: &AppearanceSelector) -> Result<PartRule, AppearanceProblem> {
        if selector.address().component != self.component {
            return Err(AppearanceProblem::UnknownAddress);
        }
        let part = self
            .parts
            .iter()
            .find(|part| part.part == selector.address().part)
            .ok_or(AppearanceProblem::UnknownAddress)?;
        if part.selectors.binary_search(selector).is_err() {
            return Err(AppearanceProblem::UndeclaredSelector);
        }
        Ok(PartRule {
            selection_owner: part.selection_owner,
            profile:         if part.part == VisualPart::Body { PartProfile::ComponentBody } else { PartProfile::Decorative },
        })
    }
}

pub type ComponentAppearanceDefinition = ButtonAppearanceDefinition;
pub type ComponentAppearanceFallback = ButtonAppearanceFallback;

/// Owned immutable appearance definitions, with no global registration or runtime.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentAppearanceConfiguration {
    id:          AppearanceConfigurationId,
    contract:    ComponentAppearanceContract,
    definitions: Vec<ComponentAppearanceDefinition>,
    fallbacks:   Vec<ComponentAppearanceFallback>,
}

/// Complete preinteraction selection for one used part. Metrics are independent
/// of framework focus and local interaction facts.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentStyleRequest {
    pub selector: AppearanceSelector,
    pub instance: ComponentInstanceAppearance,
    pub fallback: AppearanceFallbackPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ComponentStylePreparationFailure {
    DeclarationLimit,
    Unresolved {
        request_index: usize,
        failure:       UnresolvedComponentStyle,
    },
}

impl ComponentAppearanceConfiguration {
    pub fn new(
        id: AppearanceConfigurationId,
        contract: ComponentAppearanceContract,
        definitions: Vec<ComponentAppearanceDefinition>,
        fallbacks: Vec<ComponentAppearanceFallback>,
    ) -> Result<Self, AppearanceProblem> {
        let (definitions, fallbacks) = freeze_definitions(definitions, fallbacks, |selector| contract.rule(selector).map(|_| ()))?;
        Ok(Self {
            id,
            contract,
            definitions,
            fallbacks,
        })
    }

    pub fn id(&self) -> AppearanceConfigurationId {
        self.id
    }
    pub fn contract(&self) -> &ComponentAppearanceContract {
        &self.contract
    }

    pub fn prepare_style(&self, selector: AppearanceSelector, fallback: AppearanceFallbackPolicy) -> Result<PreparedComponentStyle, UnresolvedComponentStyle> {
        self.prepare_style_with_instance(selector, ComponentInstanceAppearance::default(), fallback)
    }

    pub fn prepare_style_with_instance(
        &self,
        selector: AppearanceSelector,
        instance: ComponentInstanceAppearance,
        fallback: AppearanceFallbackPolicy,
    ) -> Result<PreparedComponentStyle, UnresolvedComponentStyle> {
        let rule = self.contract.rule(&selector).map_err(|problem| UnresolvedComponentStyle {
            problem,
            primary_problem: None,
        })?;
        let prepared = prepare_style_values(self.id, rule, &self.definitions, &self.fallbacks, selector, instance, fallback)?;
        Ok(PreparedComponentStyle { prepared })
    }

    /// Validate the complete bounded used set before returning any styles.
    /// No framework fact or fabricated interaction snapshot is needed here.
    pub fn prepare_styles(&self, requests: &[ComponentStyleRequest]) -> Result<Vec<PreparedComponentStyle>, ComponentStylePreparationFailure> {
        if !valid_preparation_count(requests.len()) {
            return Err(ComponentStylePreparationFailure::DeclarationLimit);
        }
        requests
            .iter()
            .enumerate()
            .map(|(request_index, request)| {
                self.prepare_style_with_instance(request.selector.clone(), request.instance, request.fallback)
                    .map_err(|failure| ComponentStylePreparationFailure::Unresolved { request_index, failure })
            })
            .collect()
    }

    pub fn resolve(&self, request: &AppearanceRequest) -> AppearanceValueResolution {
        let resolve = || {
            if request.configuration != self.id {
                return Err(UnresolvedComponentStyle {
                    problem:         AppearanceProblem::ConfigurationMismatch,
                    primary_problem: None,
                });
            }
            let rule = self.contract.rule(&request.selector).map_err(|problem| UnresolvedComponentStyle {
                problem,
                primary_problem: None,
            })?;
            rule.validate_input(request.input).map_err(|problem| UnresolvedComponentStyle {
                problem,
                primary_problem: None,
            })?;
            self.prepare_style_with_instance(request.selector.clone(), request.instance, request.fallback)
        };
        match resolve() {
            Ok(style) => style.resolve(request.input),
            Err(failure) => AppearanceValueResolution::Unresolved(UnresolvedAppearance {
                request:         request.clone(),
                problem:         failure.problem,
                primary_problem: failure.primary_problem,
            }),
        }
    }
}

/// A custom prepared style is intentionally distinct from PreparedButtonStyle.
/// Preparation is semantic validation. The consuming component must admit the
/// finite paint profile and resources before installing its complete selection.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedComponentStyle {
    prepared: PreparedStyle,
}

impl PreparedComponentStyle {
    pub fn selector(&self) -> &AppearanceSelector {
        &self.prepared.selector
    }
    pub fn configuration(&self) -> AppearanceConfigurationId {
        self.prepared.configuration
    }
    pub fn metrics(&self) -> ComponentAppearanceMetrics {
        self.prepared.metrics
    }
    pub fn coverage(&self) -> AppearanceCoverage {
        self.prepared.coverage
    }
    pub fn validate_selection(&self, selection: Option<ProductSelectionFact>) -> Result<(), AppearanceProblem> {
        validate_selection(self.prepared.rule.selection_owner, selection)
    }
    pub fn paint_values(&self) -> impl Iterator<Item = ComponentPaintValues> + '_ {
        self.prepared.paint_values()
    }
    pub fn resolve(&self, input: ComponentAppearanceInput) -> AppearanceValueResolution {
        self.prepared.resolve(input)
    }
}
