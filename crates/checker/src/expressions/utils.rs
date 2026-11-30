use tine_ast as ast;
use tine_common::{
    diagnostics::DiagnosticKind,
    locations::{Locatable, Location},
};
use tine_ir::{self as ir, Typed};
use tine_symbols::symbols::*;
use tine_types::types;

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
    ) -> Option<(MethodSymbolId, types::TypeId)>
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

        let ty = self.symbols.get(method).ty;
        let ty = sub.apply(&mut self.types, ty);

        Some((method, ty))
    }

    fn list_methods_on_param(&self, p: types::TypeParam) -> Vec<MethodSymbolId> {
        p.constraints
            .into_iter()
            .flatten()
            .flat_map(|c| self.list_methods_on_type(c))
            .collect()
    }

    fn list_methods_on_type(&self, t: types::TypeId) -> Vec<MethodSymbolId> {
        let Some(type_symbol) = self.get_type_symbol_id(t) else {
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
