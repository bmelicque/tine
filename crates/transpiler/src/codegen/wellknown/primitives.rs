use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_ir::{self as ir, Typed};
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::types::TypeId;

use crate::codegen::{
    expressions::ExpressionResult,
    utils::{internal, internal_method_call, method_call, new_expr},
    wellknown::WellknownSymbols,
    CodeGenerator,
};

impl WellknownSymbols {
    pub fn bool(&mut self, symbols: &SymbolTable) {
        let symbol_id = symbols
            .find_id::<PrimitiveTypeSymbolId, _>(|s| s.name() == "bool")
            .expect("expected 'bool' symbol to exist");
        let symbol = symbols.get(symbol_id);
        let methods = &symbol.methods;

        self.register_method(symbols, methods, "eq", primitive_eq);
        self.register_method(symbols, methods, "hash", hash_bool);

        self.register_static_method(symbols, methods, "fromJson", bool_from_json);
        self.register_static_method(symbols, methods, "fromJsonValue", bool_from_json_value);

        self.type_casts.insert(symbol_id.into(), bool_type_cast);
    }

    pub fn float(&mut self, symbols: &SymbolTable) {
        let symbol_id = symbols
            .find_id::<PrimitiveTypeSymbolId, _>(|s| s.name() == "float")
            .expect("expected 'float' symbol to exist");
        let symbol = symbols.get(symbol_id);
        let methods = &symbol.methods;

        self.register_method(symbols, methods, "eq", primitive_eq);
        self.register_method(symbols, methods, "hash", hash_float);

        self.register_static_method(symbols, methods, "fromJson", float_from_json);
        self.register_static_method(symbols, methods, "fromJsonValue", float_from_json_value);

        self.type_casts.insert(symbol_id.into(), float_type_cast);
    }

    pub fn int(&mut self, symbols: &SymbolTable) {
        let symbol_id = symbols
            .find_id::<PrimitiveTypeSymbolId, _>(|s| s.name() == "int")
            .expect("expected 'int' symbol to exist");
        let symbol = symbols.get(symbol_id);
        let methods = &symbol.methods;

        self.register_method(symbols, methods, "eq", primitive_eq);
        self.register_method(symbols, methods, "hash", hash_int);

        self.register_static_method(symbols, methods, "fromJson", int_from_json);
        self.register_static_method(symbols, methods, "fromJsonValue", int_from_json_value);

        self.type_casts.insert(symbol_id.into(), int_type_cast);
    }

    pub fn string(&mut self, symbols: &SymbolTable) {
        let symbol_id = symbols
            .find_id::<PrimitiveTypeSymbolId, _>(|s| s.name() == "str")
            .expect("expected 'str' symbol to exist");
        let symbol = symbols.get(symbol_id);
        let methods = &symbol.methods;

        self.register_method(symbols, methods, "eq", primitive_eq);
        self.register_method(symbols, methods, "hash", hash_string);

        self.register_static_method(symbols, methods, "fromJson", str_from_json);
        self.register_static_method(symbols, methods, "fromJsonValue", str_from_json_value);

        self.type_casts.insert(symbol_id.into(), str_type_cast);
    }
}

fn primitive_eq(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let left_result = gen.handle_expression(*method.host.unwrap());
    let mut prelim_stmts = left_result.prelim_stmts;
    let right_result = gen.handle_expression(method.args.unwrap().remove(0));
    prelim_stmts.extend(right_result.prelim_stmts);
    let expr = swc::Expr::Bin(swc::BinExpr {
        span: DUMMY_SP,
        op: swc::BinaryOp::EqEqEq,
        left: Box::new(left_result.expr),
        right: Box::new(right_result.expr),
    });

    ExpressionResult { prelim_stmts, expr }
}

// ----------
// -- HASH --
// ----------

pub fn hash_primitive(
    gen: &mut CodeGenerator,
    method: ir::MethodExpression,
    name: &str,
) -> ExpressionResult {
    let result = gen.handle_expression(*method.host.unwrap());
    let expr = internal_method_call(name, vec![result.expr.into()]).into();
    ExpressionResult {
        prelim_stmts: result.prelim_stmts,
        expr,
    }
}
fn hash_bool(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    hash_primitive(gen, method, "hashBool")
}
fn hash_float(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    hash_primitive(gen, method, "hashFloat")
}
fn hash_int(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    hash_primitive(gen, method, "hashInt")
}
fn hash_string(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    hash_primitive(gen, method, "hashString")
}

// -------------
// -- PARSING --
// -------------

fn from_json_helper(
    gen: &mut CodeGenerator,
    expr: ir::CallExpression,
    js_ctor: &str,
    method: &str,
) -> ExpressionResult {
    // Ctor.method(arg)
    let mut call_args = expr.args;
    let arg_result = gen.handle_expression(call_args.remove(0));
    arg_result.map(|arg| method_call(internal(js_ctor), method, vec![arg]).into())
}

fn bool_from_json(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Bool", "fromJson")
}
fn bool_from_json_value(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Bool", "fromJsonValue")
}

fn int_from_json(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Int", "fromJson")
}
fn int_from_json_value(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Int", "fromJsonValue")
}

fn float_from_json(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Float", "fromJson")
}
fn float_from_json_value(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Float", "fromJsonValue")
}

fn str_from_json(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Str", "fromJson")
}
fn str_from_json_value(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    from_json_helper(gen, expr, "Str", "fromJsonValue")
}

// ----------------
// -- Type casts --
// ----------------

fn type_cast_helper(
    gen: &mut CodeGenerator,
    expr: ir::Expression,
    ty: TypeId,
    js_ctor: &str,
) -> ExpressionResult {
    let changed_type = expr.ty() != ty;
    let result = gen.handle_expression(expr);
    if changed_type {
        result.map(|expr| new_expr(internal(js_ctor), vec![expr]).into())
    } else {
        result
    }
}

fn bool_type_cast(gen: &mut CodeGenerator, expr: ir::Expression, ty: TypeId) -> ExpressionResult {
    type_cast_helper(gen, expr, ty, "Bool")
}

fn int_type_cast(gen: &mut CodeGenerator, expr: ir::Expression, ty: TypeId) -> ExpressionResult {
    type_cast_helper(gen, expr, ty, "Int")
}

fn float_type_cast(gen: &mut CodeGenerator, expr: ir::Expression, ty: TypeId) -> ExpressionResult {
    type_cast_helper(gen, expr, ty, "Float")
}

fn str_type_cast(gen: &mut CodeGenerator, expr: ir::Expression, ty: TypeId) -> ExpressionResult {
    type_cast_helper(gen, expr, ty, "Str")
}
