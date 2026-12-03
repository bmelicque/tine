use tine_ast as ast;
use tine_common::diagnostics::DiagnosticKind;
use tine_types::types::{self, GenericDef};

use crate::TypeChecker;

impl TypeChecker {
    pub fn check_duplicate_identifier(&mut self, ident: &ast::Identifier) -> bool {
        if !self.current_scope().has(ident.as_str()) {
            return false;
        }
        let name = ident.text.clone();
        let error = DiagnosticKind::DuplicateIdentifier { name };
        self.error(error, ident.loc);
        true
    }

    pub fn declare_temporary_type(
        &mut self,
        ident: &ast::Identifier,
        params: &[types::TypeParam],
    ) -> types::TypeId {
        let param = self.declare_type_param(ident.clone(), None);
        self.types.overwrite(
            param.id,
            GenericDef {
                def: param.id,
                params: params.to_vec(),
            },
        );
        param.id
    }

    pub fn visit_param_binders(
        &mut self,
        binders: Option<Vec<ast::ParamBinder>>,
    ) -> Vec<types::TypeParam> {
        let Some(binders) = binders else {
            return vec![];
        };

        binders
            .into_iter()
            .map(|binder| self.visit_param_binder(binder, None))
            .collect()
    }

    pub fn visit_param_binder(
        &mut self,
        binder: ast::ParamBinder,
        extra: Option<Vec<types::TypeId>>,
    ) -> types::TypeParam {
        self.check_duplicate_identifier(&binder.param);
        let constraints = self.visit_binder_constraints(binder.constraints);
        let constraints = match (constraints, extra) {
            (Some(mut a), Some(b)) => {
                a.extend(b);
                Some(a)
            }
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        };
        self.declare_type_param(binder.param, constraints)
    }

    fn visit_binder_constraints(
        &mut self,
        constraints: Option<Vec<ast::Identifier>>,
    ) -> Option<Vec<types::TypeId>> {
        constraints?
            .into_iter()
            .filter_map(|c| self.visit_binder_constraint(c))
            .collect::<Vec<_>>()
            .into()
    }

    fn visit_binder_constraint(&mut self, constraint: ast::Identifier) -> Option<types::TypeId> {
        let loc = constraint.loc;
        let type_ = self.visit_named_type(constraint.into());
        match self.trait_id(type_) {
            Ok(t) => t,
            Err(kind) => {
                self.error(kind, loc);
                None
            }
        }
    }
}
