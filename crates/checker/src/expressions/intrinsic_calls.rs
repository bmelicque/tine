use tine_ast as ast;
use tine_ir as ir;
use tine_symbols::symbols::*;

use crate::TypeChecker;

impl TypeChecker {
    pub fn visit_intrinsic_call(&mut self, node: ast::IntrinsicCall) -> ir::IntrinsicCall {
        let name = node.name.as_str();
        let callee = self.find_intrinsic_callee_symbol(name);
        let type_ = {
            let def = self.symbol_type_id(callee);
            self.types.instantiate(def, &[])
        };
        let monomorphized = {
            let ty = self.types.monomorphize(type_);
            self.resolve(ty).as_function().unwrap().clone()
        };
        let args = self.check_arguments(node.args, &monomorphized.params, node.loc);
        let ty = self.get_return_type(type_, monomorphized, node.loc);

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
}
