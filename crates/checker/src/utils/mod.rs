pub mod insert;

use tine_ast as ast;
use tine_common::{diagnostics::DiagnosticKind, locations::Locatable};
use tine_ir as ir;
use tine_symbols::symbols::*;
use tine_types::types;

use crate::{
    type_checker::scope::{Scope, ScopeGuard},
    TypeChecker,
};

impl TypeChecker {
    /// Create a local scope containing the given type params, then run the
    /// `visit` function inside that scope.
    pub fn with_type_params(
        &mut self,
        params: Option<Vec<ast::ParamBinder>>,
    ) -> (ScopeGuard<'_>, Vec<types::TypeParam>) {
        self.scopes.push(Scope::new());
        let param_types = self.visit_param_binders(params);
        (ScopeGuard::new(self), param_types)
    }

    pub fn declare_type_param(
        &mut self,
        param: ast::Identifier,
        constraints: Option<Vec<types::TypeId>>,
    ) -> types::TypeParam {
        let name = param.text;
        let ty = self.add_constrained_type_param(name.clone(), constraints);
        let id = self.symbols.insert::<TypeAliasSymbolId>(TypeAliasSymbol {
            name: name.clone(),
            ty: ty.id,
            defined_at: param.loc,
            ..Default::default()
        });
        self.current_scope().bind(name.clone(), id.into());
        self.types.add_alias(ty.id, name);
        ty
    }

    pub fn trait_id(&self, type_: types::TypeId) -> Result<Option<types::TypeId>, DiagnosticKind> {
        let (unwrapped, _) = self.unwrap_type(type_);
        match self.resolve(unwrapped) {
            types::Type::Trait(_) => Ok(Some(type_)),
            types::Type::Unknown => Ok(None),
            _ => Err(DiagnosticKind::ExpectedTrait),
        }
    }
}

pub fn return_last(body: &mut ir::Block) {
    let Some(last) = body.statements.pop() else {
        return;
    };
    let last = match last {
        ir::Statement::Expression(e) => ir::Statement::Return(ir::ReturnStatement {
            loc: e.loc(),
            expression: Some(Box::new(e)),
        }),
        _ => last,
    };
    body.statements.push(last);
}

#[cfg(test)]
use tine_common::locations::Location;

#[cfg(test)]
pub struct Ast;

#[cfg(test)]
impl Ast {
    pub fn boolean(value: bool) -> ast::BooleanLiteral {
        ast::BooleanLiteral {
            loc: Location::dummy(),
            value,
        }
    }

    pub fn call<C, A>(callee: C, args: Vec<A>) -> ast::CallExpression
    where
        C: Into<ast::Expression>,
        A: Into<ast::Expression>,
    {
        ast::CallExpression {
            loc: Location::dummy(),
            callee: Some(Box::new(callee.into())),
            type_args: None,
            args: args.into_iter().map(Into::into).collect(),
        }
    }

    pub fn function_def(
        docs: Option<ast::Docs>,
        public: bool,
        def: ast::FunctionExpression,
    ) -> ast::FunctionDefinition {
        ast::FunctionDefinition {
            loc: Location::dummy(),
            docs,
            public,
            definition: def,
        }
    }
    pub fn valid_named_function(
        name: ast::Identifier,
        params: Vec<ast::FunctionParam>,
        return_type: Option<tine_ast::Type>,
        body: ast::Expression,
    ) -> ast::FunctionExpression {
        ast::FunctionExpression {
            loc: Location::dummy(),
            name: Some(name),
            type_params: None,
            params: Some(ast::FunctionParams {
                loc: Location::dummy(),
                params,
            }),
            return_type,
            body: Some(Box::new(body)),
        }
    }

    pub fn identifier(name: &str) -> ast::Identifier {
        ast::Identifier::new(name.to_string(), Location::dummy())
    }

    pub fn int(value: i64) -> ast::IntLiteral {
        ast::IntLiteral::new(value, Location::dummy())
    }

    pub fn path_expression(segments: Vec<ast::PathSegment>) -> ast::PathExpression {
        ast::PathExpression {
            loc: Location::dummy(),
            force_internal: false,
            segments,
        }
    }

    pub fn path_segment(name: &str, args: Option<Vec<ast::Type>>) -> ast::PathSegment {
        ast::PathSegment {
            loc: Location::dummy(),
            ident: Ast::identifier(name),
            generic_args: args,
        }
    }

    pub fn struct_field(key: &str, value: Option<ast::Expression>) -> ast::StructExprField {
        ast::StructExprField {
            loc: Location::dummy(),
            key: Some(ast::StructExprFieldKey::Name(Ast::identifier(key))),
            value,
        }
    }

    pub fn type_ref(type_name: &str, args: Option<Vec<ast::Type>>) -> ast::NamedType {
        ast::NamedType {
            loc: Location::dummy(),
            name: Ast::identifier(type_name),
            args,
        }
    }

    pub fn variant(name: &str, body: Option<Vec<ast::Type>>) -> ast::VariantDefinition {
        let body = body.map(|body| ast::VariantBody {
            elements: body.into_iter().map(|e| (true, e)).collect(),
            ..Default::default()
        });
        ast::VariantDefinition {
            name: Some(Ast::identifier(name)),
            body,
            ..Default::default()
        }
    }
}
