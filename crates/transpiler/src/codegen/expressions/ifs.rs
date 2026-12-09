use crate::codegen::{
    expressions::{utils::assign_if_last_expressions, ExpressionResult},
    utils::{can_ifexpr_be_inlined, ident_to_declaration, undefined},
    CodeGenerator,
};
use swc_common::DUMMY_SP;
use swc_ecma_ast as swc;
use tine_ir as ir;

impl CodeGenerator<'_, '_> {
    pub fn handle_if_expression(&mut self, node: ir::IfExpression) -> ExpressionResult {
        if node.consequent.statements.len() == 0 && node.alternate.is_none() {
            undefined().into()
        } else if can_ifexpr_be_inlined(&node) {
            self.inlined_if(node).into()
        } else {
            self.extracted_if(node)
        }
    }

    fn inlined_if(&mut self, node: ir::IfExpression) -> swc::CondExpr {
        let test = Box::new(self.handle_expression(*node.condition).expr);
        let cons = Box::new(self.inlined_block(node.consequent));
        let alt = Box::new(
            node.alternate
                .map_or(self.none().into(), |alt| self.inlined_block(alt)),
        );

        swc::CondExpr {
            span: DUMMY_SP,
            test,
            cons,
            alt,
        }
    }

    fn extracted_if(&mut self, node: ir::IfExpression) -> ExpressionResult {
        let temp = self.get_temp_id();
        let decl = ident_to_declaration(temp.clone());
        let mut stmts = self.if_to_swc_stmt(node);
        match stmts.last_mut() {
            Some(swc::Stmt::If(i)) => assign_if_last_expressions(i, temp.clone()),
            _ => panic!(),
        }
        stmts.insert(0, decl);
        ExpressionResult {
            prelim_stmts: stmts,
            expr: temp.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use swc_ecma_ast as swc;
    use tine_checker::TypeChecker;
    use tine_common::{locations::Location, module_path::ModulePath};
    use tine_types::store::TypeStore;

    fn mock_expr() -> ir::Expression {
        ir::Expression::IntLiteral(ir::IntLiteral {
            value: 1,
            loc: Location::dummy(),
        })
    }

    fn mock_block() -> ir::Block {
        ir::Block {
            statements: vec![ir::Statement::Expression(mock_expr())],
            loc: Location::dummy(),
            ty: TypeStore::INTEGER,
        }
    }

    fn mock_if_expr(with_alt: bool) -> ir::IfExpression {
        ir::IfExpression {
            loc: Location::dummy(),
            condition: Box::new(mock_expr()),
            consequent: mock_block(),
            alternate: if with_alt { Some(mock_block()) } else { None },
            ty: TypeStore::UNKNOWN,
        }
    }

    fn mock_generator() -> CodeGenerator<'static, 'static> {
        let tc = TypeChecker::new();
        let (types, symbols) = tc.unbox();
        let types = Box::leak(Box::new(types));
        let symbols = Box::leak(Box::new(symbols));
        CodeGenerator::new(ModulePath::Virtual("".to_string()), types, symbols)
    }

    #[test]
    fn returns_undefined_for_empty_if() {
        let mut gen = mock_generator();
        let node = ir::IfExpression {
            loc: Location::dummy(),
            condition: Box::new(mock_expr()),
            consequent: ir::Block {
                loc: Location::dummy(),
                statements: vec![],
                ty: TypeStore::UNIT,
            },
            alternate: None,
            ty: TypeStore::UNKNOWN,
        };

        let result = gen.handle_if_expression(node).expr;
        match result {
            swc::Expr::Ident(ident) => {
                assert_eq!(ident.sym.to_string(), "undefined");
            }
            _ => panic!("Expected undefined identifier, got {:?}", result),
        }
    }

    #[test]
    fn generates_cond_expr_for_inlined_if() {
        let mut gen = mock_generator();
        let node = mock_if_expr(true);

        assert!(crate::codegen::utils::can_ifexpr_be_inlined(&node));

        let result = gen.handle_if_expression(node).expr;
        match result {
            swc::Expr::Cond(cond) => {
                assert!(matches!(*cond.test, swc::Expr::Lit(_)));
                assert!(matches!(*cond.cons, swc::Expr::Lit(_)));
                assert!(matches!(*cond.alt, swc::Expr::Call(_) | swc::Expr::Lit(_)));
            }
            _ => panic!("Expected CondExpr, got {:?}", result),
        }
    }

    #[test]
    fn generates_cond_expr_for_inlined_if_with_else() {
        let mut gen = mock_generator();
        let node = mock_if_expr(true);

        let result = gen.inlined_if(node);
        assert!(
            matches!(*result.alt, swc::Expr::Lit(_)),
            "got {:?}",
            result.alt
        );
    }
}
