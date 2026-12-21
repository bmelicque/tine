use swc_ecma_ast as swc;
use tine_checker::substitutions::Substitutions;
use tine_ir as ir;
use tine_symbols::symbols::*;
use tine_types::types;

use crate::codegen::{expressions::ExpressionResult, utils::safe_ident_from_str, CodeGenerator};

impl CodeGenerator<'_, '_> {
    pub fn handle_simple_struct(&mut self, node: ir::StructExpression) -> ExpressionResult {
        let constructor_name = self.make_constructor(node.ty, node.constructor.1.into());
        let expected_members = &self.symbols.get(node.constructor.1).members;
        let (prelim_stmts, args) = self.handle_struct_like_body(node, expected_members);
        let expr = swc::Expr::New(swc::NewExpr {
            callee: Box::new(constructor_name),
            args: Some(args.into_iter().map(Into::into).collect()),
            ..Default::default()
        });

        ExpressionResult { prelim_stmts, expr }
    }

    fn handle_struct_like_body(
        &mut self,
        node: ir::StructExpression,
        expected: &[MemberSymbolId],
    ) -> (Vec<swc::Stmt>, Vec<swc::Expr>) {
        let mut order = expected
            .into_iter()
            .map(|s| {
                let name = self.symbol_name(*s);
                node.fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| &self.symbols.get(f.name.1).name == name)
                    .unwrap()
                    .0
            })
            .collect::<Vec<_>>();

        let results = node
            .fields
            .into_iter()
            .map(|field| self.handle_expression(field.value))
            .collect::<Vec<_>>();
        let (prelim, mut args) = self.extract_all(results);

        for i in 0..args.len() {
            while order[i] != i {
                let next = order[i];
                args.swap(i, next);
                order.swap(i, next);
            }
        }
        (prelim, args)
    }

    pub fn make_constructor(&self, expr_ty: types::TypeId, constructor: TypeSymbolId) -> swc::Expr {
        let type_args = match self.types.get(expr_ty) {
            types::Type::Ref(r) => &r.own_args,
            _ => &vec![],
        };
        let constructor_type = self.symbol_type_id(constructor);
        let params = match self.types.get(constructor_type).as_params() {
            Some(p) => p.to_vec(),
            None => vec![],
        };
        let ty_args = Substitutions::with_initial(&params, type_args).into();

        let methods = match constructor {
            TypeSymbolId::Enum(s) => &self.symbols.get(s).methods,
            TypeSymbolId::Struct(s) => &self.symbols.get(s).methods,
            _ => panic!(),
        };

        let concrete_exists = methods
            .into_iter()
            .any(|m| self.symbols.get(*m).owner_args == ty_args);

        if concrete_exists {
            self.generate_constructor_name(constructor.into(), &ty_args)
        } else {
            let name = self.symbol_name(constructor);
            swc::Expr::Ident(safe_ident_from_str(name))
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::codegen::utils::mock_generator;

    use super::*;

    #[test]
    fn test_make_constructor() {
        let gen = mock_generator();

        let map_symbol = gen
            .symbols
            .find_id::<StructSymbolId, _>(|s| s.name == "Map")
            .expect("expected `Map` symbol to exist in table");

        let map_type = gen.symbol_type_id(map_symbol);

        let constructor = gen.make_constructor(map_type, map_symbol.into());
        let constructor = constructor.ident().expect("expected an identifier");
        assert_eq!(constructor.sym.as_str(), "Map");
    }
}
