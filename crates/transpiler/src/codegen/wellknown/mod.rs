mod map;
mod option;
mod result;

use std::collections::HashMap;
use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_ir as ir;
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::types;

use crate::codegen::{
    expressions::ExpressionResult,
    utils::{ident_from_str, internal_method_call, member, option},
    CodeGenerator,
};

type IdentTransformer = fn(&mut CodeGenerator, ir::Identifier) -> swc::Expr;
pub type CallTransformer = fn(&mut CodeGenerator, ir::CallExpression) -> ExpressionResult;
type MemberTransformer = fn(&mut CodeGenerator, Option<Box<ir::Expression>>) -> ExpressionResult;
type MethodTransformer = fn(&mut CodeGenerator, ir::MethodExpression) -> ExpressionResult;
type TypeMatchTransformer = fn(&mut CodeGenerator, ir::Expression) -> swc::Expr;

type TypeCastTransformer =
    fn(&mut CodeGenerator, ir::Expression, types::TypeId) -> ExpressionResult;

#[derive(Default)]
pub(crate) struct WellknownSymbols {
    pub(crate) identifiers: HashMap<SymbolId, IdentTransformer>,
    /// Handles both variant constructs (`Enum.Variant(...)`) and function
    /// calls (`function(...)`)
    pub(crate) calls: HashMap<SymbolId, CallTransformer>,
    pub(crate) members: HashMap<MemberSymbolId, MemberTransformer>,
    pub(crate) methods: HashMap<MethodSymbolId, MethodTransformer>,
    pub(crate) type_matches: HashMap<VariantSymbolId, TypeMatchTransformer>,

    pub(crate) type_casts: HashMap<TypeSymbolId, TypeCastTransformer>,
}

impl WellknownSymbols {
    pub fn init(&mut self, symbols: &SymbolTable) {
        self.bool(symbols);
        self.float(symbols);
        self.int(symbols);
        self.string(symbols);
        self.array(symbols);
        self.functions(symbols);

        self.option(symbols);
        self.result(symbols);
        self.map(symbols);
        self.json(symbols);

        self.eq_trait(symbols);
        self.hash_trait(symbols);
    }

    fn bool(&mut self, symbols: &SymbolTable) {
        let Some(symbol) = symbols.find::<PrimitiveTypeSymbolId, _>(|s| s.name() == "bool") else {
            return;
        };

        self.register_method(symbols, &symbol.methods, "eq", primitive_eq);
        self.register_method(symbols, &symbol.methods, "hash", hash_bool);
    }

    fn float(&mut self, symbols: &SymbolTable) {
        let Some(symbol) = symbols.find::<PrimitiveTypeSymbolId, _>(|s| s.name() == "float") else {
            return;
        };

        self.register_method(symbols, &symbol.methods, "eq", primitive_eq);
        self.register_method(symbols, &symbol.methods, "hash", hash_float);
    }

    fn int(&mut self, symbols: &SymbolTable) {
        let Some(symbol) = symbols.find::<PrimitiveTypeSymbolId, _>(|s| s.name() == "int") else {
            return;
        };

        self.register_method(symbols, &symbol.methods, "eq", primitive_eq);
        self.register_method(symbols, &symbol.methods, "hash", hash_int);
    }

    fn string(&mut self, symbols: &SymbolTable) {
        let Some(symbol) = symbols.find::<PrimitiveTypeSymbolId, _>(|s| s.name() == "str") else {
            return;
        };

        self.register_method(symbols, &symbol.methods, "eq", primitive_eq);
        self.register_method(symbols, &symbol.methods, "hash", hash_string);
    }

    fn array(&mut self, symbols: &SymbolTable) {
        let Some(symbol) = symbols
            .find::<StructSymbolId, _>(|s| s.defined_at.module() == 0 && s.name() == "Array")
        else {
            return;
        };

        self.register_method(symbols, &symbol.methods, "length", array_length);
        self.register_method(symbols, &symbol.methods, "get", array_get);
        self.register_method(symbols, &symbol.methods, "set", array_set);
        self.register_method(symbols, &symbol.methods, "pop", array_pop);
    }

    fn functions(&mut self, symbols: &SymbolTable) {
        if let Some(s) = symbols
            .find_id::<FunctionSymbolId, _>(|s| s.defined_at.module() == 0 && s.name() == "log")
        {
            self.identifiers.insert(s.into(), log_transformer);
        }
    }

    fn json(&mut self, symbols: &SymbolTable) {
        let Some(symbol) = symbols.find_id::<StructSymbolId, _>(|s| {
            s.defined_at.module() == 0 && s.name() == "JsonObject"
        }) else {
            return;
        };

        self.identifiers
            .insert(symbol.into(), json_object_transformer);
    }

    fn eq_trait(&mut self, symbols: &SymbolTable) {
        let Some(symbol) =
            symbols.find::<TraitSymbolId, _>(|s| s.defined_at.module() == 0 && s.name() == "Eq")
        else {
            return;
        };

        self.register_method(symbols, &symbol.methods, "eq", eq_generic);
    }

    fn hash_trait(&mut self, symbols: &SymbolTable) {
        let Some(symbol) =
            symbols.find::<TraitSymbolId, _>(|s| s.defined_at.module() == 0 && s.name() == "Hash")
        else {
            return;
        };

        self.register_method(symbols, &symbol.methods, "hash", hash_generic);
    }

    fn register_method(
        &mut self,
        symbols: &SymbolTable,
        methods: &[MethodSymbolId],
        name: &str,
        transformer: MethodTransformer,
    ) {
        let method = methods
            .iter()
            .find(|m| symbols.get(**m).name() == name)
            .cloned()
            .expect(&format!("expected to find method `{name}`"));
        self.methods.insert(method, transformer);
    }
}

fn log_transformer(_gen: &mut CodeGenerator, _expr: ir::Identifier) -> swc::Expr {
    member(ident_from_str("console"), "log").into()
}
fn json_object_transformer(_gen: &mut CodeGenerator, _expr: ir::Identifier) -> swc::Expr {
    ident_from_str("Json").into()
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

fn eq_generic(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let a_result = gen.handle_expression(*method.host.unwrap());
    let b_result = gen.handle_expression(method.args.unwrap().remove(0));
    let (prelim_stmts, args) = gen.extract_necessary(vec![a_result, b_result]);
    let args = args.into_iter().map(Into::into).collect();
    let expr = internal_method_call("eqAny", args).into();
    ExpressionResult { prelim_stmts, expr }
}

fn hash_primitive(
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
fn hash_generic(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    hash_primitive(gen, method, "hashAny")
}

fn array_length(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let array = gen.handle_expression(*method.host.unwrap());
    let prelim_stmts = array.prelim_stmts;
    let expr = swc::Expr::Member(swc::MemberExpr {
        span: DUMMY_SP,
        obj: Box::new(array.expr),
        prop: swc::MemberProp::Ident(ident_from_str("length").into()),
    });
    ExpressionResult { prelim_stmts, expr }
}

fn array_get(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let array = gen.handle_expression(*method.host.unwrap());
    let mut prelim_stmts = array.prelim_stmts;
    let index = gen.handle_expression(method.args.unwrap().remove(0));
    prelim_stmts.extend(index.prelim_stmts);
    let expr = swc::Expr::Call(swc::CallExpr {
        callee: swc::Callee::Expr(Box::new(member(array.expr, "at").into())),
        args: vec![index.expr.into()],
        ..Default::default()
    });
    let expr = option(expr);
    ExpressionResult { prelim_stmts, expr }
}

fn array_set(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let array = gen.handle_expression(*method.host.unwrap());
    let mut prelim_stmts = array.prelim_stmts;
    let mut args = method.args.unwrap();
    let index = gen.handle_expression(args.remove(0));
    prelim_stmts.extend(index.prelim_stmts);
    let value = gen.handle_expression(args.remove(0));
    prelim_stmts.extend(value.prelim_stmts);
    let expr = swc::Expr::Call(internal_method_call(
        "setArrayAt",
        vec![array.expr.into(), index.expr.into(), value.expr.into()],
    ));
    ExpressionResult { prelim_stmts, expr }
}

fn array_pop(gen: &mut CodeGenerator, method: ir::MethodExpression) -> ExpressionResult {
    let array = gen.handle_expression(*method.host.unwrap());
    let prelim_stmts = array.prelim_stmts;
    let expr = swc::Expr::Call(swc::CallExpr {
        callee: swc::Callee::Expr(Box::new(member(array.expr, "pop").into())),
        ..Default::default()
    });
    let expr = option(expr);
    ExpressionResult { prelim_stmts, expr }
}
