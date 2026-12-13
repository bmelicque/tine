use std::collections::HashMap;

use crate::{store::TypeStore, types::*};

type Substitutions = HashMap<TypeId, TypeId>;

impl TypeStore {
    /// Monomorphize a type ref into a concrete type.
    ///
    /// Monomorphized types should usually be short-lived and used inside type
    /// operations, not stored on nodes.
    pub fn monomorphize(&mut self, type_: TypeId) -> TypeId {
        let Type::Ref(r) = self.get(type_) else {
            return type_;
        };

        let mut substitutions: Substitutions = r.host_args.iter().copied().collect();
        let own_params = self.get(r.target).as_params().unwrap_or(&[]);
        for (param, &arg) in own_params.into_iter().zip(&r.own_args) {
            substitutions.insert(param.id, arg);
        }

        self.apply(r.target, &substitutions)
    }

    fn apply(&mut self, type_id: TypeId, substitutions: &Substitutions) -> TypeId {
        use crate::types::Type::*;
        let ty = self.get(type_id).clone();
        match ty {
            Boolean | Float | Placeholder(_) | Integer | SelfType | String | Unit | Unknown => {
                type_id
            }
            Enum(ty) => self.apply_enum(ty, substitutions),
            Function(ty) => self.apply_function(ty, substitutions),
            Generic(ty) => self.apply(ty.def, substitutions),
            Param(ty) => self.apply_param(ty, substitutions),
            Ref(ty) => self.apply_ref(ty, substitutions),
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
        substitutions
            .get(&ty.id)
            .copied()
            .expect("all type params should've been set")
    }

    fn apply_ref(&mut self, mut ty: TypeRef, substitutions: &Substitutions) -> TypeId {
        for host_arg in &mut ty.host_args {
            host_arg.1 = self.apply(host_arg.1, substitutions);
        }
        for own_arg in &mut ty.own_args {
            *own_arg = self.apply(*own_arg, substitutions);
        }
        self.monomorphize(ty.target)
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
