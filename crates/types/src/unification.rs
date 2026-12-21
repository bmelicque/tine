use crate::{store::TypeStore, types::*};

impl TypeStore {
    pub fn unify(&mut self, a: TypeId, b: TypeId) -> Result<(), ()> {
        use Type::*;
        let monomorphized_a = self.monomorphize(a);
        let monomorphized_b = self.monomorphize(b);
        let resolved_a = self.get(monomorphized_a).clone();
        let resolved_b = self.get(monomorphized_b).clone();

        match (resolved_a, resolved_b) {
            (Placeholder(p), _) => self.add_placeholder_constraint(p, b),
            (_, Placeholder(p)) => self.add_placeholder_constraint(p, a),

            (Enum(a), Enum(b)) if a.id == b.id => self.unify_enum_placeholders(a, b),
            (Function(a), Function(b)) if a.params.len() == b.params.len() => {
                self.unify_function_placeholders(a, b)
            }
            (Struct(a), Struct(b)) if a.id == b.id => self.unify_struct_placeholders(a, b),
            (Tuple(a), Tuple(b)) => self.unify_tuple_placeholders(a, b),
            (Trait(_), _) => self.unify_trait_with_type(a, b),
            (_, Trait(_)) => self.unify_trait_with_type(b, a),
            (a, b) if a == b => Ok(()),
            _ => Err(()),
        }
    }

    fn add_placeholder_constraint(&mut self, p: Placeholder, ty: TypeId) -> Result<(), ()> {
        if let Type::Param(param) = self.get(ty) {
            let traits = param.constraints.clone().unwrap_or(vec![]);
            self.add_placeholder_constraints(p, traits);
            return Ok(());
        }

        match self.resolved_placeholders.get(&p) {
            Some(existing) => self.unify(ty, *existing),
            None => {
                self.resolved_placeholders.insert(p, ty);
                Ok(())
            }
        }
    }

    fn unify_enum_placeholders(&mut self, a: EnumType, b: EnumType) -> Result<(), ()> {
        for (a, b) in a.variants.into_iter().zip(b.variants) {
            for (a, b) in a.args.into_iter().zip(b.args) {
                self.unify(a, b)?;
            }
        }
        Ok(())
    }

    fn unify_function_placeholders(&mut self, a: FunctionType, b: FunctionType) -> Result<(), ()> {
        for (a, b) in a.params.into_iter().zip(b.params) {
            self.unify(a, b)?;
        }
        self.unify(a.return_type, b.return_type)
    }

    fn unify_struct_placeholders(&mut self, a: StructType, b: StructType) -> Result<(), ()> {
        for (a, b) in a.fields.into_iter().zip(b.fields) {
            self.unify(a.def, b.def)?;
        }
        Ok(())
    }

    fn unify_tuple_placeholders(&mut self, a: TupleType, b: TupleType) -> Result<(), ()> {
        for (a, b) in a.elements.into_iter().zip(b.elements) {
            self.unify(a, b)?;
        }
        Ok(())
    }

    fn unify_trait_with_type(&mut self, trait_: TypeId, type_: TypeId) -> Result<(), ()> {
        let placeholder = self.add_new_placeholder(Some(vec![trait_]));
        let placeholder = Placeholder { id: placeholder };
        self.resolved_placeholders.insert(placeholder, type_);
        Ok(())
    }
}
