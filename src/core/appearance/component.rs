//! HAL-425D's ordinary discrete component/part profile over the common resolver.

use super::*;

/// One declared visual part. Its selectors have the same exact component/part
/// address. Repeated occurrences supply their own owner-derived selection facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentAppearancePart {
    /// Identity of this part within the declared component.
    pub part: VisualPart,

    /// Exact selectors for this part's address, stored in sorted order by the contract.
    pub selectors: Vec<AppearanceSelector>,

    /// Product owner whose selection fact is required for each occurrence, if declared.
    pub selection_owner: Option<ProductAppearanceOwner>,
}

/// Immutable exact declaration for one application component and its used parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentAppearanceContract {
    component: ComponentAddress,
    parts:     Vec<ComponentAppearancePart>,
}

impl ComponentAppearanceContract {
    /// Bind a product component to a bounded set of exact part declarations.
    ///
    /// The set must include exactly one body. [`MAX_APPEARANCE_SELECTORS`] caps
    /// both the number of parts and the total number of selectors across them.
    /// Each part needs at least one selector with its exact component and part address.
    ///
    /// # Errors
    ///
    /// Returns an [`AppearanceProblem`] for an invalid address or count, duplicate
    /// part or selector, or missing body.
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

    /// Return the declared product component address.
    pub fn component(&self) -> ComponentAddress {
        self.component
    }

    /// Borrow the declarations sorted by part, with each part's selectors sorted.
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

/// Common definition values for one exact component part selector.
pub type ComponentAppearanceDefinition = ButtonAppearanceDefinition;

/// Common fallback values for one exact part selector and approved fallback ID.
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
    /// Exact selector for the used component part.
    pub selector: AppearanceSelector,

    /// Optional per-instance padding input for the used part.
    pub instance: ComponentInstanceAppearance,

    /// Whether an exact named fallback may supply the style.
    pub fallback: AppearanceFallbackPolicy,
}

/// Why a batch of component styles returned no prepared styles.
#[derive(Debug, Clone, PartialEq)]
pub enum ComponentStylePreparationFailure {
    /// The request list was empty or exceeded [`MAX_PREPARED_APPEARANCE_REQUESTS`].
    DeclarationLimit,

    /// An exact style request could not be prepared.
    Unresolved {
        /// Zero-based index of the first unsuccessful request.
        request_index: usize,

        /// The preparation problem and any primary failure that led to fallback.
        failure: UnresolvedComponentStyle,
    },
}

impl ComponentAppearanceConfiguration {
    /// Store the supplied identity, contract and sorted value declarations.
    ///
    /// This checks the declaration set. Style preparation checks that a used
    /// definition or approved fallback supplies valid, complete values.
    ///
    /// # Errors
    ///
    /// Returns an [`AppearanceProblem`] for an out-of-contract selector,
    /// an oversized declaration set or a duplicate definition or fallback.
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

    /// Return the identity and generation supplied at construction.
    pub fn id(&self) -> AppearanceConfigurationId {
        self.id
    }

    /// Borrow the declarations used to qualify requests.
    pub fn contract(&self) -> &ComponentAppearanceContract {
        &self.contract
    }

    /// Prepare one declared part with the default instance inputs.
    ///
    /// Returns an [`UnresolvedComponentStyle`] if the request cannot be prepared.
    pub fn prepare_style(&self, selector: AppearanceSelector, fallback: AppearanceFallbackPolicy) -> Result<PreparedComponentStyle, UnresolvedComponentStyle> {
        self.prepare_style_with_instance(selector, ComponentInstanceAppearance::default(), fallback)
    }

    /// Prepare one declared part and apply any valid explicit instance padding.
    ///
    /// Preparation needs neither a focus snapshot nor current interaction facts.
    /// An optional fallback must match the selector and the approved ID.
    ///
    /// # Errors
    ///
    /// Returns an [`UnresolvedComponentStyle`] for a mismatched selector, invalid
    /// instance padding, or missing or invalid values without a usable fallback.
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

    /// Prepare the supplied used styles in request order, with no framework facts.
    ///
    /// # Errors
    ///
    /// An empty or oversized batch fails before preparation. Otherwise the first
    /// failed request is reported by its zero-based index, with no partial result.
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

    /// Resolve one request to read-only values or an unresolved result.
    ///
    /// Configuration identity, the exact selector and the part's input facts are
    /// checked before style preparation or fallback. Both outcomes retain the request.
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

/// Prepared semantic values for one application component part.
///
/// The consuming component must admit the finite paint profile and resources
/// before installing the style. Ordinary Buttons use [`PreparedButtonStyle`].
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedComponentStyle {
    prepared: PreparedStyle,
}

impl PreparedComponentStyle {
    /// Borrow the exact selector this style was prepared for.
    pub fn selector(&self) -> &AppearanceSelector {
        &self.prepared.selector
    }

    /// Return the identity of the configuration that prepared the style.
    pub fn configuration(&self) -> AppearanceConfigurationId {
        self.prepared.configuration
    }

    /// Return the prepared metrics, including any admitted instance padding.
    pub fn metrics(&self) -> ComponentAppearanceMetrics {
        self.prepared.metrics
    }

    /// Return whether the primary definition or an approved fallback supplied the values.
    pub fn coverage(&self) -> AppearanceCoverage {
        self.prepared.coverage
    }

    /// Check that the supplied selection fact agrees with the declared part owner.
    ///
    /// Returns an [`AppearanceProblem`] for unexpected, missing or wrong-owner facts.
    pub fn validate_selection(&self, selection: Option<ProductSelectionFact>) -> Result<(), AppearanceProblem> {
        validate_selection(self.prepared.rule.selection_owner, selection)
    }

    /// Iterate over owned copies of every declared paint case, including inactive cases.
    pub fn paint_values(&self) -> impl Iterator<Item = ComponentPaintValues> + '_ {
        self.prepared.paint_values()
    }

    /// Apply current input facts to this style and return the semantic appearance outcome.
    ///
    /// The part's selection and input checks still apply. The result retains the
    /// request, and resolved values await capability admission.
    pub fn resolve(&self, input: ComponentAppearanceInput) -> AppearanceValueResolution {
        self.prepared.resolve(input)
    }
}
