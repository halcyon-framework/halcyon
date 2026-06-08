use halcyon::core::theme::{DensityMode, SpacingSpec, Theme};

fn assert_spacing(
    spacing: SpacingSpec,
    xxs: f32,
    xs: f32,
    s: f32,
    m: f32,
    l: f32,
    xl: f32,
    x2l: f32,
) {
    assert_eq!(spacing.xxs, xxs);
    assert_eq!(spacing.xs, xs);
    assert_eq!(spacing.s, s);
    assert_eq!(spacing.m, m);
    assert_eq!(spacing.l, l);
    assert_eq!(spacing.xl, xl);
    assert_eq!(spacing.x2l, x2l);
}

#[test]
fn spacing_spec_resolves_density_tokens() {
    assert_spacing(
        SpacingSpec::for_density(DensityMode::Compact),
        2.0,
        4.0,
        6.0,
        7.0,
        9.0,
        11.0,
        16.0,
    );
    assert_spacing(
        SpacingSpec::for_density(DensityMode::Regular),
        2.0,
        4.0,
        6.0,
        8.0,
        10.0,
        12.0,
        16.0,
    );
    assert_spacing(
        SpacingSpec::for_density(DensityMode::Comfortable),
        2.0,
        5.0,
        8.0,
        10.0,
        13.0,
        16.0,
        16.0,
    );
}

#[test]
fn theme_constructors_apply_density_spacing() {
    assert_spacing(
        Theme::dark_with_density(DensityMode::Compact).spacing,
        2.0,
        4.0,
        6.0,
        7.0,
        9.0,
        11.0,
        16.0,
    );
    assert_spacing(
        Theme::light_with_density(DensityMode::Comfortable).spacing,
        2.0,
        5.0,
        8.0,
        10.0,
        13.0,
        16.0,
        16.0,
    );
}

#[test]
fn set_density_recomputes_spacing() {
    let mut theme = Theme::dark_with_density(DensityMode::Regular);

    theme.set_density(DensityMode::Comfortable);

    assert_eq!(theme.density, DensityMode::Comfortable);
    assert_spacing(theme.spacing, 2.0, 5.0, 8.0, 10.0, 13.0, 16.0, 16.0);
}
