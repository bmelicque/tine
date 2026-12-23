use tine_common::diagnostics::DiagnosticKind;
use tine_symbols::symbols::MethodSymbol;
use tine_types::types::*;

use crate::TypeChecker;

impl TypeChecker {
    /// Check whether a trait is 'object safe'.
    ///
    /// This means the trait contains no static method, so it can be used as a
    /// type in any position. Traits containing static methods can only be used
    /// as type constraints for generics.
    pub fn check_object_safety(&self, type_: TypeId) -> Result<(), DiagnosticKind> {
        let Some(symbol) = self.resolve_type_symbol(type_) else {
            return Ok(());
        };
        let Some(trait_) = symbol.as_trait() else {
            return Ok(());
        };
        let trait_ = &self.symbols.get(trait_);
        let methods = &trait_.methods;
        let bad_method = methods
            .into_iter()
            .map(|m| self.symbols.get(*m))
            .find(|m| self.check_method_safety(m));
        match bad_method {
            Some(m) => Err(DiagnosticKind::NotObjectSafe {
                trait_name: trait_.name.clone(),
                method_name: m.name.clone(),
            }),
            None => Ok(()),
        }
    }

    fn check_method_safety(&self, method: &MethodSymbol) -> bool {
        if method.is_static() {
            return false;
        }

        !self.contains_self(method.ty)
    }

    fn contains_self(&self, type_: TypeId) -> bool {
        match self.resolve(type_) {
            Type::Function(f) => self.function_contains_self(f),
            Type::Ref(r) => self.ref_contains_self(r),
            Type::SelfType => true,
            Type::Trait(t) => self.trait_contains_self(t),
            Type::Tuple(t) => self.tuple_contains_self(t),
            _ => false,
        }
    }

    fn function_contains_self(&self, type_: FunctionType) -> bool {
        type_.params.iter().any(|p| self.contains_self(*p)) || self.contains_self(type_.return_type)
    }

    fn ref_contains_self(&self, type_: TypeRef) -> bool {
        type_.host_args.iter().any(|(_, a)| self.contains_self(*a))
            || type_.own_args.iter().any(|a| self.contains_self(*a))
            || type_.self_type.map_or(false, |s| self.contains_self(s))
            || self.contains_self(type_.target)
    }

    fn trait_contains_self(&self, type_: TraitType) -> bool {
        type_.methods.iter().any(|m| self.contains_self(m.def))
    }

    fn tuple_contains_self(&self, type_: TupleType) -> bool {
        type_.elements.iter().any(|e| self.contains_self(*e))
    }
}
