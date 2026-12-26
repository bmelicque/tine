use std::collections::VecDeque;

use tine_ast as ast;
use tine_common::{diagnostics::DiagnosticKind, locations::Locatable};
use tine_ir::{self as ir, Typed};

use crate::TypeChecker;

impl TypeChecker {
    /// Visit a path that starts with a variable name, like a member expression
    /// or a method call.
    pub(super) fn visit_variable_path(
        &mut self,
        mut segments: VecDeque<ast::PathSegment>,
    ) -> Option<ir::Expression> {
        let first = segments.pop_front().unwrap();
        if first.generic_args.is_some() {
            self.error(DiagnosticKind::UnexpectedTypeParams, first.loc);
        }
        let mut expr = self.visit_identifier(first.ident)?.into();

        while let Some(segment) = segments.pop_front() {
            expr = self.visit_variable_path_segment(expr, segment)?;
        }

        Some(expr)
    }

    fn visit_variable_path_segment(
        &mut self,
        host: ir::Expression,
        segment: ast::PathSegment,
    ) -> Option<ir::Expression> {
        let ty = self.infer_deref(host.ty(), host.loc());
        let ident = segment.ident;
        let member_name = ident.as_str();

        // Try as field
        if let Some(sym) = self.find_field(ty, ident.as_str()) {
            let object_type = host.ty();
            let expr = self.visit_member_access(Some(host), object_type, ident, sym);
            return Some(expr.into());
        }

        // Try as method
        if let Some(result) = self.find_method(ty, member_name, |_| true) {
            let object_type = host.ty();
            return self.visit_method_access(Some(host), object_type, ident, result);
        }

        // Default to error
        let member = member_name.to_string();
        let error = DiagnosticKind::UnknownMember { member };
        self.error(error, segment.loc);

        None
    }
}

#[cfg(test)]
mod tests {
    use tine_symbols::symbols::*;
    use tine_types::{
        store::TypeStore,
        types::{FunctionType, StructField, StructType, Type, TypeId, TypeRef},
    };

    use crate::utils::Ast;

    use super::*;

    fn add_mock_struct(tc: &mut TypeChecker) -> TypeId {
        let id = tc.types.add_unique(StructType {
            fields: vec![StructField::new("field".into(), TypeStore::INTEGER)],
            ..Default::default()
        });
        tc.types.add_alias(id, "Mock".into());
        let owner = StructSymbol {
            name: "Mock".into(),
            ty: id,
            ..Default::default()
        };
        let member = MemberSymbol {
            name: "field".into(),
            ty: TypeStore::INTEGER,
            ..Default::default()
        };
        let method_type = tc.intern(FunctionType {
            return_type: TypeStore::INTEGER,
            ..Default::default()
        });
        let method = MethodSymbol {
            name: "method".into(),
            receiver: MethodReceiverKind::Immutable,
            ty: method_type,
            ..Default::default()
        };
        tc.insert_struct(owner, vec![member], vec![method]);
        id
    }

    fn add_mock_struct_generic(tc: &mut TypeChecker) -> TypeId {
        let param = tc.types.add_param("T".into(), None);

        let id = tc.types.add_unique(StructType {
            params: vec![param.clone()],
            fields: vec![StructField::new("field".into(), param.id)],
            ..Default::default()
        });
        tc.types.add_alias(id, "Mock".into());
        let owner = StructSymbol {
            name: "Mock".into(),
            ty: id,
            ..Default::default()
        };
        let member = MemberSymbol {
            name: "field".into(),
            ty: param.id,
            ..Default::default()
        };
        let method_type = tc.intern(FunctionType {
            return_type: param.id,
            ..Default::default()
        });
        let method = MethodSymbol {
            name: "method".into(),
            receiver: MethodReceiverKind::Immutable,
            ty: method_type,
            ..Default::default()
        };
        tc.insert_struct(owner, vec![member], vec![method]);
        id
    }

    fn add_mock_var(tc: &mut TypeChecker, ty: TypeId) {
        tc.insert::<VariableSymbolId>(VariableSymbol {
            name: "mock".into(),
            ty,
            ..Default::default()
        });
    }

    #[test]
    fn test_member_path_concrete() {
        let mut tc = TypeChecker::new();
        let ty = add_mock_struct(&mut tc);
        add_mock_var(&mut tc, ty);

        let node = Ast::path_expression(vec![
            Ast::path_segment("mock", None),
            Ast::path_segment("field", None),
        ]);

        let result = tc
            .visit_path_expression(node, crate::PathContext::Expr)
            .expect("expected expression");

        assert!(matches!(result, ir::Expression::Member(_)));
        assert_eq!(
            result.ty(),
            TypeStore::INTEGER,
            "expected an integer, found {:?}",
            tc.resolve(result.ty())
        );
    }

    #[test]
    fn test_member_path_generic() {
        let mut tc = TypeChecker::new();
        let ty = add_mock_struct_generic(&mut tc);
        let ty = tc.intern(TypeRef::new(ty, vec![TypeStore::INTEGER]));
        add_mock_var(&mut tc, ty);

        let node = Ast::path_expression(vec![
            Ast::path_segment("mock", None),
            Ast::path_segment("field", None),
        ]);

        let result = tc
            .visit_path_expression(node, crate::PathContext::Expr)
            .expect("expected expression");

        assert!(matches!(result, ir::Expression::Member(_)));
        let Type::Ref(ty) = tc.resolve(result.ty()) else {
            panic!("expected a ref, got {:?}", tc.resolve(result.ty()));
        };
        assert_eq!(ty.host_args[0].1, TypeStore::INTEGER);
    }

    #[test]
    fn test_method_path_concrete() {
        let mut tc = TypeChecker::new();
        let ty = add_mock_struct(&mut tc);
        add_mock_var(&mut tc, ty);

        let node = Ast::path_expression(vec![
            Ast::path_segment("mock", None),
            Ast::path_segment("method", None),
        ]);

        let result = tc
            .visit_path_expression(node, crate::PathContext::Call)
            .expect("expected expression");

        assert!(matches!(result, ir::Expression::Method(_)));
        let expected_type = Type::Function(FunctionType {
            return_type: TypeStore::INTEGER,
            ..Default::default()
        });
        assert_eq!(tc.resolve(result.ty()), expected_type);
    }

    #[test]
    fn test_method_path_generic() {
        let mut tc = TypeChecker::new();
        let ty = add_mock_struct_generic(&mut tc);
        let ty = tc.intern(TypeRef::new(ty, vec![TypeStore::INTEGER]));
        add_mock_var(&mut tc, ty);

        let node = Ast::path_expression(vec![
            Ast::path_segment("mock", None),
            Ast::path_segment("method", None),
        ]);

        let result = tc
            .visit_path_expression(node, crate::PathContext::Call)
            .expect("expected expression");

        assert!(matches!(result, ir::Expression::Method(_)));
        let Type::Ref(ty) = tc.resolve(result.ty()) else {
            panic!("expected a ref, got {:?}", tc.resolve(result.ty()));
        };
        assert_eq!(ty.host_args[0].1, TypeStore::INTEGER);
    }
}
