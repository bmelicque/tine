use std::sync::atomic::{AtomicUsize, Ordering};

use tine_ast as ast;
use tine_common::{
    diagnostics::DiagnosticKind,
    locations::{Locatable, Location},
};
use tine_ir::{self as ir, Typed};
use tine_symbols::symbols::*;
use tine_types::types;

use crate::{
    type_checker::{Scope, ScopeGuard},
    TypeChecker,
};

impl TypeChecker {
    /// Create a local scope containing the given type params, then run the
    /// `visit` function inside that scope.
    pub fn with_type_params2(
        &mut self,
        params: &Option<Vec<ast::Identifier>>,
    ) -> (ScopeGuard<'_>, Vec<types::TypeParam>) {
        self.scopes.push(Scope::new());
        let params = match &params {
            Some(params) => params,
            None => &vec![],
        };
        let mut param_types = Vec::new();
        for param in params {
            let ty = self.declare_type_param(param.clone(), None);
            param_types.push(ty);
        }
        (ScopeGuard::new(self), param_types)
    }

    /// Create a local scope containing the given type params, then run the
    /// `visit` function inside that scope.
    pub fn with_type_params<F, R>(
        &mut self,
        params: &Option<Vec<ast::Identifier>>,
        visit: F,
    ) -> (R, Vec<types::TypeParam>)
    where
        F: FnOnce(&mut Self, &[types::TypeParam]) -> R,
    {
        let params = match &params {
            Some(params) => params,
            None => &vec![],
        };
        self.with_scope(|checker| {
            let mut param_types = Vec::new();
            for param in params {
                let ty = checker.declare_type_param(param.clone(), None);
                param_types.push(ty);
            }
            (visit(checker, &param_types), param_types)
        })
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

    pub fn make_temp_variable(
        &mut self,
        at: Location,
        value: &ir::Expression,
    ) -> (ir::Identifier, VariableSymbolId) {
        let ty = value.ty();
        let symbol = self.make_temp_variable_with_type(at, value, ty);
        let node = ir::Identifier {
            loc: at,
            symbol: symbol.into(),
            ty,
        };
        (node, symbol)
    }
    pub fn make_temp_variable_with_type(
        &mut self,
        at: Location,
        value: &ir::Expression,
        ty: types::TypeId,
    ) -> VariableSymbolId {
        let name = format!("${}", generate_id());
        let dependencies = self
            .dependencies(value)
            .filter_map(|i| i.symbol.as_variable())
            .collect();
        self.symbols.insert::<VariableSymbolId>(VariableSymbol {
            name,
            ty,
            defined_at: at,
            dependencies,
            ..Default::default()
        })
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

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn generate_id() -> usize {
    COUNTER.fetch_add(1, Ordering::Relaxed)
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
pub struct Ast;

#[cfg(test)]
impl Ast {
    pub fn boolean(value: bool) -> ast::BooleanLiteral {
        ast::BooleanLiteral {
            loc: Location::dummy(),
            value,
        }
    }

    pub fn identifier(name: &str) -> ast::Identifier {
        ast::Identifier::new(name.to_string(), Location::dummy())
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
}
