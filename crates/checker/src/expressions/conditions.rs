use tine_ast as ast;
use tine_common::{diagnostics::DiagnosticKind, locations::Locatable};
use tine_ir::{self as ir, Typed};
use tine_types::{store::TypeStore, types};

use crate::TypeChecker;

impl TypeChecker {
    pub fn visit_if_expression(&mut self, node: ast::IfExpression) -> Option<ir::IfExpression> {
        let condition = node.condition.and_then(|c| self.visit_condition(*c));
        let consequent = self.visit_if_consequent(node.consequent);
        let ty = consequent.as_ref().map(|c| c.ty);

        let (alternate, ty) = if let Some(alternate) = node.alternate {
            let Some(alternate) = self.visit_alternate(*alternate, ty) else {
                return None;
            };
            (Some(alternate), ty?)
        } else {
            (None, self.types.to_option(ty?))
        };

        let Some(condition) = condition else {
            return None;
        };
        let Some(consequent) = consequent else {
            return None;
        };

        Some(ir::IfExpression {
            loc: node.loc,
            condition: Box::new(condition),
            consequent,
            alternate,
            ty,
        })
    }

    pub fn visit_condition(&mut self, node: ast::Expression) -> Option<ir::Expression> {
        let Some(condition) = self.visit_expression(node) else {
            return None;
        };
        let condition_type = condition.ty();
        if condition_type != TypeStore::BOOLEAN && condition_type != TypeStore::UNKNOWN {
            let error = DiagnosticKind::InvalidCondition {
                type_name: self.types.display(condition_type),
            };
            self.error(error, condition.loc());
        }
        Some(condition)
    }

    fn visit_if_consequent(
        &mut self,
        consequent: Option<ast::BlockExpression>,
    ) -> Option<ir::Block> {
        let mut self_ = self.with_local_scope();
        Some(self_.visit_block_expression(consequent?))
    }

    pub fn visit_if_decl_expression(
        &mut self,
        node: ast::IfPatExpression,
    ) -> Option<ir::IfExpression> {
        self.error(DiagnosticKind::NotImplemented, node.loc);
        return None;
    }

    fn visit_alternate(
        &mut self,
        alternate: ast::Alternate,
        expected: Option<types::TypeId>,
    ) -> Option<ir::Block> {
        let alternate = match alternate {
            ast::Alternate::Block(b) => Some(self.visit_block_expression(b)),
            ast::Alternate::If(i) => self
                .visit_if_expression(i)
                .map(|e| ir::Expression::If(e).into()),
            ast::Alternate::IfDecl(i) => self
                .visit_if_decl_expression(i)
                .map(|e| ir::Expression::If(e).into()),
        }?;
        if let Some(expected) = expected {
            if !self.can_be_coerced_into(alternate.ty, expected, true) {
                let error = DiagnosticKind::MismatchedBranchTypes {
                    expected: self.types.display(expected),
                    got: self.types.display(alternate.ty),
                };
                self.error(error, alternate.loc);
            }
        }
        Some(alternate)
    }
}

#[cfg(test)]
mod tests {
    use tine_common::locations::Location;

    use super::*;

    fn visit_if_expression(node: ast::IfExpression) -> (types::TypeId, TypeChecker) {
        let mut checker = TypeChecker::new();
        let ty = checker
            .visit_if_expression(node)
            .map_or(TypeStore::UNKNOWN, |e| e.ty);
        (ty, checker)
    }

    fn mock_condition() -> ast::Expression {
        ast::Expression::BooleanLiteral(ast::BooleanLiteral {
            loc: Location::dummy(),
            value: true,
        })
    }
    fn mock_bad_condition() -> ast::Expression {
        ast::Expression::IntLiteral(ast::IntLiteral {
            loc: Location::dummy(),
            value: 0,
        })
    }

    fn int_block_expression() -> ast::BlockExpression {
        ast::BlockExpression {
            loc: Location::dummy(),
            statements: vec![ast::Statement::Expression(ast::ExpressionStatement {
                expression: Box::new(ast::Expression::IntLiteral(ast::IntLiteral {
                    loc: Location::dummy(),
                    value: 1,
                })),
            })],
        }
    }
    fn bool_block_expression() -> ast::BlockExpression {
        ast::BlockExpression {
            loc: Location::dummy(),
            statements: vec![ast::Statement::Expression(ast::ExpressionStatement {
                expression: Box::new(ast::Expression::BooleanLiteral(ast::BooleanLiteral {
                    loc: Location::dummy(),
                    value: true,
                })),
            })],
        }
    }

    #[test]
    fn test_visit_if_expression() {
        let node = ast::IfExpression {
            loc: Location::dummy(),
            condition: Some(Box::new(mock_condition())),
            consequent: Some(int_block_expression()),
            alternate: None,
        };
        let (ty, mut checker) = visit_if_expression(node);
        assert_eq!(checker.diagnostics.len(), 0);
        assert_eq!(ty, checker.types.to_option(TypeStore::INTEGER));
    }

    #[test]
    fn test_visit_if_expression_with_bad_condition() {
        let node = ast::IfExpression {
            loc: Location::dummy(),
            condition: Some(Box::new(mock_bad_condition())),
            consequent: Some(int_block_expression()),
            alternate: None,
        };
        let (_, checker) = visit_if_expression(node);
        assert_eq!(checker.diagnostics.len(), 1);
        assert!(matches!(
            &checker.diagnostics[&0][0].kind,
            DiagnosticKind::InvalidCondition { .. }
        ));
    }

    #[test]
    fn test_visit_if_expression_with_alternate() {
        let node = ast::IfExpression {
            loc: Location::dummy(),
            condition: Some(Box::new(mock_condition())),
            consequent: Some(int_block_expression()),
            alternate: Some(Box::new(int_block_expression().into())),
        };
        let (ty, checker) = visit_if_expression(node);
        assert_eq!(checker.diagnostics.len(), 0);
        assert_eq!(ty, TypeStore::INTEGER);
    }

    #[test]
    fn test_visit_if_expression_with_alternate_mismatch() {
        let node = ast::IfExpression {
            loc: Location::dummy(),
            condition: Some(Box::new(mock_condition())),
            consequent: Some(int_block_expression()),
            alternate: Some(Box::new(bool_block_expression().into())),
        };
        let (_, checker) = visit_if_expression(node);
        assert_eq!(checker.diagnostics.len(), 1);
        assert!(matches!(
            &checker.diagnostics[&0][0].kind,
            DiagnosticKind::MismatchedBranchTypes { .. }
        ))
    }
}
