use tine_ast as ast;
use tine_common::{diagnostics::DiagnosticKind, locations::Locatable};
use tine_ir as ir;
use tine_symbols::{get_type_symbol_id, symbols::*};
use tine_types::types;

use crate::{
    patterns::{visit_pattern, PatternVisitor},
    substitutions::Substitutions,
    PathContext,
};

pub fn visit_call_pattern(
    pattern: ast::CallPattern,
    visitor: &mut PatternVisitor,
    expected: types::TypeId,
) -> Option<ir::CallPattern> {
    let (callee, symbol) = visit_pattern_callee(visitor, pattern.path, expected)?;

    let (unwrapped, sub) = visitor.tc.unwrap_type(expected);
    let expected_enum = visitor.tc.symbols.get(symbol).owner;
    if unwrapped != visitor.tc.symbol_type_id(expected_enum) {
        visitor
            .tc
            .error(DiagnosticKind::InvalidTypeConstructor, callee.loc);
        return None;
    }
    let body = visitor.tc.symbols.get(symbol).body.clone();
    let arguments = visit_call_body(visitor, pattern.args, body, sub)?;
    Some(ir::CallPattern {
        loc: pattern.loc,
        ty: expected,
        callee: (callee.loc, symbol),
        arguments,
    })
}
fn visit_pattern_callee(
    visitor: &mut PatternVisitor,
    ctor: ast::PathExpression,
    expected: types::TypeId,
) -> Option<(ir::Identifier, VariantSymbolId)> {
    match ctor.len() {
        0 => unreachable!(),
        1 => visit_unit_length_callee(visitor, ctor, expected),
        _ => visit_general_length_callee(visitor, ctor),
    }
}
fn visit_unit_length_callee(
    visitor: &mut PatternVisitor,
    mut path: ast::PathExpression,
    expected: types::TypeId,
) -> Option<(ir::Identifier, VariantSymbolId)> {
    debug_assert_eq!(path.len(), 1);
    let segment = path.segments.remove(0);
    let type_symbol_id = get_type_symbol_id(&visitor.tc.symbols, &visitor.tc.types, expected)?;
    let e = type_symbol_id.as_enum()?;
    let expected_name = segment.ident.as_str();
    let variant = visitor
        .tc
        .symbols
        .get(e)
        .variants
        .iter()
        .find(|variant| visitor.tc.symbol_name(**variant) == expected_name)
        .copied();
    let Some(variant) = variant else {
        let variant = expected_name.to_string();
        let enum_name = visitor.tc.symbol_name(e).to_string();
        let error = DiagnosticKind::UnknownVariant { variant, enum_name };
        visitor.tc.error(error, segment.loc);
        return None;
    };
    visitor
        .tc
        .symbols
        .get_mut(variant)
        .access()
        .read(segment.loc);
    let ident = ir::Identifier {
        loc: segment.loc,
        ty: visitor.tc.symbol_type_id(e),
        symbol: variant.into(),
    };
    Some((ident, variant))
}
fn visit_general_length_callee(
    visitor: &mut PatternVisitor,
    path: ast::PathExpression,
) -> Option<(ir::Identifier, VariantSymbolId)> {
    debug_assert!(path.len() >= 2);
    let path = visitor.tc.visit_path_expression(path, PathContext::Call);
    let Some(ir::Expression::Identifier(ir::Identifier {
        symbol: SymbolId::Variant(symbol),
        loc: constructor_loc,
        ty,
    })) = path
    else {
        visitor.tc.error(DiagnosticKind::ExpectedEnum, path?.loc());
        return None;
    };
    let ident = ir::Identifier {
        ty,
        symbol: symbol.into(),
        loc: constructor_loc,
    };
    Some((ident, symbol))
}
fn visit_call_body(
    visitor: &mut PatternVisitor,
    args: Vec<ast::Pattern>,
    expected_members: Vec<MemberSymbolId>,
    substitutions: Substitutions,
) -> Option<Vec<ir::Pattern>> {
    args.into_iter()
        .zip(expected_members)
        .map(|(arg, param)| visit_call_pattern_arg(visitor, arg, param, &substitutions))
        .collect::<Option<Vec<_>>>()
}
fn visit_call_pattern_arg(
    visitor: &mut PatternVisitor,
    arg: ast::Pattern,
    param: MemberSymbolId,
    substitutions: &Substitutions,
) -> Option<ir::Pattern> {
    let raw_ty = visitor.tc.symbols.get(param).ty;
    let ty = substitutions.apply(&mut visitor.tc.types, raw_ty);
    visit_pattern(arg, visitor, ty)
}

#[cfg(test)]
mod tests {
    use tine_common::locations::Location;
    use tine_types::store::TypeStore;

    use crate::{utils::Ast, TypeChecker};

    use super::*;

    fn mock_visitor() -> PatternVisitor<'static, 'static> {
        let tc = Box::leak(Box::new(TypeChecker::new()));
        PatternVisitor {
            is_public: true,
            dependencies: &[],
            tc,
        }
    }

    #[test]
    fn test_visit_call_pattern() {
        let pattern = ast::CallPattern {
            loc: Location::dummy(),
            path: Ast::path_expression(vec![Ast::path_segment("Some", None)]),
            args: vec![Ast::identifier("mock").into()],
        };
        let mut visitor = mock_visitor();

        let expected = visitor.tc.types.to_option(TypeStore::INTEGER);

        let _pattern = visit_call_pattern(pattern, &mut visitor, expected)
            .expect("expected a correct pattern");
        assert!(visitor.tc.diagnostics.is_empty());
    }
}
