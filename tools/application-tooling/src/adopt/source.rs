use crate::{CreateError as Error, ErrorKind as Kind, Result};
use ra_ap_syntax::{
    AstNode, Edition, SourceFile, SyntaxKind,
    ast::{self, HasAttrs, HasName},
};

const MODULE: &str = "// halcyon:desktop-module";
const LAUNCH: &str = "// halcyon:desktop-launch";
const ITEM: &str = "mod halcyon_ui;";
const CALL: &str = "crate::halcyon_ui::run();";

fn refused(message: impl Into<String>) -> Error {
    Error::new(Kind::Source, None, message)
}
fn code(node: &ra_ap_syntax::SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !matches!(t.kind(), SyntaxKind::WHITESPACE | SyntaxKind::COMMENT))
        .map(|t| t.text().to_owned())
        .collect()
}
fn edition(value: &str) -> Result<Edition> {
    match value {
        "2015" => Ok(Edition::Edition2015),
        "2018" => Ok(Edition::Edition2018),
        "2021" => Ok(Edition::Edition2021),
        "2024" => Ok(Edition::Edition2024),
        _ => Err(refused("unrecognized Cargo target edition")),
    }
}
struct Marker {
    end:    usize,
    indent: String,
    eol:    &'static str,
}
fn marker(text: &str, file: &SourceFile, expected: &str) -> Result<Marker> {
    let tokens: Vec<_> = file
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == SyntaxKind::COMMENT && t.text().strip_suffix('\r').unwrap_or(t.text()) == expected)
        .collect();
    if tokens.len() != 1 {
        return Err(refused(format!("expected exactly one line-comment token {expected}")));
    }
    let token = &tokens[0];
    let start = usize::from(token.text_range().start());
    let end = usize::from(token.text_range().end()) - usize::from(token.text().ends_with('\r'));
    let line = text[..start].rfind('\n').map_or(0, |p| p + 1);
    let indent = &text[line..start];
    if !indent.bytes().all(|b| b == b' ' || b == b'\t') {
        return Err(refused("anchor is not on its own line"));
    }
    let (end, eol) = if text[end..].starts_with("\r\n") {
        (end + 2, "\r\n")
    } else if text[end..].starts_with('\n') {
        (end + 1, "\n")
    } else {
        return Err(refused("anchor must end with an ordinary line ending"));
    };
    Ok(Marker {
        end,
        indent: indent.into(),
        eol,
    })
}

fn verify(text: &str, edition: Edition) -> Result<()> {
    let parse = SourceFile::parse(text, edition);
    if !parse.errors().is_empty() {
        return Err(refused(format!("Rust syntax refused: {:?}", parse.errors())));
    }
    let file = parse.tree();
    let modules: Vec<_> = file
        .syntax()
        .descendants()
        .filter_map(ast::Module::cast)
        .filter(|m| m.name().is_some_and(|n| n.text() == "halcyon_ui"))
        .collect();
    if modules.len() != 1 {
        return Err(refused("conflicting or missing halcyon_ui module"));
    }
    let module = &modules[0];
    if module.syntax().parent().as_ref() != Some(file.syntax())
        || module.attrs().next().is_some()
        || module.semicolon_token().is_none()
        || code(module.syntax()) != "modhalcyon_ui;"
    {
        return Err(refused("module anchor must install an unattributed crate-root module item"));
    }
    for use_ in file.syntax().descendants().filter_map(ast::Use::cast) {
        if use_.syntax().parent().as_ref() == Some(file.syntax())
            && use_
                .syntax()
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .any(|t| t.text() == "halcyon_ui")
        {
            return Err(refused("existing root import conflicts with halcyon_ui"));
        }
    }
    for imported in file.syntax().children().filter_map(ast::ExternCrate::cast) {
        if imported
            .syntax()
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .any(|t| t.text() == "halcyon_ui")
        {
            return Err(refused("existing extern crate binding conflicts with halcyon_ui"));
        }
    }
    let calls: Vec<_> = file
        .syntax()
        .descendants()
        .filter_map(ast::CallExpr::cast)
        .filter(|c| code(c.syntax()) == "crate::halcyon_ui::run()")
        .collect();
    if calls.len() != 1 {
        return Err(refused("launch binding must be a single exact ordinary call"));
    }
    let call = &calls[0];
    let statement = call
        .syntax()
        .parent()
        .and_then(ast::ExprStmt::cast)
        .ok_or_else(|| refused("launch anchor is not a statement boundary"))?;
    if code(statement.syntax()) != CALL {
        return Err(refused("launch call is captured by attributes or expression syntax"));
    }
    let block = statement
        .syntax()
        .parent()
        .and_then(|n| n.parent())
        .and_then(ast::BlockExpr::cast)
        .ok_or_else(|| refused("launch requires an ordinary branch body"))?;
    if block.syntax().parent().and_then(ast::IfExpr::cast).is_none() {
        return Err(refused("launch anchor must be directly inside an owner-declared if/else branch"));
    }
    let mut found = false;
    for ancestor in call.syntax().ancestors() {
        if let Some(b) = ast::BlockExpr::cast(ancestor.clone()) {
            if b.async_token().is_some() || b.attrs().next().is_some() {
                return Err(refused("async or attributed launch boundary"));
            }
        }
        if ast::ClosureExpr::can_cast(ancestor.kind()) || ast::MacroCall::can_cast(ancestor.kind()) {
            return Err(refused("launch crosses a closure or macro boundary"));
        }
        if let Some(f) = ast::Fn::cast(ancestor) {
            if f.name().is_none_or(|n| n.text() != "main")
                || f.async_token().is_some()
                || f.attrs().next().is_some()
                || f.syntax().parent().as_ref() != Some(file.syntax())
            {
                return Err(refused("launch must belong to the existing synchronous root fn main"));
            }
            found = true;
            break;
        }
    }
    if !found {
        return Err(refused("launch is outside fn main"));
    }
    Ok(())
}

pub(super) fn bind(text: &str, target_edition: &str) -> Result<(String, bool)> {
    let edition = edition(target_edition)?;
    let parse = SourceFile::parse(text, edition);
    if !parse.errors().is_empty() {
        return Err(refused("selected crate root does not parse"));
    }
    let file = parse.tree();
    let module = marker(text, &file, MODULE)?;
    let launch = marker(text, &file, LAUNCH)?;
    let module_line = format!("{}{}{}", module.indent, ITEM, module.eol);
    let launch_line = format!("{}{}{}", launch.indent, CALL, launch.eol);
    let has_module = text[module.end..].starts_with(&module_line);
    let has_launch = text[launch.end..].starts_with(&launch_line);
    if has_module || has_launch {
        if !has_module || !has_launch {
            return Err(refused("partial attachment; neither missing binding is repaired implicitly"));
        }
        verify(text, edition)?;
        return Ok((text.into(), true));
    }
    if file
        .syntax()
        .descendants()
        .filter_map(ast::Module::cast)
        .any(|m| m.name().is_some_and(|n| n.text() == "halcyon_ui"))
    {
        return Err(refused("existing halcyon_ui module is not the bound attachment"));
    }
    let mut insertions = vec![(module.end, module_line), (launch.end, launch_line)];
    insertions.sort_by_key(|(offset, _)| std::cmp::Reverse(*offset));
    let mut candidate = text.to_owned();
    for (offset, line) in insertions {
        candidate.insert_str(offset, &line);
    }
    verify(&candidate, edition)?;
    Ok((candidate, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = "// halcyon:desktop-module\nfn main() {\n    if std::env::args_os().any(|a| a == \"--ui\") {\n        // halcyon:desktop-launch\n        return;\n    }\n    println!(\"ordinary\");\n}\n";
    #[test]
    fn real_comment_tokens_preserve_source_and_reject_wrong_authority() {
        for source in [
            SOURCE.into(),
            SOURCE.replace('\n', "\r\n"),
            format!("const LOOKALIKE: &str = r#\"// halcyon:desktop-module\"#;\n{SOURCE}"),
        ] {
            let (after, exists) = bind(&source, "2024").unwrap();
            assert!(!exists);
            assert_eq!(bind(&after, "2024").unwrap(), (after.clone(), true));
            assert_eq!(
                after
                    .replace("mod halcyon_ui;\r\n", "")
                    .replace("mod halcyon_ui;\n", "")
                    .replace("        crate::halcyon_ui::run();\r\n", "")
                    .replace("        crate::halcyon_ui::run();\n", ""),
                source
            );
        }
        for source in [
            SOURCE.replace("fn main()", "async fn main()"),
            SOURCE.replace("if std::env::args_os().any(|a| a == \"--ui\")", "let _ = ||"),
            SOURCE.replace(MODULE, &format!("{MODULE}\n{MODULE}")),
            SOURCE.replace(MODULE, "// different"),
            SOURCE.replace("fn main()", "#[cfg(unix)]\nfn main()"),
            SOURCE.replace(MODULE, &format!("#[cfg(unix)]\n{MODULE}")),
            SOURCE.replace("        // halcyon:desktop-launch", "        let value = 1; // halcyon:desktop-launch"),
            SOURCE.replace("        // halcyon:desktop-launch", "        macro_rules! bad { () => {{ // halcyon:desktop-launch\n        }}; }"),
        ] {
            assert!(bind(&source, "2024").is_err(), "{source}");
        }
    }
}
