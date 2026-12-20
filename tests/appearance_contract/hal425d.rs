use super::*;

const COMPONENT: ComponentAddress = ComponentAddress::Product { owner: PRODUCT, key: 12 };
const PART: VisualPart = VisualPart::Product { owner: PRODUCT, key: 8 };

fn selectors() -> (AppearanceSelector, AppearanceSelector) {
    let selector = |part| AppearanceSelector::new(AppearanceAddress { component: COMPONENT, part }, AppearanceVariant::Default, vec![]).unwrap();
    (selector(VisualPart::Body), selector(PART))
}

fn contract() -> ComponentAppearanceContract {
    let (body, mark) = selectors();
    ComponentAppearanceContract::new(
        COMPONENT,
        vec![
            ComponentAppearancePart {
                part:            VisualPart::Body,
                selectors:       vec![body],
                selection_owner: None,
            },
            ComponentAppearancePart {
                part:            PART,
                selectors:       vec![mark],
                selection_owner: Some(PRODUCT),
            },
        ],
    )
    .unwrap()
}

fn values() -> (ComponentAppearanceValues, ComponentAppearanceValues) {
    let body = Theme::light().button_appearance_values(&ButtonAppearanceContract::standard());
    let mut part = body.clone();
    part.focus = None;
    part.selected = part.pressed.clone();
    (body, part)
}

fn config() -> ComponentAppearanceConfiguration {
    let (body, mark) = selectors();
    let (body_values, mark_values) = values();
    ComponentAppearanceConfiguration::new(
        CONFIGURATION,
        contract(),
        vec![
            ComponentAppearanceDefinition {
                selector: body,
                values:   body_values,
            },
            ComponentAppearanceDefinition {
                selector: mark,
                values:   mark_values,
            },
        ],
        vec![],
    )
    .unwrap()
}

fn input(selected: Option<bool>) -> ComponentAppearanceInput {
    ComponentAppearanceInput::new(
        resolution_input(true).framework(),
        ComponentAppearanceFacts::default(),
        selected.map(|selected| ProductSelectionFact { owner: PRODUCT, selected }),
    )
}

fn resolved_part(style: &PreparedComponentStyle, input: ComponentAppearanceInput) -> ResolvedComponentAppearance {
    match style.resolve(input) {
        AppearanceValueResolution::Resolved(value) => value,
        outcome => panic!("expected a complete part {outcome:?}"),
    }
}

#[test]
fn hal425d_exact_component_declarations_and_button_boundary() {
    let (body, mark) = selectors();
    assert_eq!(ButtonAppearanceContract::new(vec![body.clone()], None), Err(AppearanceProblem::UnknownAddress));
    assert_eq!(ComponentAppearanceContract::new(ComponentAddress::Button, contract().parts().to_vec()), Err(AppearanceProblem::UnknownAddress));
    let mut duplicate = contract().parts().to_vec();
    duplicate.push(duplicate[0].clone());
    assert_eq!(ComponentAppearanceContract::new(COMPONENT, duplicate), Err(AppearanceProblem::DuplicatePart));
    assert_eq!(ComponentAppearanceContract::new(COMPONENT, vec![contract().parts()[1].clone()]), Err(AppearanceProblem::MissingBody));
    let mut wrong = contract().parts().to_vec();
    wrong[0].selectors = vec![AppearanceSelector::button()];
    assert_eq!(ComponentAppearanceContract::new(COMPONENT, wrong), Err(AppearanceProblem::UnknownAddress));
    let mut duplicate = contract().parts().to_vec();
    duplicate[0].selectors.push(body.clone());
    assert_eq!(ComponentAppearanceContract::new(COMPONENT, duplicate), Err(AppearanceProblem::DuplicateSelector));

    let configuration = config();
    for selector in [
        AppearanceSelector::button(),
        AppearanceSelector::new(
            AppearanceAddress {
                component: COMPONENT,
                part:      VisualPart::Product { owner: PRODUCT, key: 999 },
            },
            AppearanceVariant::Default,
            vec![],
        )
        .unwrap(),
    ] {
        assert_eq!(configuration.prepare_style(selector, AppearanceFallbackPolicy::Reject).unwrap_err().problem, AppearanceProblem::UnknownAddress);
    }
    let undeclared = AppearanceSelector::new(body.address(), AppearanceVariant::Product { owner: PRODUCT, key: 4 }, vec![]).unwrap();
    assert_eq!(
        configuration
            .prepare_style(undeclared, AppearanceFallbackPolicy::Approve(FALLBACK))
            .unwrap_err()
            .problem,
        AppearanceProblem::UndeclaredSelector
    );
    let many = vec![
        AppearanceQualifier {
            owner: PRODUCT,
            key:   1,
            value: QualifierValue::Flag(true),
        };
        MAX_APPEARANCE_QUALIFIERS + 1
    ];
    assert_eq!(AppearanceSelector::new(mark.address(), AppearanceVariant::Default, many), Err(AppearanceProblem::DeclarationLimit));
    let mut excessive = contract().parts().to_vec();
    excessive[0].selectors = (0..MAX_APPEARANCE_SELECTORS)
        .map(|key| {
            AppearanceSelector::new(
                body.address(),
                AppearanceVariant::Product {
                    owner: PRODUCT,
                    key:   key as u32,
                },
                vec![],
            )
            .unwrap()
        })
        .collect();
    assert_eq!(ComponentAppearanceContract::new(COMPONENT, excessive), Err(AppearanceProblem::DeclarationLimit));
}

#[test]
fn hal425d_repeated_part_facts_and_single_body_focus() {
    let configuration = config();
    let (body, mark) = selectors();
    let body = configuration.prepare_style(body, AppearanceFallbackPolicy::Reject).unwrap();
    let mark = configuration.prepare_style(mark, AppearanceFallbackPolicy::Reject).unwrap();
    let body_value = resolved_part(&body, input(None));
    assert_eq!(body_value.request().selector.address().component, COMPONENT);
    assert_eq!(body_value.composition().iter().filter(|layer| layer.role == AppearanceRole::FocusCue).count(), 1);
    let off = resolved_part(&mark, input(Some(false)));
    let on = resolved_part(&mark, input(Some(true)));
    assert_eq!(off.paint_case(), ComponentPaintCase::Resting);
    assert_eq!(on.paint_case(), ComponentPaintCase::Selected);
    for value in [&off, &on] {
        assert!(value.request().input.framework().focused());
        assert!(!value.composition().iter().any(|layer| layer.role == AppearanceRole::FocusCue));
        assert_eq!(value.admission(), AppearanceAdmission::PendingCapabilityAdmission);
    }
    let facts = ComponentAppearanceFacts {
        enabled: false,
        pressed: true,
        hovered: true,
    };
    let disabled = resolved_part(
        &mark,
        ComponentAppearanceInput::new(
            input(None).framework(),
            facts,
            Some(ProductSelectionFact {
                owner:    PRODUCT,
                selected: true,
            }),
        ),
    );
    assert_eq!(disabled.paint_case(), ComponentPaintCase::Disabled);
    assert!(disabled.request().input.component().hovered && disabled.request().input.component().pressed);
    assert_eq!(disabled.request().input.selection().unwrap().selected, true);
    for (selection, expected) in [
        (None, AppearanceProblem::MissingSelectionFact),
        (
            Some(ProductSelectionFact {
                owner:    ProductAppearanceOwner(100),
                selected: true,
            }),
            AppearanceProblem::WrongSelectionOwner,
        ),
    ] {
        let AppearanceValueResolution::Unresolved(failure) = mark.resolve(ComponentAppearanceInput::new(input(None).framework(), facts, selection)) else {
            panic!("invalid selection accepted")
        };
        assert_eq!(failure.problem, expected);
    }
    let captured = FrameworkAppearanceFacts::for_test(WindowId(3), InteractionDomainId(4), Some(FocusDomainId(5)), true, true, false, false);
    let AppearanceValueResolution::Unresolved(failure) = body.resolve(ComponentAppearanceInput::new(captured, ComponentAppearanceFacts::default(), None))
    else {
        panic!("Capture accepted")
    };
    assert_eq!(failure.problem, AppearanceProblem::ComponentCannotCaptureKeyboard);
}

#[test]
fn hal425d_atomic_preinteraction_preparation_and_fallback_inspection() {
    let (body, mark) = selectors();
    let (body_values, mark_values) = values();
    let incomplete = ComponentAppearanceConfiguration::new(
        CONFIGURATION,
        contract(),
        vec![ComponentAppearanceDefinition {
            selector: body.clone(),
            values:   body_values.clone(),
        }],
        vec![],
    )
    .unwrap();
    let requests = [body.clone(), mark.clone()].map(|selector| ComponentStyleRequest {
        selector,
        instance: ComponentInstanceAppearance::default(),
        fallback: AppearanceFallbackPolicy::Reject,
    });
    assert!(matches!(
        incomplete.prepare_styles(&requests),
        Err(ComponentStylePreparationFailure::Unresolved {
            request_index: 1,
            failure:       UnresolvedComponentStyle {
                problem: AppearanceProblem::Missing(MissingAppearanceValue::Definition),
                ..
            },
        })
    ));
    let fallback = ComponentAppearanceConfiguration::new(
        CONFIGURATION,
        contract(),
        vec![ComponentAppearanceDefinition {
            selector: body,
            values:   body_values,
        }],
        vec![ComponentAppearanceFallback {
            id:       FALLBACK,
            selector: mark.clone(),
            values:   mark_values.clone(),
        }],
    )
    .unwrap();
    let mut approved = requests.clone();
    approved[1].fallback = AppearanceFallbackPolicy::Approve(FALLBACK);
    let prepared = fallback.prepare_styles(&approved).unwrap();
    assert_eq!(prepared.len(), 2);
    assert_eq!(
        prepared[1].coverage(),
        AppearanceCoverage::Fallback {
            id:              FALLBACK,
            primary_problem: AppearanceProblem::Missing(MissingAppearanceValue::Definition),
        }
    );
    let value = resolved_part(&prepared[1], input(Some(true)));
    assert_eq!(value.request().configuration, CONFIGURATION);
    assert_eq!(value.request().selector, mark);
    assert_eq!(value.coverage(), prepared[1].coverage());
    assert!(matches!(
        prepared[1].resolve(input(None)),
        AppearanceValueResolution::Unresolved(UnresolvedAppearance {
            problem: AppearanceProblem::MissingSelectionFact,
            ..
        })
    ));
    let mut forbidden = mark_values;
    forbidden.focus = Some(AppearanceStroke {
        color: Color::WHITE,
        width: 1.0,
    });
    let invalid = ComponentAppearanceConfiguration::new(
        CONFIGURATION,
        contract(),
        vec![ComponentAppearanceDefinition {
            selector: selectors().1,
            values:   forbidden,
        }],
        vec![ComponentAppearanceFallback {
            id:       FALLBACK,
            selector: selectors().1,
            values:   values().1,
        }],
    )
    .unwrap();
    assert_eq!(
        invalid
            .prepare_style(selectors().1, AppearanceFallbackPolicy::Approve(FALLBACK))
            .unwrap_err()
            .problem,
        AppearanceProblem::DecorativeFocusCue
    );
}

#[test]
fn hal425d_configuration_scope_duplicates_and_instance_precedence() {
    let (body, _) = selectors();
    let configuration = config();
    let explicit = Padding::all(19.0);
    let style = configuration
        .prepare_style_with_instance(body.clone(), ComponentInstanceAppearance { padding: Some(explicit) }, AppearanceFallbackPolicy::Reject)
        .unwrap();
    assert_eq!(style.metrics().padding, explicit);
    let mut request = resolved_part(&style, input(None)).request().clone();
    request.configuration.generation += 1;
    assert!(matches!(
        configuration.resolve(&request),
        AppearanceValueResolution::Unresolved(UnresolvedAppearance {
            problem: AppearanceProblem::ConfigurationMismatch,
            ..
        })
    ));
    let definition = ComponentAppearanceDefinition {
        selector: body.clone(),
        values:   values().0,
    };
    assert_eq!(
        ComponentAppearanceConfiguration::new(CONFIGURATION, contract(), vec![definition.clone(), definition.clone()], vec![]).unwrap_err(),
        AppearanceProblem::DuplicateSelector
    );
    let fallback = ComponentAppearanceFallback {
        id:       FALLBACK,
        selector: body,
        values:   values().0,
    };
    assert_eq!(
        ComponentAppearanceConfiguration::new(CONFIGURATION, contract(), vec![definition], vec![fallback.clone(), fallback]).unwrap_err(),
        AppearanceProblem::DuplicateFallback
    );
}
