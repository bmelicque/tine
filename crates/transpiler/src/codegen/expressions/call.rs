use swc_ecma_ast as swc;
use tine_ir as ir;
use tine_symbols::symbols::*;

use crate::{
    codegen::{
        expressions::ExpressionResult,
        utils::{call, ident_from_str, member},
        CodeGenerator,
    },
    ownership_analyser::OwnershipAction,
};

impl CodeGenerator<'_, '_> {
    pub fn handle_call(&mut self, node: ir::CallExpression) -> ExpressionResult {
        let should_clone = self.call_ownership(&node) == OwnershipAction::Clone;

        let mut callee_result = self.handle_callee(*node.callee);
        let (prelim_stmts, args) = self.handle_call_args(node.args);
        if !prelim_stmts.is_empty() {
            callee_result = self.to_extracted(callee_result);
        }
        let prelim_stmts = vec![callee_result.prelim_stmts, prelim_stmts].concat();
        let callee = callee_result.expr;

        let mut expr = swc::Expr::Call(call(callee, args));
        if should_clone {
            expr = member(expr, "$clone").into();
        }

        ExpressionResult { prelim_stmts, expr }
    }

    fn handle_callee(&mut self, callee: ir::Expression) -> ExpressionResult {
        match callee {
            ir::Expression::Identifier(ident) => self.handle_callee_symbol(ident.symbol).into(),
            _ => self.handle_expression(callee),
        }
    }

    fn handle_callee_symbol(&mut self, symbol: SymbolId) -> swc::Expr {
        if let Some(wk) = self.wellknown.identifiers.get(&symbol) {
            return wk.clone();
        }

        match symbol {
            SymbolId::Method(s) => self.handle_static_method_callee(s),
            SymbolId::Variant(s) => self.handle_variant_callee(s),
            s => self.handle_identifier_callee(s),
        }
    }

    /// ```js
    /// Type.method
    /// ```
    fn handle_static_method_callee(&mut self, m: MethodSymbolId) -> swc::Expr {
        let method = self.symbols.get(m);
        let method_name = &method.name;
        let type_ = method.owner;
        let type_name = self.symbol_name(type_);
        member(ident_from_str(type_name).into(), method_name).into()
    }

    /// ```js
    /// Enum.Variant
    /// ```
    fn handle_variant_callee(&mut self, v: VariantSymbolId) -> swc::Expr {
        let variant = self.symbols.get(v);
        let enum_ = variant.owner;
        let enum_name = self.symbol_name(enum_);
        let variant_name = &variant.name;
        member(ident_from_str(enum_name).into(), variant_name).into()
    }

    fn handle_identifier_callee(&mut self, s: SymbolId) -> swc::Expr {
        let name = self.symbols.get_symbol(s).name();
        ident_from_str(name).into()
    }

    fn handle_call_args(&mut self, args: Vec<ir::Expression>) -> (Vec<swc::Stmt>, Vec<swc::Expr>) {
        let args_results = args
            .into_iter()
            .map(|a| self.handle_expression(a))
            .collect::<Vec<_>>();
        self.extract_necessary(args_results)
    }
}
