use tine_symbols::symbols::MethodSymbolId;
use tine_types::types::*;

use crate::TypeChecker;

type HostSubstitutions = Vec<(TypeId, TypeId)>;

impl TypeChecker {
    pub fn check_implements_trait(
        &mut self,
        got_id: TypeId,
        expected_trait_id: TypeId,
        got_immutable: bool,
    ) -> bool {
        if let Type::Param(p) = self.resolve(got_id) {
            return self.check_param_implements_trait(p, expected_trait_id);
        }

        let got_host_args = self.types.get_args(got_id).into_iter().collect();
        let Ok(got_methods) = self.get_method_symbols(got_id, got_immutable) else {
            return false;
        };

        let expected_host_args = self.types.get_args(expected_trait_id).into_iter().collect();
        let Ok(expected_methods) = self.get_method_symbols(expected_trait_id, got_immutable) else {
            return false;
        };

        expected_methods.into_iter().all(|expected| {
            got_methods.iter().any(|got| {
                self.check_method_matches(
                    (*got, &got_host_args),
                    (expected, &expected_host_args),
                    got_id,
                )
            })
        })
    }

    fn check_param_implements_trait(&self, param: TypeParam, trait_id: TypeId) -> bool {
        param
            .constraints
            .as_ref()
            .unwrap_or(&vec![])
            .contains(&trait_id)
    }

    fn get_method_symbols(
        &self,
        ty: TypeId,
        got_immutable: bool,
    ) -> Result<Vec<MethodSymbolId>, ()> {
        let Some(got_type_symbol) = self.resolve_type_symbol(ty) else {
            return Err(());
        };
        let mut methods = self.symbol_methods(got_type_symbol).to_vec();

        methods.retain(|m| self.is_visible((*m).into()));

        if got_immutable {
            methods.retain(|m| !self.symbols.get(*m).is_mutating());
        }

        Ok(methods)
    }

    fn check_method_matches(
        &mut self,
        got: (MethodSymbolId, &HostSubstitutions),
        expected: (MethodSymbolId, &HostSubstitutions),
        self_type: TypeId,
    ) -> bool {
        if self.symbol_name(got.0) != self.symbol_name(expected.0) {
            return false;
        }

        let got_type = self.symbol_type_id(got.0);
        let expected_type = self.symbol_type_id(expected.0);
        let mut types = self.types.sandbox();
        let got_type = types.instantiate(got_type, &[]);
        let got_type = types.add_host_args(got_type, &got.1);
        let got_type = types.monomorphize(got_type);

        let expected_type = types.instantiate(expected_type, &[]);
        let expected_type = types.add_host_args(expected_type, &expected.1);
        let expected_type = types.set_self_type(expected_type, Some(self_type));
        let expected_type = types.monomorphize(expected_type);

        if !types.unify(got_type, expected_type).is_ok() {
            return false;
        }

        types
            .to_constraints()
            .into_iter()
            .flat_map(|i| i.constraints.into_iter().map(move |c| (i.resolved_type, c)))
            .all(|(type_, constraint)| self.check_implements_trait(type_, constraint, true))
    }
}

#[cfg(test)]
mod tests {
    use tine_types::store::TypeStore;

    use super::*;

    #[test]
    fn test_implements_trait() {
        let mut tc = TypeChecker::new();
        let trait_id = tc.types.well_known("Eq");
        assert!(tc.check_implements_trait(TypeStore::INTEGER, trait_id, false));
    }
}
