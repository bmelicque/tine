use tine_ast as ast;
use tine_common::locations::Locatable;
use tine_ir::{self as ir, Typed};
use tine_types::types;

use crate::{substitutions::Substitutions, TypeChecker};

impl TypeChecker {
    pub fn visit_variable_declaration(
        &mut self,
        node: ast::VariableDeclaration,
    ) -> Option<ir::VariableDeclaration> {
        let hint = self.visit_type_hint(node.annotation);
        let value = self.visit_init_value(node.value, hint)?;
        let ty = hint.unwrap_or(value.ty());

        let pattern = self.visit_pattern(node.pattern?, &value, ty, node.public)?;

        if !self.check_exhaustiveness(vec![&pattern], pattern.loc()) {
            return None;
        }
        Some(ir::VariableDeclaration {
            loc: node.loc,
            pattern,
            value,
        })
    }

    fn visit_type_hint(&mut self, annotation: Option<ast::Type>) -> Option<types::TypeId> {
        let annotation = annotation?;
        let hint = self.visit_type(annotation);
        let hint = self.instantiate(hint, vec![]);
        let hint = self.infer(hint);
        hint
    }

    fn visit_init_value(
        &mut self,
        value: Option<ast::Expression>,
        hint: Option<types::TypeId>,
    ) -> Option<ir::Expression> {
        let value = value?;
        let loc = value.loc();
        let mut subs = Substitutions::new();
        let value = match hint {
            Some(ty) => {
                let ty = self.instantiate_type_hint(ty);
                self.check_expression_against(value, ty, &mut subs)?
            }
            None => self.visit_expression(value)?,
        };
        self.errors(subs.produce_diagnostics(&self.types), loc);
        Some(value)
    }

    fn instantiate_type_hint(&mut self, ty: types::TypeId) -> types::TypeId {
        let (ty, args) = match self.resolve(ty) {
            types::Type::Ref(r) => (r.target, r.args),
            _ => (ty, vec![]),
        };
        self.instantiate(ty, args)
    }
}

#[cfg(test)]
mod tests {
    use tine_common::{diagnostics::DiagnosticKind, locations::Location};
    use tine_types::store::TypeStore;

    use super::*;

    fn visit_variable_declaration(node: ast::VariableDeclaration) -> TypeChecker {
        let mut tc = TypeChecker::new();
        tc.visit_variable_declaration(node);
        tc
    }

    #[test]
    fn test_variable_declaration() {
        let node = ast::VariableDeclaration {
            mutable: true,
            pattern: Some(ast::Pattern::Identifier(ast::IdentifierPattern {
                loc: Location::dummy(),
                mutable: true,
                identifier: ast::Identifier::new("a".to_string(), Location::dummy()),
            })),
            value: Some(ast::Expression::IntLiteral(ast::IntLiteral {
                value: 1,
                loc: Location::dummy(),
            })),
            ..Default::default()
        };
        let mut tc = visit_variable_declaration(node);
        let symbol = tc
            .current_scope()
            .lookup("a")
            .map(|id| tc.symbols.get_symbol(id));
        match symbol {
            Some(symbol) => {
                assert_eq!(symbol.ty(), TypeStore::INTEGER);
            }
            None => {
                panic!("symbol not found")
            }
        }
    }

    #[test]
    fn test_constant_declaration() {
        let node = ast::VariableDeclaration {
            pattern: Some(ast::Pattern::Identifier(
                ast::Identifier::new("a".to_string(), Location::dummy()).into(),
            )),
            value: Some(ast::Expression::IntLiteral(ast::IntLiteral::new(
                1,
                Location::dummy(),
            ))),
            ..Default::default()
        };
        let mut tc = visit_variable_declaration(node);
        let symbol = tc
            .current_scope()
            .lookup("a")
            .map(|id| tc.symbols.get_symbol(id));
        match symbol {
            Some(symbol) => {
                assert_eq!(symbol.ty(), TypeStore::INTEGER);
            }
            None => {
                panic!("symbol not found")
            }
        }
    }

    #[test]
    fn test_dollar_declaration() {
        let node = ast::VariableDeclaration {
            pattern: Some(ast::Pattern::Identifier(
                ast::Identifier::new("computed$".to_string(), Location::dummy()).into(),
            )),
            value: Some(ast::Expression::IntLiteral(ast::IntLiteral {
                value: 1,
                loc: Location::dummy(),
            })),
            ..Default::default()
        };
        let tc = visit_variable_declaration(node);
        assert_eq!(tc.diagnostics.len(), 1);
        assert_eq!(
            tc.diagnostics[&0][0].kind,
            DiagnosticKind::InvalidIdentifierDollar
        );
    }
}
