use swc_ecma_ast as swc;
use tine_ir::{self as ir, Typed};
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::{store::TypeStore, types};

use crate::codegen::{
    expressions::ExpressionResult,
    utils::{ident_from_str, member, method_call},
    wellknown::{option::maybe_wrap_option, WellknownSymbols},
    CodeGenerator,
};

impl WellknownSymbols {
    pub fn map(&mut self, symbols: &SymbolTable) {
        let map_symbol_id = symbols
            .find_id::<StructSymbolId, _>(|s| s.name == "Map")
            .expect("expected `Map` symbol to exist");

        self.identifiers
            .insert(map_symbol_id.into(), map_constructor);

        let map_symbol = symbols.get(map_symbol_id);
        let new_method = map_symbol
            .methods
            .iter()
            .find(|m| symbols.get(**m).name == "new")
            .copied()
            .expect("expected `Map.new` method to exist");
        self.calls.insert(new_method.into(), new_map);

        self.register_method(symbols, &map_symbol.methods, "get", maybe_wrap_option);
        self.register_method(symbols, &map_symbol.methods, "remove", maybe_wrap_option);

        self.type_casts.insert(map_symbol_id.into(), map_type_cast);
    }
}

fn map_constructor(gen: &mut CodeGenerator, expr: ir::Identifier) -> swc::Expr {
    match can_map_be_optimized(gen, expr.ty) {
        true => light_constructor(),
        false => regular_constructor(),
    }
}

fn new_map(gen: &mut CodeGenerator, expr: ir::CallExpression) -> ExpressionResult {
    let constructor = match can_map_be_optimized(gen, expr.ty) {
        true => light_constructor(),
        false => regular_constructor(),
    };
    method_call(constructor, "new", vec![]).into()
}

fn map_type_cast(
    gen: &mut CodeGenerator,
    expr: ir::Expression,
    ty: types::TypeId,
) -> ExpressionResult {
    let expected = can_map_be_optimized(gen, ty);
    let got = can_map_be_optimized(gen, expr.ty());
    let expr = gen.handle_expression(expr);
    match (expected, got) {
        (true, true) | (false, false) => expr,
        (true, false) => panic!(),
        (false, true) => {
            expr.map(|e| method_call(ident_from_str("$"), "lightMapToMap", vec![e]).into())
        }
    }
}

/// Maps with keys generated as primitives can be generated themselves with
/// a lightweight alternative constructor.
fn can_map_be_optimized(gen: &mut CodeGenerator, type_: types::TypeId) -> bool {
    let types::Type::Ref(type_) = gen.resolve(type_) else {
        return false;
    };
    assert_eq!(type_.target, gen.types.well_known("Map"));
    let key_type = type_.own_args[0];
    match key_type {
        TypeStore::BOOLEAN | TypeStore::FLOAT | TypeStore::INTEGER | TypeStore::STRING => true,
        _ => false,
    }
}

fn regular_constructor() -> swc::Expr {
    member(ident_from_str("$"), "Map").into()
}

fn light_constructor() -> swc::Expr {
    member(ident_from_str("$"), "LightMap").into()
}
