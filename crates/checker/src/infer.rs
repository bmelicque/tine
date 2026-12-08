use tine_common::diagnostics::DiagnosticKind;
use tine_types::{
    display::display_type,
    types::{self, Placeholder, TypeId},
};

use crate::TypeChecker;

impl TypeChecker {
    pub fn new_type_placeholder(&mut self) -> Placeholder {
        let ty = self.intern_unique(Placeholder::default());
        Placeholder { id: ty }
    }

    pub fn add_placeholder_traits(&mut self, placeholder: &Placeholder, constraints: Vec<TypeId>) {
        self.placeholder_traits
            .entry(*placeholder)
            .or_default()
            .extend(constraints);
    }

    pub fn infer(&mut self, ty: TypeId) -> Option<TypeId> {
        use types::Type::*;
        match self.resolve(ty) {
            Placeholder(p) => self.placeholders.get(&p).copied(),

            Function(f) => self.infer_function_type(f),
            Listener(l) => self.infer_listener_type(l),
            Ref(r) => self.infer_type_ref(r),
            Signal(s) => self.infer_signal_type(s),
            Tuple(t) => self.infer_tuple_type(t),
            _ => Some(ty),
        }
    }
    fn infer_function_type(&mut self, ty: types::FunctionType) -> Option<TypeId> {
        let params = ty
            .params
            .into_iter()
            .map(|p| self.infer(p))
            .collect::<Option<Vec<_>>>()?;
        let return_type = self.infer(ty.return_type)?;
        let ty = self.intern(types::FunctionType {
            type_params: ty.type_params,
            params,
            return_type,
        });
        Some(ty)
    }
    fn infer_listener_type(&mut self, ty: types::ListenerType) -> Option<TypeId> {
        let inner = self.infer(ty.inner)?;
        let ty = self.intern(types::ListenerType { inner });
        Some(ty)
    }
    fn infer_type_ref(&mut self, ty: types::TypeRef) -> Option<TypeId> {
        let args = ty
            .args
            .into_iter()
            .map(|a| self.infer(a))
            .collect::<Option<Vec<_>>>()?;
        let ty = self.intern(types::TypeRef {
            inner: ty.inner,
            args,
        });
        Some(ty)
    }
    fn infer_signal_type(&mut self, ty: types::SignalType) -> Option<TypeId> {
        let inner = self.infer(ty.inner)?;
        let ty = self.intern(types::SignalType { inner });
        Some(ty)
    }
    fn infer_tuple_type(&mut self, ty: types::TupleType) -> Option<TypeId> {
        let elements = ty
            .elements
            .into_iter()
            .map(|e| self.infer(e))
            .collect::<Option<Vec<_>>>()?;
        let ty = self.intern(types::TupleType {
            params: ty.params,
            elements,
        });
        Some(ty)
    }

    pub fn unify_placeholders(
        &mut self,
        a: types::TypeId,
        b: types::TypeId,
    ) -> Result<(), DiagnosticKind> {
        use types::Type::*;
        let resolved_a = self.forward_type_ref(self.resolve(a));
        let resolved_b = self.forward_type_ref(self.resolve(b));
        match (resolved_a, resolved_b) {
            (Placeholder(p), _) => self.add_placeholder_constraint(p, b),
            (_, Placeholder(p)) => self.add_placeholder_constraint(p, a),

            (Function(a), Function(b)) if a.params.len() == b.params.len() => {
                self.unify_function_placeholders(a, b)
            }
            (Listener(a), Listener(b)) => self.unify_placeholders(a.inner, b.inner),
            (Ref(a), Ref(b)) if a.inner == b.inner => self.unify_ref_placeholders(a, b),
            (Signal(a), Signal(b)) => self.unify_placeholders(a.inner, b.inner),
            (Tuple(a), Tuple(b)) => self.unify_tuple_placeholders(a, b),
            (Trait(_), _) => self.unify_trait_with_type(a, b),
            (_, Trait(_)) => self.unify_trait_with_type(b, a),
            (a, b) if a == b => Ok(()),
            _ => Err(self.unify_error(a, b)),
        }
    }
    fn forward_type_ref(&self, type_: types::Type) -> types::Type {
        use types::*;
        match type_ {
            Type::Ref(TypeRef { inner, args }) if args.is_empty() => self.resolve(inner),
            t => t,
        }
    }
    fn add_placeholder_constraint(
        &mut self,
        p: types::Placeholder,
        ty: types::TypeId,
    ) -> Result<(), DiagnosticKind> {
        if let types::Type::Param(param) = self.resolve(ty) {
            let traits = param.constraints.clone().unwrap_or(vec![]);
            self.add_placeholder_traits(&p, traits);
            return Ok(());
        }
        match self.placeholders.get(&p) {
            Some(existing) => self.unify_placeholders(ty, *existing),
            None => {
                self.check_placeholder_traits(p, ty)?;
                self.placeholders.insert(p, ty);
                Ok(())
            }
        }
    }
    fn check_placeholder_traits(
        &mut self,
        p: types::Placeholder,
        ty: types::TypeId,
    ) -> Result<(), DiagnosticKind> {
        let Some(traits) = self.placeholder_traits.get(&p).cloned() else {
            return Ok(());
        };
        let match_traits = traits
            .iter()
            .all(|&trait_| self.check_implements_trait(ty, trait_, true));

        if match_traits {
            Ok(())
        } else {
            let left_name = traits
                .into_iter()
                .map(|t| display_type(&self.types, t))
                .collect::<Vec<_>>()
                .join(" & ");
            let right_name = display_type(&self.types, ty);
            Err(DiagnosticKind::MismatchedTypes {
                left_name,
                right_name,
            })
        }
    }
    fn unify_function_placeholders(
        &mut self,
        a: types::FunctionType,
        b: types::FunctionType,
    ) -> Result<(), DiagnosticKind> {
        for (a, b) in a.params.into_iter().zip(b.params) {
            self.unify_placeholders(a, b)?;
        }
        self.unify_placeholders(a.return_type, b.return_type)
    }
    fn unify_ref_placeholders(
        &mut self,
        a: types::TypeRef,
        b: types::TypeRef,
    ) -> Result<(), DiagnosticKind> {
        for (a, b) in a.args.into_iter().zip(b.args) {
            self.unify_placeholders(a, b)?;
        }
        Ok(())
    }
    fn unify_tuple_placeholders(
        &mut self,
        a: types::TupleType,
        b: types::TupleType,
    ) -> Result<(), DiagnosticKind> {
        for (a, b) in a.elements.into_iter().zip(b.elements) {
            self.unify_placeholders(a, b)?;
        }
        Ok(())
    }

    fn unify_trait_with_type(
        &mut self,
        trait_: types::TypeId,
        type_: types::TypeId,
    ) -> Result<(), DiagnosticKind> {
        self.check_implements_trait(type_, trait_, true)
            .ok_or(self.unify_error(trait_, type_))
    }

    fn unify_error(&mut self, a: types::TypeId, b: types::TypeId) -> DiagnosticKind {
        let left_name = display_type(&self.types, a);
        let right_name = display_type(&self.types, b);
        DiagnosticKind::MismatchedTypes {
            left_name,
            right_name,
        }
    }
}
