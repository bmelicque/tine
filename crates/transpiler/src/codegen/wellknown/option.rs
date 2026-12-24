use swc_ecma_ast as swc;
use tine_ir::{self as ir, Typed};
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::types;

use crate::codegen::{
    expressions::ExpressionResult,
    statements::types::enums::TAG_SYMBOL,
    utils::{bin_expr, call, ident_from_str, member, member_chain, method_call, number, undefined},
    wellknown::WellknownSymbols,
    CodeGenerator,
};

impl WellknownSymbols {
    pub fn option(&mut self, symbols: &SymbolTable) {
        let option_symbol_id = symbols
            .find_id::<EnumSymbolId, _>(|s| s.name == "Option")
            .expect("expected `Option` symbol to exist");
        let option_symbol = symbols.get(option_symbol_id);
        let some_symbol_id = option_symbol
            .variants
            .iter()
            .find(|v| symbols.get(**v).name == "Some")
            .copied()
            .expect("expected Option.Some symbol");
        let none_symbol_id = option_symbol
            .variants
            .iter()
            .find(|v| symbols.get(**v).name == "None")
            .copied()
            .expect("expected Option.None symbol");

        self.calls.insert(some_symbol_id.into(), option_some);
        self.identifiers.insert(none_symbol_id.into(), option_none);

        self.option_some_arg(symbols, some_symbol_id);

        self.register_method(symbols, &option_symbol.methods, "isSome", option_is_some);
        self.register_method(symbols, &option_symbol.methods, "isNone", option_is_none);
        self.register_method(symbols, &option_symbol.methods, "default", option_default);
        self.register_method(symbols, &option_symbol.methods, "map", option_map);

        self.type_matches.insert(some_symbol_id, type_match_some);
        self.type_matches.insert(none_symbol_id, type_match_none);

        self.type_casts
            .insert(option_symbol_id.into(), option_type_cast);
    }

    fn option_some_arg(&mut self, symbols: &SymbolTable, some_symbol_id: VariantSymbolId) {
        let members = &symbols.get(some_symbol_id).body;
        assert_eq!(members.len(), 1);
        let arg = members[0];
        self.members.insert(arg, option_some_arg);
    }
}

fn option_some(gen: &mut CodeGenerator, mut expr: ir::CallExpression) -> ExpressionResult {
    let arg = gen.handle_expression(expr.args.remove(0));
    match can_option_be_optimized(gen, expr.ty) {
        true => arg,
        false => arg.map(|e| method_call(option_constructor(), "Some", vec![e]).into()),
    }
}

fn option_none(gen: &mut CodeGenerator, expr: ir::Identifier) -> swc::Expr {
    match can_option_be_optimized(gen, expr.ty) {
        true => undefined(),
        false => method_call(option_constructor(), "None", vec![]).into(),
    }
}

fn option_is_some(gen: &mut CodeGenerator, expr: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(expr.host, false);
    match can_option_be_optimized(gen, expr.ty) {
        true => host.map(|expr| bin_expr(expr, swc::BinaryOp::NotEqEq, undefined()).into()),
        false => host.map(|expr| method_call(expr, "isSome", vec![]).into()),
    }
}

fn option_is_none(gen: &mut CodeGenerator, expr: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(expr.host, false);
    match can_option_be_optimized(gen, expr.ty) {
        true => host.map(|expr| bin_expr(expr, swc::BinaryOp::EqEqEq, undefined()).into()),
        false => host.map(|expr| method_call(expr, "isNone", vec![]).into()),
    }
}

fn option_default(gen: &mut CodeGenerator, expr: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(expr.host, false);
    let arg = gen.handle_expression(expr.args.unwrap().remove(0));
    let prelim_stmts = vec![host.prelim_stmts, arg.prelim_stmts].concat();
    let expr = match can_option_be_optimized(gen, expr.ty) {
        true => bin_expr(host.expr, swc::BinaryOp::NullishCoalescing, arg.expr).into(),
        false => method_call(host.expr, "default", vec![arg.expr]).into(),
    };
    ExpressionResult { prelim_stmts, expr }
}

fn option_map(gen: &mut CodeGenerator, expr: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(expr.host, false);
    let callback = gen.handle_expression(expr.args.unwrap().remove(0));
    let prelim_stmts = vec![host.prelim_stmts, callback.prelim_stmts].concat();
    let expr = match can_option_be_optimized(gen, expr.ty) {
        true => call(callback.expr, vec![host.expr]).into(),
        false => method_call(host.expr, "map", vec![callback.expr]).into(),
    };
    ExpressionResult { prelim_stmts, expr }
}

fn type_match_some(gen: &mut CodeGenerator, expr: ir::Expression) -> swc::Expr {
    let ty = expr.ty();
    let expr = gen.handle_expression(expr).expr;
    match can_option_be_optimized(gen, ty) {
        true => bin_expr(expr, swc::BinaryOp::NotEqEq, undefined()).into(),
        false => swc::Expr::Bin(bin_expr(
            member(expr, TAG_SYMBOL),
            swc::BinaryOp::EqEqEq,
            number(1.),
        )),
    }
}

fn type_match_none(gen: &mut CodeGenerator, expr: ir::Expression) -> swc::Expr {
    let ty = expr.ty();
    let expr = gen.handle_expression(expr).expr;
    match can_option_be_optimized(gen, ty) {
        true => bin_expr(expr, swc::BinaryOp::EqEqEq, undefined()).into(),
        false => swc::Expr::Bin(bin_expr(
            member(expr, TAG_SYMBOL),
            swc::BinaryOp::EqEqEq,
            number(0.),
        )),
    }
}

pub fn maybe_wrap_option(
    gen: &mut CodeGenerator,
    method: ir::MethodExpression,
) -> ExpressionResult {
    let wrap = !can_option_be_optimized(gen, method.ty);
    let mut expr = gen.handle_method(method);
    if wrap {
        let object = member_chain(ident_from_str("$"), &["Option", "$wrap"]);
        expr.expr = call(object, vec![expr.expr]).into()
    }
    expr
}

fn option_type_cast(
    gen: &mut CodeGenerator,
    expr: ir::Expression,
    ty: types::TypeId,
) -> ExpressionResult {
    let expected = can_option_be_optimized(gen, ty);
    let got = can_option_be_optimized(gen, expr.ty());
    let expr = gen.handle_expression(expr);
    match (expected, got) {
        (true, true) | (false, false) => expr,
        (true, false) => expr.map(|e| method_call(e, "$unwrap", vec![]).into()),
        (false, true) => expr.map(|e| method_call(option_constructor(), "$wrap", vec![e]).into()),
    }
}

fn option_some_arg(
    gen: &mut CodeGenerator,
    object: Option<Box<ir::Expression>>,
) -> ExpressionResult {
    let Some(object) = object else {
        let object_result = gen.handle_host(object, false);
        return object_result.map(|e| member(e, "_0").into());
    };
    let ty = object.ty();
    let object_result = gen.handle_expression(*object);
    match can_option_be_optimized(gen, ty) {
        true => object_result,
        false => object_result.map(|e| member(e, "_0").into()),
    }
}

/// Options can be optimized if it does not contain a directly nested `Option`.
/// Not optimizing in this case is needed to keep cases like `Some(None)`.
///
/// Dynamic types (eg traits) also trigger optimization, since in that case any
/// inner `Option` would be de-optimized.
fn can_option_be_optimized(gen: &mut CodeGenerator, type_: types::TypeId) -> bool {
    use types::Type::*;
    let option_type = gen.types.well_known("Option");
    let some_type = match gen.resolve(type_) {
        Ref(r) if r.target == option_type => r.own_args[0],
        // This catches generic options and traits
        _ => return false,
    };
    match gen.resolve(some_type) {
        Ref(r) if r.target == option_type => false,
        Enum(e) if e.id == option_type => false,
        _ => true,
    }
}

fn option_constructor() -> swc::Expr {
    member(ident_from_str("$"), "Option").into()
}
