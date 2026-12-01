use tine_symbols::symbols::MethodSymbolId;
use tine_types::types;

use crate::{substitutions::Substitutions, TypeChecker};

impl TypeChecker {
    pub fn check_implements_trait(
        &mut self,
        got_id: types::TypeId,
        expected_trait_id: types::TypeId,
        got_immutable: bool,
    ) -> bool {
        if let types::Type::Param(p) = self.resolve(got_id) {
            return self.check_param_implements_trait(p, expected_trait_id);
        }

        let (trait_id, trait_subs) = self.unwrap_type(expected_trait_id);
        let is_concrete = !trait_subs
            .table()
            .values()
            .any(|t| self.types.get(*t).is_param_like());

        let types::Type::Trait(expected_trait) = self.types.get(trait_id).clone() else {
            return false;
        };

        if expected_trait.methods.is_empty() {
            return true;
        }

        let Ok(methods) = self.get_method_symbols(got_id, got_immutable) else {
            return false;
        };

        let got = methods
            .into_iter()
            .map(|m| self.get_method_type(m))
            .collect::<Vec<_>>();

        expected_trait.methods.into_iter().all(|expected| {
            self.check_implements_method(got_id, &got, &trait_subs, expected, is_concrete)
        })
    }

    fn check_param_implements_trait(
        &self,
        param: types::TypeParam,
        trait_id: types::TypeId,
    ) -> bool {
        param
            .constraints
            .as_ref()
            .unwrap_or(&vec![])
            .contains(&trait_id)
    }

    fn get_method_symbols(
        &self,
        ty: types::TypeId,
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

    fn get_method_type(&self, method: MethodSymbolId) -> types::TraitMethod {
        let symbol = self.symbols.get(method);
        types::TraitMethod {
            self_type: None,
            name: symbol.name.clone(),
            def: symbol.ty,
        }
    }

    fn check_implements_method(
        &mut self,
        got_id: types::TypeId,
        got_methods: &Vec<types::TraitMethod>,
        trait_subs: &Substitutions,
        mut expected: types::TraitMethod,
        is_concrete: bool,
    ) -> bool {
        if is_concrete {
            expected = self.apply_substitutions_to_expected(expected, got_id, trait_subs);
        }

        got_methods
            .into_iter()
            .filter(|m| m.name == expected.name)
            .any(|method| self.check_method_match(&expected, method))
    }

    fn apply_substitutions_to_expected(
        &mut self,
        mut expected: types::TraitMethod,
        got_id: types::TypeId,
        trait_subs: &Substitutions,
    ) -> types::TraitMethod {
        expected.def = trait_subs.apply(&mut self.types, expected.def);

        if let Some(self_type) = &expected.self_type {
            let self_subs = Substitutions::with_initial(&[self_type.clone()], &[got_id]);

            expected.def = self_subs.apply(&mut self.types, expected.def);
            expected.self_type = None;
        }

        expected
    }

    fn check_method_match(
        &mut self,
        expected: &types::TraitMethod,
        got: &types::TraitMethod,
    ) -> bool {
        let ty = got.def;
        let expected = self.instantiate(expected.def, vec![]);
        let Ok(()) = self.unify_placeholders(expected, ty) else {
            return false;
        };
        let Some(expected) = self.infer(expected) else {
            return false;
        };
        expected == ty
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
