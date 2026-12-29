use std::collections::HashMap;

use crate::{store::TypeStore, types::*};

type Substitutions = HashMap<TypeId, TypeId>;

impl TypeStore {
    /// Monomorphize a type ref into a concrete type.
    ///
    /// Monomorphized types should usually be short-lived and used inside type
    /// operations, not stored on nodes.
    pub fn monomorphize(&mut self, type_: TypeId) -> TypeId {
        match self.get(type_) {
            Type::Ref(r) => self.monomorphize_ref(r.clone()),
            _ => type_,
        }
    }
    fn monomorphize_ref(&mut self, r: TypeRef) -> TypeId {
        let mut substitutions: Substitutions = r.host_args.iter().copied().collect();
        let own_params = self.get(r.target).as_params().unwrap_or(&[]);
        for (param, &arg) in own_params.into_iter().zip(&r.own_args) {
            substitutions.insert(param.id, arg);
        }
        if let Some(self_type) = r.self_type {
            let key = self.add(Type::SelfType);
            substitutions.insert(key, self_type);
        }
        self.apply(r.target, &substitutions)
    }

    fn apply(&mut self, type_id: TypeId, substitutions: &Substitutions) -> TypeId {
        use crate::types::Type::*;
        let ty = self.get(type_id).clone();
        match ty {
            Boolean | Float | Placeholder(_) | Integer | String | Unit | Unknown => type_id,
            Enum(ty) => self.apply_enum(ty, substitutions),
            Function(ty) => self.apply_function(ty, substitutions),
            Generic(ty) => self.apply(ty.def, substitutions),
            Param(ty) => self.apply_param(ty, substitutions),
            Ref(ty) => self.apply_ref(ty, substitutions),
            SelfType => self.apply_self_type(substitutions),
            Struct(ty) => self.apply_struct(ty, substitutions),
            Trait(ty) => self.apply_trait(ty, substitutions),
            Tuple(ty) => self.apply_tuple(ty, substitutions),
        }
    }

    fn apply_enum(&mut self, ty: EnumType, substitutions: &Substitutions) -> TypeId {
        let params = ty
            .params
            .into_iter()
            .filter(|param| !substitutions.contains_key(&param.id))
            .collect();

        let variants = ty
            .variants
            .into_iter()
            .map(|v| self.apply_variant(v, substitutions))
            .collect::<Vec<_>>();

        self.add(EnumType {
            id: ty.id,
            params,
            variants,
        })
    }
    fn apply_variant(&mut self, variant: Variant, substitutions: &Substitutions) -> Variant {
        let args = variant
            .args
            .into_iter()
            .map(|a| self.apply(a, substitutions))
            .collect();
        Variant {
            name: variant.name,
            args,
        }
    }

    fn apply_function(&mut self, ty: FunctionType, substitutions: &Substitutions) -> TypeId {
        let type_params = ty
            .type_params
            .into_iter()
            .filter(|param| !substitutions.contains_key(&param.id))
            .collect();

        let params = ty
            .params
            .into_iter()
            .map(|p| self.apply(p, substitutions))
            .collect();

        let return_type = self.apply(ty.return_type, substitutions);

        self.add(FunctionType {
            type_params,
            params,
            return_type,
        })
    }

    fn apply_param(&mut self, ty: TypeParam, substitutions: &Substitutions) -> TypeId {
        let substitute = substitutions
            .get(&ty.id)
            .copied()
            .expect("all type params should've been set");
        self.apply(substitute, substitutions)
    }

    fn apply_ref(&mut self, mut ty: TypeRef, substitutions: &Substitutions) -> TypeId {
        if let Some(self_type) = &mut ty.self_type {
            *self_type = self.apply(*self_type, substitutions)
        }
        for host_arg in &mut ty.host_args {
            host_arg.1 = self.apply(host_arg.1, substitutions);
        }
        for own_arg in &mut ty.own_args {
            *own_arg = self.apply(*own_arg, substitutions);
        }
        self.monomorphize_ref(ty)
    }

    fn apply_self_type(&mut self, substitutions: &Substitutions) -> TypeId {
        let key = self.add(Type::SelfType);
        substitutions.get(&key).copied().unwrap_or(key)
    }

    fn apply_struct(&mut self, ty: StructType, substitutions: &Substitutions) -> TypeId {
        let params = ty
            .params
            .into_iter()
            .filter(|param| !substitutions.contains_key(&param.id))
            .collect();

        let fields = ty
            .fields
            .into_iter()
            .map(|field| self.apply_struct_field(field, substitutions))
            .collect::<Vec<_>>();

        self.add(StructType {
            id: ty.id,
            params,
            fields,
        })
    }
    fn apply_struct_field(
        &mut self,
        field: StructField,
        substitutions: &Substitutions,
    ) -> StructField {
        StructField {
            name: field.name,
            def: self.apply(field.def, substitutions),
        }
    }

    fn apply_trait(&mut self, ty: TraitType, substitutions: &Substitutions) -> TypeId {
        let params = ty
            .params
            .into_iter()
            .filter(|param| !substitutions.contains_key(&param.id))
            .collect();

        let methods = ty
            .methods
            .into_iter()
            .map(|method| self.apply_trait_method(method, substitutions))
            .collect::<Vec<_>>();

        self.add(TraitType { params, methods })
    }
    fn apply_trait_method(
        &mut self,
        method: TraitMethod,
        substitutions: &Substitutions,
    ) -> TraitMethod {
        TraitMethod::new(method.name, self.apply(method.def, substitutions))
    }

    fn apply_tuple(&mut self, ty: TupleType, substitutions: &Substitutions) -> TypeId {
        let elements = ty
            .elements
            .into_iter()
            .map(|e| self.apply(e, substitutions))
            .collect();
        self.add(TupleType {
            params: vec![],
            elements,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_monomorphize_struct() {
        let mut store = TypeStore::new();

        let param = store.add_param("T".into(), None);
        let struct_type = store.add_unique(StructType {
            params: vec![param.clone()],
            fields: vec![StructField::new("mock".into(), param.id)],
            ..Default::default()
        });

        let instance = store.add(TypeRef::new(struct_type, vec![TypeStore::INTEGER]));

        let result = store.monomorphize(instance);
        let struct_ = store
            .get(result)
            .as_struct()
            .cloned()
            .expect("expected a struct type");

        assert!(struct_.params.is_empty());
        assert_eq!(struct_.fields.len(), 1);
        assert_eq!(struct_.fields[0].def, TypeStore::INTEGER);
    }

    #[test]
    fn test_monomorphize_type_ref() {
        let mut store = TypeStore::new();

        let host_param = store.add_param("T".into(), None);
        let method_param = store.add_param("U".into(), None);
        let return_type = store.add(Type::SelfType);
        let method_type = store.add(FunctionType {
            type_params: vec![method_param.clone()],
            params: vec![host_param.id, method_param.id],
            return_type: return_type,
        });

        let instance = store.add(TypeRef {
            target: method_type,
            own_args: vec![TypeStore::INTEGER],
            host_args: vec![(host_param.id, TypeStore::STRING)],
            self_type: Some(TypeStore::INTEGER),
        });

        let result = store.monomorphize(instance);
        let function = store
            .get(result)
            .as_function()
            .cloned()
            .expect("expected a function type");

        assert!(function.type_params.is_empty());
        assert_eq!(function.params.len(), 2);
        assert_eq!(function.params[0], TypeStore::STRING);
        assert_eq!(function.params[1], TypeStore::INTEGER);
        assert_eq!(function.return_type, TypeStore::INTEGER);
    }
}
