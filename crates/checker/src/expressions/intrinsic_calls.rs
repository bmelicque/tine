use tine_ast as ast;
use tine_ir as ir;
use tine_symbols::symbols::*;
use tine_types::types;

use crate::TypeChecker;

impl TypeChecker {
    pub fn visit_intrinsic_call(&mut self, node: ast::IntrinsicCall) -> ir::IntrinsicCall {
        let name = node.name.as_str();
        let callee = self.find_intrinsic_callee_symbol(name);
        let ty = self.get_intrinsic_call_type(callee);
        let args = self.visit_intrinsic_call_args(node.args);

        ir::IntrinsicCall {
            loc: node.loc,
            callee,
            args,
            ty,
        }
    }

    fn find_intrinsic_callee_symbol(&self, name: &str) -> FunctionSymbolId {
        let symbol = self
            .symbols
            .find_id::<FunctionSymbolId, _>(|s| &s.name == name)
            .expect(&format!("intrinsic call to unknown '{}' function", name));
        debug_assert_eq!(self.symbols.get(symbol).defined_at.module(), 0);
        symbol
    }

    fn get_intrinsic_call_type(&self, symbol: FunctionSymbolId) -> types::TypeId {
        let symbol = self.symbols.get(symbol);
        let type_ = self.resolve(symbol.ty);
        let function = type_.as_function().unwrap();
        function.return_type
    }

    fn visit_intrinsic_call_args(&mut self, args: Vec<ast::Expression>) -> Vec<ir::Expression> {
        args.into_iter()
            .map(|e| self.visit_expression(e))
            .collect::<Option<Vec<_>>>()
            .expect("got invalid expression(s)")
    }
}
