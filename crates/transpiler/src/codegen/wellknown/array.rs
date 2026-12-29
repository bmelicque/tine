use tine_ir as ir;
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::types;

use crate::codegen::{
    expressions::ExpressionResult,
    utils::{call, internal, member, method_call},
    wellknown::WellknownSymbols,
    CodeGenerator,
};

impl WellknownSymbols {
    pub fn array(&mut self, symbols: &SymbolTable) {
        let symbol_id = symbols
            .find_id::<StructSymbolId, _>(|s| s.defined_at.module() == 0 && s.name() == "Array")
            .expect("expected `Array` symbol to exist");
        let symbol = symbols.get(symbol_id);

        self.register_method(symbols, &symbol.methods, "len", array_len);
        self.register_method(symbols, &symbol.methods, "get", array_get);
        self.register_method(symbols, &symbol.methods, "set", array_set);

        let from_json = symbol
            .methods
            .iter()
            .find(|m| symbols.get(**m).name == "fromJson")
            .copied()
            .expect("expected `Array.fromJson` method to exist");
        self.calls.insert(from_json.into(), array_from_json);
        let from_json_value = symbol
            .methods
            .iter()
            .find(|m| symbols.get(**m).name == "fromJsonValue")
            .copied()
            .expect("expected `Array.fromJsonValue` method to exist");
        self.calls
            .insert(from_json_value.into(), array_from_json_value);

        self.type_casts.insert(symbol_id.into(), array_type_cast);
    }
}

// -------------
// -- Methods --
// -------------
fn array_len(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    gen.handle_expression(*method.host.unwrap())
        .map(|host| member(host, "length").into())
}

fn array_get(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let array = gen.handle_expression(*method.host.unwrap());
    let index = gen.handle_expression(method.args.unwrap().remove(0));
    let (prelim_stmts, exprs) = gen.extract_necessary(vec![array, index]);
    let (array, index) = {
        let mut exprs = exprs;
        (exprs.remove(0), exprs.remove(0))
    };
    let expr = method_call(array, "at", vec![index]).into();
    ExpressionResult { prelim_stmts, expr }
}

fn array_set(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let mut args = method.args.unwrap();
    let array = gen.handle_expression(*method.host.unwrap());
    let index = gen.handle_expression(args.remove(0));
    let value = gen.handle_expression(args.remove(0));
    let (prelim_stmts, exprs) = gen.extract_necessary(vec![array, index, value]);
    let (array, index, value) = {
        let mut exprs = exprs;
        (exprs.remove(0), exprs.remove(0), exprs.remove(0))
    };

    let expr = call(internal("setArrayAt"), vec![array, index, value]).into();

    ExpressionResult { prelim_stmts, expr }
}

// ----------------------
// -- Static functions --
// ----------------------

fn array_from_json(gen: &mut CodeGenerator, mut expr: ir::CallExpression) -> ExpressionResult {
    let src = gen.handle_expression(expr.args.remove(0));
    src.map(|expr| method_call(internal("_Array"), "fromJson", vec![expr]).into())
}

fn array_from_json_value(
    gen: &mut CodeGenerator,
    mut expr: ir::CallExpression,
) -> ExpressionResult {
    let src = gen.handle_expression(expr.args.remove(0));
    src.map(|expr| method_call(internal("_Array"), "fromJsonValue", vec![expr]).into())
}

// ----------------
// -- Type casts --
// ----------------

fn array_type_cast(
    gen: &mut CodeGenerator,
    expr: ir::Expression,
    ty: types::TypeId,
) -> ExpressionResult {
    let result = gen.handle_expression(expr);
    if can_array_be_optimized(gen, ty) {
        result
    } else {
        result.map(|expr| call(member(internal("_Array"), "from"), vec![expr]).into())
    }
}

// -------------
// -- Helpers --
// -------------

fn can_array_be_optimized(gen: &mut CodeGenerator, ty: types::TypeId) -> bool {
    use types::Type::*;
    let id = gen.types.well_known("Array");
    match gen.resolve(ty) {
        Ref(r) => r.target == id,
        _ => ty == id,
    }
}
