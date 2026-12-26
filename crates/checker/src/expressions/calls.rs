use tine_ast as ast;
use tine_common::{
    diagnostics::DiagnosticKind,
    locations::{Locatable, Location},
};
use tine_ir::{self as ir, Typed};
use tine_types::{store::TypeStore, types};

use crate::TypeChecker;

const COMPUTED_ARG_COUNT: usize = 1;

impl TypeChecker {
    pub fn visit_call_expression(&mut self, node: ast::CallExpression) -> Option<ir::Expression> {
        if is_computed_call(node.callee.as_deref()) {
            return self.visit_call_to_computed(node).map(Into::into);
        }

        let callee = self.visit_callee(node.callee.map(|c| *c))?;
        let monomorphized_callee = match self.check_callee_type(callee.ty()) {
            Ok(Some(f)) => f,
            Ok(None) => {
                self.fallback_check_args(node.args);
                return None;
            }
            Err(kind) => {
                self.error(kind, callee.loc());
                self.fallback_check_args(node.args);
                return None;
            }
        };

        let args = self.check_arguments(node.args, &monomorphized_callee.params, node.loc);
        let ty = self.get_return_type(callee.ty(), monomorphized_callee, node.loc);

        match callee {
            ir::Expression::Method(mut m) if m.args.is_none() => {
                m.args = Some(args);
                m.ty = ty;
                Some(m.into())
            }
            callee => Some(ir::Expression::Call(ir::CallExpression {
                loc: node.loc,
                callee: Box::new(callee),
                args,
                ty,
            })),
        }
    }

    fn visit_callee(&mut self, callee: Option<ast::Expression>) -> Option<ir::Expression> {
        match callee? {
            ast::Expression::Path(p) => self.visit_path_expression(p, super::PathContext::Call),
            expr => self.visit_expression(expr),
        }
    }

    /// Check the type of the callee to make sure it is indeed callable.
    ///
    /// If everything's ok, returns the monomorphized type of the callee.
    fn check_callee_type(
        &mut self,
        callee: types::TypeId,
    ) -> Result<Option<types::FunctionType>, DiagnosticKind> {
        use types::Type::*;
        let callee = self.types.monomorphize(callee);
        match self.resolve(callee) {
            Function(f) => Ok(Some(f)),
            Unknown => Ok(None),
            _ => Err(DiagnosticKind::NotCallable {
                type_name: self.types.display(callee),
            }),
        }
    }

    pub fn check_arguments(
        &mut self,
        args: Vec<ast::Expression>,
        params: &[types::TypeId],
        node_loc: Location,
    ) -> Vec<ir::Expression> {
        if args.len() != params.len() {
            let error = DiagnosticKind::ArgumentCountMismatch {
                expected: params.len(),
                got: args.len(),
            };
            self.error(error, node_loc);
        }

        params
            .iter()
            .zip(args)
            .filter_map(|(param, arg)| self.check_argument(arg, *param))
            .collect()
    }

    fn check_argument(
        &mut self,
        arg: ast::Expression,
        param: types::TypeId,
    ) -> Option<ir::Expression> {
        let loc = arg.loc();
        let arg = self.visit_expression(arg)?;
        let arg_type = self.types.monomorphize(arg.ty());
        if self.types.unify(arg_type, param).is_err() {
            let kind = DiagnosticKind::MismatchedTypes {
                left_name: self.types.display(param),
                right_name: self.types.display(arg.ty()),
            };
            self.error(kind, loc);
        }
        Some(arg)
    }

    pub fn get_return_type(
        &mut self,
        instantiated_callee: types::TypeId,
        monomorphized_callee: types::FunctionType,
        error_loc: Location,
    ) -> types::TypeId {
        let instantiated_return_type = self.types.instantiate_return_type(instantiated_callee);
        let monomorphized_return_type = self.types.monomorphize(instantiated_return_type);
        let cannot_unify = self
            .types
            .unify(monomorphized_callee.return_type, monomorphized_return_type)
            .is_err();
        if cannot_unify {
            self.error(DiagnosticKind::CannotInferType, error_loc);
            return TypeStore::UNKNOWN;
        }

        match self.types.infer(instantiated_return_type) {
            Ok(ty) => ty,
            Err(()) => {
                self.error(DiagnosticKind::CannotInferType, error_loc);
                TypeStore::UNKNOWN
            }
        }
    }

    /// Check the args like regular expressions.
    ///
    /// Used when callee visit has failed and call visit exits early, so args
    /// can still be checked.
    fn fallback_check_args(&mut self, args: Vec<ast::Expression>) {
        for arg in args {
            self.visit_expression(arg);
        }
    }

    fn visit_call_to_computed(&mut self, node: ast::CallExpression) -> Option<ir::CallExpression> {
        let callee = node.callee.and_then(|e| self.visit_expression(*e))?;

        if node.args.len() != COMPUTED_ARG_COUNT {
            let expected = COMPUTED_ARG_COUNT;
            let got = node.args.len();
            let error = DiagnosticKind::ArgumentCountMismatch { expected, got };
            self.error(error, node.loc);
            return None;
        }

        // Unwrapping is safe because length has been check above.
        let arg = node.args.into_iter().next().unwrap();
        let arg = self.visit_expression(arg)?;

        let deps = self.reactive_dependencies(&arg);
        if deps.len() == 0 {
            self.error(DiagnosticKind::NonReactiveExpression, node.loc);
        }
        Some(self.build_computed(callee, arg, deps))
    }

    pub fn build_computed(
        &mut self,
        callee: ir::Expression,
        arg: ir::Expression,
        deps: Vec<ir::Identifier>,
    ) -> ir::CallExpression {
        let dependency_array = ir::Expression::Tuple(ir::TupleExpression {
            loc: arg.loc(),
            ty: self.intern(types::TupleType {
                elements: deps.iter().map(|e| e.ty).collect(),
                ..Default::default()
            }),
            elements: deps.into_iter().map(Into::into).collect(),
        });

        let return_type = self.types.to_listener(arg.ty());

        let arg = ir::FunctionExpression {
            ty: self.intern(types::FunctionType {
                return_type: arg.ty(),
                ..Default::default()
            }),
            loc: arg.loc(),
            name: None,
            params: vec![],
            body: ir::Block {
                ty: arg.ty(),
                loc: arg.loc(),
                statements: vec![ir::Statement::Return(ir::ReturnStatement {
                    loc: arg.loc(),
                    expression: Some(Box::new(arg)),
                })],
            },
        };

        ir::CallExpression {
            loc: arg.loc,
            callee: Box::new(callee),
            args: vec![arg.into(), dependency_array.into()],
            ty: return_type,
        }
    }
}

fn is_computed_call(node: Option<&ast::Expression>) -> bool {
    use ast::Expression::*;
    match node {
        Some(Identifier(id)) => id.as_str() == "computed$",
        Some(Path(path)) => path.len() == 1 && path.segments[0].ident.as_str() == "computed$",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use tine_types::types::{Type, TypeRef};

    use crate::utils::Ast;

    use super::*;

    #[test]
    fn test_variant_call() {
        let mut tc = TypeChecker::new();

        let node = Ast::call(
            Ast::path_expression(vec![
                Ast::path_segment("Option", None),
                Ast::path_segment("Some", None),
            ]),
            vec![Ast::int(42)],
        );

        let result = tc
            .visit_call_expression(node)
            .expect("expected type check to be ok");

        let result_type = tc.resolve(result.ty());
        assert_eq!(
            result_type,
            Type::Ref(TypeRef {
                target: tc.types.well_known("Option"),
                own_args: vec![TypeStore::INTEGER],
                ..Default::default()
            }),
        );
    }
}
