use swc_ecma_ast as swc;
use tine_ir as ir;
use tine_symbols::symbols::*;

use crate::{
    codegen::{
        expressions::ExpressionResult,
        utils::{call, member, safe_ident_from_str},
        wellknown::CallTransformer,
        CodeGenerator,
    },
    ownership_analyser::OwnershipAction,
};

impl CodeGenerator<'_, '_> {
    pub fn handle_call(&mut self, node: ir::CallExpression) -> ExpressionResult {
        if let Some(transformer) = self.as_well_known_call(&node) {
            return transformer(self, node);
        }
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

    fn as_well_known_call(&mut self, node: &ir::CallExpression) -> Option<&CallTransformer> {
        let ident = node.callee.as_ref().as_identifier()?;
        self.wellknown.calls.get(&ident.symbol)
    }

    fn handle_callee(&mut self, callee: ir::Expression) -> ExpressionResult {
        match callee {
            ir::Expression::Identifier(ident) => self.handle_callee_symbol(ident).into(),
            _ => self.handle_expression(callee),
        }
    }

    fn handle_callee_symbol(&mut self, ident: ir::Identifier) -> swc::Expr {
        if let Some(wk) = self.wellknown.identifiers.get(&ident.symbol) {
            return wk(self, ident);
        }

        match ident.symbol {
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
        let type_expr = self.symbol_to_expr(type_.into());
        member(type_expr, method_name).into()
    }

    /// ```js
    /// Enum.Variant
    /// ```
    fn handle_variant_callee(&mut self, v: VariantSymbolId) -> swc::Expr {
        let variant = self.symbols.get(v);
        let variant_name = &variant.name;
        let enum_ = variant.owner;
        let enum_expr = self.symbol_to_expr(enum_.into());
        member(enum_expr, variant_name).into()
    }

    fn handle_identifier_callee(&mut self, s: SymbolId) -> swc::Expr {
        let name = self.symbols.get_symbol(s).name();
        safe_ident_from_str(name).into()
    }

    fn handle_call_args(&mut self, args: Vec<ir::Expression>) -> (Vec<swc::Stmt>, Vec<swc::Expr>) {
        let args_results = args
            .into_iter()
            .map(|a| self.handle_expression(a))
            .collect::<Vec<_>>();
        self.extract_necessary(args_results)
    }
}
