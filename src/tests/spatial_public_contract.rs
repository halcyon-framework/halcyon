use std::fs;
use std::path::Path;

const SPATIAL_SOURCE_FILE: &str = "src/model/spatial/mod.rs";
const DOMAIN_NOUNS: &[&str] = &[
    "Candle", "Canvas", "Chart", "Graph", "Interval", "Node", "Plot", "Port", "Price", "Probe",
    "Series", "Temporal", "Timeline", "Wire",
];

#[test]
fn spatial_public_names_remain_domain_neutral() {
    let path = Path::new(SPATIAL_SOURCE_FILE);
    assert!(
        path.exists(),
        "SPEC-HAL-343: spatial source file not found: {}",
        SPATIAL_SOURCE_FILE
    );
    let content = fs::read_to_string(path).unwrap_or_else(|err| {
        panic!(
            "SPEC-HAL-343: failed to read {}: {}",
            SPATIAL_SOURCE_FILE, err
        )
    });

    let mut violations = Vec::new();
    let mut enum_depth = 0usize;
    let mut current_enum: Option<String> = None;

    for (line_index, line) in content.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("").trim();
        if code.is_empty() || code.starts_with("#[") {
            continue;
        }

        if let Some(enum_name) = &current_enum {
            if enum_depth == 1 {
                if let Some(variant) = upper_camel_token(code) {
                    if let Some(noun) = domain_noun_in(variant) {
                        violations.push(format!(
                            "{}:{}: {}::{} contains domain noun '{}'",
                            SPATIAL_SOURCE_FILE,
                            line_index + 1,
                            enum_name,
                            variant,
                            noun
                        ));
                    }
                }
            }
            enum_depth = enum_depth_after(enum_depth, code);
            if enum_depth == 0 {
                current_enum = None;
            }
            continue;
        }

        if let Some(name) = public_spatial_type_name(code) {
            if let Some(noun) = domain_noun_in(name) {
                violations.push(format!(
                    "{}:{}: public {} contains domain noun '{}'",
                    SPATIAL_SOURCE_FILE,
                    line_index + 1,
                    name,
                    noun
                ));
            }
            if code.starts_with("pub enum ") {
                enum_depth = enum_depth_after(0, code);
                current_enum = (enum_depth > 0).then(|| name.to_string());
            }
        }
    }

    assert!(
        violations.is_empty(),
        "SPEC-HAL-343 violation: public Spatial* names must stay domain-neutral\n{}",
        violations.join("\n")
    );
}

fn public_spatial_type_name(code: &str) -> Option<&str> {
    ["pub struct ", "pub enum ", "pub trait "]
        .iter()
        .find_map(|prefix| code.strip_prefix(prefix))
        .and_then(|rest| {
            rest.split(|ch: char| ch == '<' || ch == '{' || ch.is_whitespace())
                .next()
        })
        .filter(|name| name.starts_with("Spatial"))
}

fn upper_camel_token(code: &str) -> Option<&str> {
    let first = code.chars().next()?;
    if !first.is_ascii_uppercase() {
        return None;
    }
    code.split(|ch: char| ch == '(' || ch == '{' || ch == ',' || ch.is_whitespace())
        .next()
        .filter(|token| !token.is_empty())
}

fn domain_noun_in(name: &str) -> Option<&'static str> {
    DOMAIN_NOUNS
        .iter()
        .copied()
        .find(|noun| name.contains(noun))
}

fn enum_depth_after(depth: usize, code: &str) -> usize {
    let opens = code.bytes().filter(|byte| *byte == b'{').count();
    let closes = code.bytes().filter(|byte| *byte == b'}').count();
    depth.saturating_add(opens).saturating_sub(closes)
}
