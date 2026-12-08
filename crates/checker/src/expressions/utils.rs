use std::collections::HashMap;

use tine_ast as ast;
use tine_common::{
    diagnostics::DiagnosticKind,
    locations::{Locatable, Location},
};
use tine_ir::{self as ir, Typed};
use tine_symbols::{get_type_symbol_id, symbols::*};
use tine_types::{display::display_type, types};

use crate::{
    substitutions::{SubstitutionTable, Substitutions},
    TypeChecker,
};

impl TypeChecker {
    pub fn find_method<F>(
        &mut self,
        host: types::TypeId,
        name: &str,
        mut extra: F,
    ) -> Option<Result<(MethodSymbolId, types::TypeId), DiagnosticKind>>
    where
        F: FnMut(&MethodSymbol) -> bool,
    {
        let host = self.deref_type(host);
        let (host, sub) = self.unwrap_type(host);
        let methods = match self.resolve(host) {
            types::Type::Param(p) => self.list_methods_on_param(p),
            _ => self.list_methods_on_type(host),
        };
        let table = sub.clone().into();
        let method = methods.into_iter().fold(None, |candidate, m| {
            self.method_folder(name, candidate, m, &table, &mut extra)
        })?;

        let method_substitutions = self.get_method_substitutions(method, table);
        if !self.check_method_substitutions_constraints(&method_substitutions.clone().into()) {
            let host = display_type(&self.types, host);
            let name = name.to_string();
            let kind = DiagnosticKind::MethodExistsButWrongConstraints { host, name };
            return Some(Err(kind));
        }

        let ty = self.symbols.get(method).ty;
        let ty = self.add_host_params_for_static_methods(ty, host);
        let ty = method_substitutions.apply(&mut self.types, ty);
        let ty = sub.apply(&mut self.types, ty);

        Some(Ok((method, ty)))
    }

    /// Get all the substitutions needed to unify a method that was defined on
    /// a generic type with a concrete host type.
    ///
    /// For example:
    ///
    /// ```tine
    /// struct Box<T> { inner: T }
    ///
    /// impl Box<T> with T: Eq {
    ///     pub fn eq(other: Box<T>) -> bool { true }
    /// }
    ///
    /// let x: Box<int> = Box { inner: 42 }
    ///
    /// x.eq(x) // <- HERE
    /// ```
    fn get_method_substitutions(
        &mut self,
        method: MethodSymbolId,
        host_substitutions: SubstitutionTable,
    ) -> Substitutions {
        let method_owner_args = self.symbols.get(method).owner_args.clone();
        host_substitutions
            .into_iter()
            .filter_map(|(param, arg)| {
                self.get_method_substitution_entry(&method_owner_args, param, arg)
            })
            .collect::<HashMap<_, _>>()
            .into()
    }
    fn get_method_substitution_entry(
        &mut self,
        method_owner_args: &SubstitutionTable,
        param: types::TypeParam,
        arg: types::TypeId,
    ) -> Option<(types::TypeParam, types::TypeId)> {
        Some((
            self.get_method_owner_arg_if_param(&method_owner_args, &param)?,
            arg,
        ))
    }
    fn get_method_owner_arg_if_param(
        &self,
        method_owner_args: &SubstitutionTable,
        param: &types::TypeParam,
    ) -> Option<types::TypeParam> {
        method_owner_args
            .get(&param)
            .copied()
            .and_then(|a| self.resolve(a).as_param().cloned())
    }
    fn check_method_substitutions_constraints(&mut self, subs: &SubstitutionTable) -> bool {
        subs.into_iter()
            .filter_map(|(param, &arg)| Some((param.constraints.as_ref()?.clone(), arg)))
            .all(|(constraints, arg)| self.arg_matches_constraints(arg, constraints))
    }
    fn arg_matches_constraints(
        &mut self,
        arg: types::TypeId,
        constraints: Vec<types::TypeId>,
    ) -> bool {
        constraints
            .into_iter()
            .all(|c| self.check_implements_trait(arg, c, true))
    }

    fn add_host_params_for_static_methods(
        &mut self,
        ty: types::TypeId,
        host: types::TypeId,
    ) -> types::TypeId {
        let mut function = self.resolve(ty).as_function().unwrap().clone();
        let host = self.resolve(host);
        let host_params = host.as_params().unwrap_or(&[]).to_vec();
        function.type_params = vec![host_params, function.type_params].concat();
        self.intern(function)
    }

    fn list_methods_on_param(&self, p: types::TypeParam) -> Vec<MethodSymbolId> {
        p.constraints
            .into_iter()
            .flatten()
            .flat_map(|c| self.list_methods_on_type(c))
            .collect()
    }

    fn list_methods_on_type(&self, t: types::TypeId) -> Vec<MethodSymbolId> {
        let Some(type_symbol) = get_type_symbol_id(&self.symbols, &self.types, t) else {
            return vec![];
        };
        self.symbol_methods(type_symbol).to_vec()
    }

    /// Find the field with given name on the given type.
    ///
    /// This method expects the type to be instantiated.
    pub fn find_field(
        &mut self,
        host: types::TypeId,
        prop: &str,
    ) -> Option<(MemberSymbolId, types::TypeId)> {
        let (host, subs) = self.unwrap_type(host);
        let symbol = self.get_struct_symbol(host)?;
        let member = symbol
            .members
            .iter()
            .find(|m| self.symbol_name(**m) == prop)
            .copied()?;
        let ty = self.resolve(symbol.ty);
        let struct_ty = ty.as_struct()?;
        let member_ty = struct_ty.fields.iter().find(|f| f.name == prop)?.def;
        let member_ty = subs.apply(&mut self.types, member_ty);
        Some((member, member_ty))
    }

    pub fn deref_type(&self, ty: types::TypeId) -> types::TypeId {
        match self.resolve(ty) {
            types::Type::Signal(t) => t.inner,
            types::Type::Listener(t) => t.inner,
            _ => ty,
        }
    }
    pub fn unwrap_type(&self, ty: types::TypeId) -> (types::TypeId, Substitutions) {
        let (host, generic_args) = match self.resolve(ty) {
            types::Type::Ref(r) => (r.inner, r.args),
            _ => (ty, vec![]),
        };
        let host_ty = self.resolve(host);
        let type_params = host_ty.as_params().unwrap_or(&[]);
        let sub = Substitutions::with_initial(type_params, &generic_args);
        (host, sub)
    }
    fn method_folder<F>(
        &self,
        name: &str,
        best: Option<MethodSymbolId>,
        current: MethodSymbolId,
        sub: &SubstitutionTable,
        extra: &mut F,
    ) -> Option<MethodSymbolId>
    where
        F: FnMut(&MethodSymbol) -> bool,
    {
        let symbol = self.symbols.get(current);
        if symbol.name() != name {
            return best;
        }
        let matches_generic = self.concreteness(symbol) == 0 || symbol.matches_substitutions(sub);
        if !matches_generic {
            return best;
        }
        if !extra(symbol) {
            return best;
        }
        match best {
            Some(c)
                if self.concreteness(self.symbols.get::<MethodSymbolId>(c))
                    > self.concreteness(symbol) =>
            {
                Some(c)
            }
            _ => Some(current),
        }
    }

    pub fn concreteness(&self, method: &MethodSymbol) -> usize {
        method
            .owner_args
            .iter()
            .filter(|(_, &a)| !self.resolve(a).is_param_like())
            .count()
    }

    pub fn check_assigned_type(
        &mut self,
        expected: types::TypeId,
        got: types::TypeId,
        got_immutable: bool,
        loc: Location,
    ) {
        let ok = self.can_be_coerced_into(got, expected, got_immutable);

        if !ok {
            let got = self.types.display(got);
            let expected = self.types.display(expected);
            let error = DiagnosticKind::WrongType { expected, got };
            self.error(error, loc);
        }
    }

    /// Return the visited type arguments and the initial substitution table.
    pub fn visit_type_args(
        &mut self,
        type_args: Option<Vec<ast::Type>>,
        expected_type_params: &[types::TypeParam],
        loc: Location,
    ) -> (Option<Vec<types::TypeId>>, Substitutions) {
        let Some(type_args) = type_args else {
            return (None, Substitutions::new());
        };

        if type_args.len() > expected_type_params.len() {
            let error = DiagnosticKind::TooManyParams {
                expected: expected_type_params.len(),
                got: type_args.len(),
            };
            self.error(error, loc);
        }

        let type_args = type_args
            .into_iter()
            .map(|t| self.visit_type(t))
            .collect::<Vec<_>>();

        let substitutions = Substitutions::with_initial(expected_type_params, &type_args);
        (Some(type_args), substitutions)
    }

    pub fn check_expression_against(
        &mut self,
        node: ast::Expression,
        expected: types::TypeId,
        substitutions: &mut Substitutions,
    ) -> Option<ir::Expression> {
        let mut self_ = self.with_binding_expectation(expected);
        let loc = node.loc();
        let got = self_.visit_expression(node)?;
        if let Err(error) = self_.unify_placeholders(expected, got.ty()) {
            self_.error(error, loc);
            return None;
        }
        let Some(ty) = self_.infer(got.ty()) else {
            self_.error(DiagnosticKind::CannotInferType, got.loc());
            return None;
        };
        let expected = self_.infer(expected)?;
        let got = {
            let mut got = got;
            self_.infer_back_expression(&mut got);
            got
        };
        substitutions.unify(&mut self_, expected, ty, loc);
        Some(got)
    }

    /// Get the concrete type arguments for an expression of generic type.
    pub fn infer_type_args(
        &mut self,
        type_symbol: &StructSymbol,
        concrete_id: types::TypeId,
    ) -> Substitutions {
        let expected = self.resolve(type_symbol.ty);
        let params = expected.as_params().unwrap_or(&[]);
        let args = match self.resolve(concrete_id) {
            types::Type::Ref(r) => r.args,
            _ => vec![],
        };
        debug_assert!(params.len() >= args.len());
        Substitutions::with_initial(&params, &args)
    }

    pub fn instantiate(
        &mut self,
        generic: types::TypeId,
        expressed_type_args: Vec<types::TypeId>,
    ) -> types::TypeId {
        let resolved_generic = self.resolve(generic);
        let type_params = resolved_generic.as_params().unwrap_or(&[]);
        let type_args = self.types.complete_type_args(generic, expressed_type_args);

        type_args.iter().zip(type_params).for_each(|(arg, param)| {
            self.register_instantiation_constraint(*arg, param);
        });

        self.types.instantiate(generic, &type_args)
    }

    fn register_instantiation_constraint(&mut self, arg: types::TypeId, param: &types::TypeParam) {
        let arg = self.resolve(arg);
        let Some(placeholder) = arg.as_placeholder() else {
            return;
        };
        let constraints = param
            .constraints
            .iter()
            .flatten()
            .filter(|&&type_| self.trait_id(type_).ok().flatten().is_some())
            .copied()
            .collect::<Vec<_>>();
        if constraints.is_empty() {
            return;
        }
        self.add_placeholder_traits(placeholder, constraints);
    }
}

#[cfg(test)]
mod tests {
    use tine_types::{
        store::TypeStore,
        types::{FunctionType, Type},
    };

    use super::*;

    #[test]
    fn test_find_method_concrete() {
        let mut tc = TypeChecker::new();
        tc.find_method(TypeStore::INTEGER, "toString", |_| true)
            .expect("expected to find a method!!")
            .expect("expected no error");
    }

    #[test]
    fn test_find_method_generic() {
        let mut tc = TypeChecker::new();
        let some_type = TypeStore::INTEGER;
        let int_option = tc.option_type(some_type);
        let (_, type_) = tc
            .find_method(int_option, "default", |_| true)
            .expect("expected to find a method!!")
            .expect("expected no error");
        let type_ = tc.resolve(type_);

        let expected = Type::Function(FunctionType {
            type_params: vec![],
            params: vec![some_type],
            return_type: some_type,
        });

        assert_eq!(expected, type_);
    }
}
