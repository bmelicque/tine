use std::collections::VecDeque;

use tine_ast as ast;
use tine_common::{diagnostics::DiagnosticKind, locations::Location};
use tine_ir as ir;
use tine_symbols::symbols::EnumSymbolId;

use crate::{expressions::path::PathContext, TypeChecker};

impl TypeChecker {
    /// Visit a path starting with an enum name
    pub(super) fn visit_enum_path(
        &mut self,
        sym: EnumSymbolId,
        mut segments: VecDeque<ast::PathSegment>,
        ctx: PathContext,
    ) -> Option<ir::Expression> {
        let first = segments.pop_front().unwrap();
        let enum_ = self.visit_first_segment_with_args(first, sym.into());
        match ctx {
            PathContext::Expr => self.visit_enum_path_in_expr(enum_, segments),
            PathContext::Call => self.visit_enum_path_in_call(enum_, segments),
            PathContext::Struct => self.visit_enum_path_in_struct(enum_),
        }
    }

    /// Visit a path starting with an enum name outside of a call or construct
    /// context. This leaves only unit variant values (like `Option.None`) as
    /// valid expressions.
    fn visit_enum_path_in_expr(
        &mut self,
        enum_: ir::Identifier,
        mut segments: VecDeque<ast::PathSegment>,
    ) -> Option<ir::Expression> {
        let Some(variant_segment) = segments.pop_front() else {
            self.error(DiagnosticKind::ExpectedVariantUnit, enum_.loc);
            return None;
        };
        match find_enum_variant(self, &enum_, &variant_segment, segments) {
            Ok(Some(result)) if result.is_unit => Some(result.constructor),
            Ok(Some(_)) => {
                self.error(DiagnosticKind::ExpectedValueGotType, enum_.loc);
                None
            }
            Ok(None) => None,
            Err(()) => {
                let symbol = self.symbols.get(enum_.symbol.as_enum()?);
                let enum_name = symbol.name.clone();
                let variant = variant_segment.ident.text;
                let error = DiagnosticKind::UnknownVariant { enum_name, variant };
                self.error(error, variant_segment.loc);
                None
            }
        }
    }

    /// Visit a path starting with an enum identifier within a "call" context
    /// (ie parentheses), which could be either constructing a variant or
    /// calling a static method.
    fn visit_enum_path_in_call(
        &mut self,
        enum_: ir::Identifier,
        mut segments: VecDeque<ast::PathSegment>,
    ) -> Option<ir::Expression> {
        let Some(next_segment) = segments.pop_front() else {
            self.error(DiagnosticKind::ExpectedMember, enum_.loc);
            return None;
        };

        if let Ok(expr) = find_enum_variant(self, &enum_, &next_segment, segments.clone()) {
            return match expr {
                Some(r) if r.is_unit => {
                    self.error(DiagnosticKind::ExpectedTypeGotValue, enum_.loc);
                    None
                }
                Some(r) => Some(r.constructor),
                None => None,
            };
        }

        segments.push_front(next_segment);
        let host = enum_.symbol.as_type_symbol_id().unwrap();
        self.visit_static_method_path(host, enum_.ty, segments)
    }

    fn visit_enum_path_in_struct(&mut self, enum_: ir::Identifier) -> Option<ir::Expression> {
        self.error(DiagnosticKind::ExpectedStructGotEnum, enum_.loc);
        None
    }
}

struct FindVariantResult {
    constructor: ir::Expression,
    is_unit: bool,
}
fn find_enum_variant(
    tc: &mut TypeChecker,
    enum_ident: &ir::Identifier,
    variant_segment: &ast::PathSegment,
    mut segments: VecDeque<ast::PathSegment>,
) -> Result<Option<FindVariantResult>, ()> {
    let sym = enum_ident.symbol.as_enum().unwrap();
    let symbol = tc.symbols.get(sym);
    let variant = symbol
        .variants
        .iter()
        .find(|v| tc.symbol_name(**v) == variant_segment.ident.as_str());
    let Some(&variant) = variant else {
        return Err(());
    };
    if variant_segment.generic_args.is_some() {
        tc.error(DiagnosticKind::UnexpectedTypeParams, variant_segment.loc);
    }
    if let Some(extra) = segments.pop_front() {
        let member = extra.ident.text;
        tc.error(DiagnosticKind::UnknownMember { member }, extra.loc);
        return Ok(None);
    }
    tc.symbols.get_mut(variant).access.read(variant_segment.loc);
    let variant_symbol = tc.symbols.get(variant).clone();

    let ty = if variant_symbol.body.is_empty() {
        enum_ident.ty
    } else {
        let host_args = tc.types.get_args(enum_ident.ty);
        tc.types.add_host_args(variant_symbol.ty, &host_args)
    };
    let constructor = ir::Expression::Identifier(ir::Identifier {
        ty,
        loc: Location::merge(enum_ident.loc, variant_segment.loc),
        symbol: variant.into(),
    });
    Ok(Some(FindVariantResult {
        constructor,
        is_unit: variant_symbol.body.is_empty(),
    }))
}

#[cfg(test)]
mod tests {
    use tine_ir::Typed;

    use crate::utils::Ast;

    use super::*;

    #[test]
    fn test_unit_variant() {
        let node = Ast::path_expression(vec![
            Ast::path_segment("Option", None),
            Ast::path_segment("None", None),
        ]);

        let mut tc = TypeChecker::new();
        let result = tc
            .visit_path_expression(node, PathContext::Expr)
            .expect("expected checking to go smoothly");

        let type_ = tc
            .resolve(result.ty())
            .as_ref()
            .cloned()
            .expect("expected a type ref");

        let option_type = tc.types.well_known("Option");
        assert_eq!(type_.target, option_type);
        assert!(type_.host_args.is_empty());
        assert_eq!(type_.own_args.len(), 1);
    }

    #[test]
    fn test_variant_with_arg() {
        let node = Ast::path_expression(vec![
            Ast::path_segment("Option", None),
            Ast::path_segment("Some", None),
        ]);

        let mut tc = TypeChecker::new();
        let result = tc
            .visit_path_expression(node, PathContext::Call)
            .expect("expected checking to go smoothly");

        let type_ = tc
            .resolve(result.ty())
            .as_ref()
            .cloned()
            .expect("expected a type ref");

        assert_eq!(type_.host_args.len(), 1);
        assert!(type_.own_args.is_empty());

        let target = tc
            .resolve(type_.target)
            .as_function()
            .cloned()
            .expect("expected a function type");

        assert!(target.type_params.is_empty());
        assert_eq!(target.params.len(), 1);
        let option_type = tc.types.well_known("Option");
        assert_eq!(target.return_type, option_type);
    }
}
