use std::collections::VecDeque;

use tine_ast as ast;
use tine_common::{diagnostics::DiagnosticKind, locations::Location};
use tine_ir as ir;
use tine_symbols::symbols::*;
use tine_types::types;

use crate::TypeChecker;

impl TypeChecker {
    pub(super) fn assert_path_end(
        &mut self,
        segments: &VecDeque<ast::PathSegment>,
    ) -> Result<(), ()> {
        if segments.is_empty() {
            Ok(())
        } else {
            let member = segments[0].ident.as_str().to_string();
            let loc = segments[0].loc;
            self.error(DiagnosticKind::UnknownMember { member }, loc);
            Err(())
        }
    }

    pub(super) fn visit_first_segment_with_args(
        &mut self,
        segment: ast::PathSegment,
        sym: SymbolId,
    ) -> ir::Identifier {
        self.read_symbol(sym, segment.ident.loc);
        let expressed_type_args = segment
            .generic_args
            .unwrap_or(vec![])
            .into_iter()
            .map(|a| self.visit_type(a))
            .collect::<Vec<_>>();
        let ty = self.symbol_type_id(sym);
        let ty = self.types.instantiate(ty, &expressed_type_args);
        ir::Identifier {
            loc: segment.loc,
            ty,
            symbol: sym.into(),
        }
    }

    /// Visit a static method path, like `MyType.method.<Arg>`.
    ///
    /// The segment queue is expected to contain at least one element
    /// (the one containing the method's name).
    pub(super) fn visit_static_method_path(
        &mut self,
        host: TypeSymbolId,
        host_type: types::TypeId,
        mut segments: VecDeque<ast::PathSegment>,
    ) -> Option<ir::Expression> {
        let method_segment = segments.pop_front().unwrap();
        let method_name = method_segment.ident.as_str();
        let loc = method_segment.loc;
        self.assert_path_end(&segments).ok()?;

        let symbol = match self.find_method(host_type, method_name, is_static) {
            Some(Ok(symbol)) => self.handle_param_as_static_host(host, host_type, symbol, loc),
            Some(Err(kind)) => {
                self.error(kind, method_segment.loc);
                return None;
            }
            None => {
                let member = method_segment.ident.as_str().to_string();
                self.error(DiagnosticKind::UnknownMember { member }, loc);
                return None;
            }
        };

        let ty = self.symbol_type_id(symbol);
        let ty = self.types.instantiate_member(ty, host_type);
        let host_args = self.types.get_args(host_type);
        let ty = self.types.add_host_args(ty, &host_args);

        Some(ir::Expression::Identifier(ir::Identifier {
            ty,
            loc,
            symbol: symbol.into(),
        }))
    }

    fn handle_param_as_static_host(
        &mut self,
        host: TypeSymbolId,
        host_type: types::TypeId,
        method: MethodSymbolId,
        method_loc: Location,
    ) -> MethodSymbolId {
        let types::Type::Param(_) = self.resolve(host_type) else {
            self.read_symbol(method, method_loc);
            return method;
        };

        let mut symbol = self.symbols.get(method).clone();
        if symbol.owner != host {
            symbol.owner = host;
            self.symbols.insert::<MethodSymbolId>(symbol)
        } else {
            self.read_symbol(method, method_loc);
            method
        }
    }
}

fn is_static(method: &MethodSymbol) -> bool {
    method.receiver == MethodReceiverKind::Static
}

#[cfg(test)]
mod tests {
    use tine_ir::Typed;
    use tine_types::store::TypeStore;

    use crate::utils::Ast;

    use super::*;

    #[test]
    fn test_visit_static_method_path_with_host_params() {
        let mut tc = TypeChecker::new();
        let host_node = Ast::path_segment(
            "Map",
            Some(vec![
                Ast::identifier("str").into(),
                Ast::identifier("int").into(),
            ]),
        );
        let node = Ast::path_expression(vec![host_node, Ast::path_segment("new", None)]);

        let expression = tc
            .visit_path_expression(node, crate::PathContext::Call)
            .expect("expected an expresion");
        assert!(tc.diagnostics.is_empty());
        let type_ = tc
            .resolve(expression.ty())
            .as_ref()
            .cloned()
            .expect("expected a type ref");
        assert_eq!(type_.host_args.len(), 2);
        assert_eq!(type_.host_args[0].1, TypeStore::STRING);
        assert_eq!(type_.host_args[1].1, TypeStore::INTEGER);
        assert!(type_.own_args.is_empty());
    }
}
