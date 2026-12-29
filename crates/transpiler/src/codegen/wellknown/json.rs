use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_ir as ir;
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::types;

use crate::codegen::{
    expressions::ExpressionResult,
    utils::{call, ident_from_str, internal, new_expr},
    wellknown::WellknownSymbols,
    CodeGenerator,
};

impl WellknownSymbols {
    pub fn json(&mut self, symbols: &SymbolTable) {
        let json_symbol_id = symbols
            .find_id::<StructSymbolId, _>(|s| s.defined_at.module() == 0 && s.name() == "Json")
            .expect("expected to find `Json`");
        let json_symbol = symbols.get(json_symbol_id);
        let json_methods = &json_symbol.methods;
        let object_symbol_id = symbols
            .find_id::<StructSymbolId, _>(|s| {
                s.defined_at.module() == 0 && s.name() == "JsonObject"
            })
            .expect("expected to find `JsonObject`");
        let object_symbol = symbols.get(object_symbol_id);
        let object_methods = &object_symbol.methods;

        self.identifiers
            .insert(object_symbol_id.into(), json_object_transformer);

        self.register_method(symbols, json_methods, "asBool", as_bool_transformer);
        self.register_method(symbols, json_methods, "asInt", as_int_transformer);
        self.register_method(symbols, json_methods, "asFloat", as_float_transformer);
        self.register_method(symbols, json_methods, "asStr", as_str_transformer);
        self.register_method(symbols, json_methods, "asArray", as_array_transformer);
        self.register_method(symbols, json_methods, "asObject", as_object_transformer);
        self.register_method(symbols, object_methods, "get", get_transformer);

        self.type_casts
            .insert(json_symbol_id.into(), json_type_cast);
        self.type_casts
            .insert(object_symbol_id.into(), json_type_cast);
    }
}

fn json_object_transformer(_gen: &mut CodeGenerator, _expr: ir::Identifier) -> swc::Expr {
    ident_from_str("Json").into()
}

// -------------
// -- Methods --
// -------------

fn as_bool_transformer(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(method.host, false);
    host.map(|expr| call(internal("asBool"), vec![expr]).into())
}

fn as_int_transformer(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(method.host, false);
    host.map(|expr| call(internal("asInt"), vec![expr]).into())
}

fn as_float_transformer(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(method.host, false);
    host.map(|expr| call(internal("asFloat"), vec![expr]).into())
}

fn as_str_transformer(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(method.host, false);
    host.map(|expr| call(internal("asStr"), vec![expr]).into())
}

fn as_array_transformer(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(method.host, false);
    host.map(|expr| call(internal("asArray"), vec![expr]).into())
}

fn as_object_transformer(
    gen: &mut CodeGenerator,
    method: ir::MethodExpression,
) -> ExpressionResult {
    let host = gen.handle_host(method.host, false);
    host.map(|expr| call(internal("asObject"), vec![expr]).into())
}

fn get_transformer(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let host = gen.handle_host(method.host, false);
    let arg = gen.handle_expression(method.args.unwrap().remove(0));
    let (prelim_stmts, mut exprs) = gen.extract_necessary(vec![host, arg]);
    let host = exprs.remove(0);
    let arg = exprs.remove(0);

    let expr = swc::Expr::from(swc::MemberExpr {
        span: DUMMY_SP,
        obj: Box::new(host),
        prop: swc::MemberProp::Computed(swc::ComputedPropName {
            span: DUMMY_SP,
            expr: Box::new(arg),
        }),
    });

    ExpressionResult { prelim_stmts, expr }
}

// ----------------
// -- Type casts --
// ----------------

fn json_type_cast(
    gen: &mut CodeGenerator,
    expr: ir::Expression,
    ty: types::TypeId,
) -> ExpressionResult {
    let result = gen.handle_expression(expr);
    if can_json_be_optimized(gen, ty) {
        result
    } else {
        result.map(|expr| new_expr(internal("Json"), vec![expr]).into())
    }
}

// -------------
// -- Helpers --
// -------------

fn can_json_be_optimized(gen: &mut CodeGenerator, ty: types::TypeId) -> bool {
    use types::Type::*;
    let types = [
        gen.types.well_known("Json"),
        gen.types.well_known("JsonObject"),
    ];
    match gen.resolve(ty) {
        Ref(r) => types.contains(&r.target),
        _ => types.contains(&ty),
    }
}
