use crate::{store::TypeStore, types::*};

impl TypeStore {
    /// Instantiates a given generic type with the given type arguments.
    pub fn instantiate(&mut self, generic: TypeId, expressed_args: &[TypeId]) -> TypeId {
        let def = self.get(generic);
        let params = def.as_params().unwrap_or(&[]).to_vec();
        if params.is_empty() {
            return generic;
        };
        let args = params
            .into_iter()
            .enumerate()
            .map(|(i, p)| self.arg_or_placeholder(expressed_args, i, p))
            .collect::<Vec<_>>();
        self.add(TypeRef::new(generic, args))
    }

    fn arg_or_placeholder(
        &mut self,
        expressed_args: &[TypeId],
        index: usize,
        param: TypeParam,
    ) -> TypeId {
        *expressed_args
            .get(index)
            .unwrap_or(&self.add_new_placeholder(param.constraints))
    }

    pub fn add_host_args(&mut self, type_: TypeId, args: &[(TypeId, TypeId)]) -> TypeId {
        let host_args = args.to_vec();
        if host_args.is_empty() {
            return type_;
        };
        match self.get(type_) {
            Type::Ref(r) => self.add(TypeRef {
                host_args,
                ..r.clone()
            }),
            _ => self.add(TypeRef {
                target: type_,
                host_args,
                ..Default::default()
            }),
        }
    }

    pub fn set_self_type(&mut self, type_: TypeId, self_type: Option<TypeId>) -> TypeId {
        match (self.get(type_), self_type) {
            (Type::Ref(r), _) => self.add(TypeRef {
                self_type,
                ..r.clone()
            }),
            (_, Some(self_type)) => self.add(TypeRef {
                target: type_,
                self_type: Some(self_type),
                ..Default::default()
            }),
            (_, None) => type_,
        }
    }

    pub fn get_args(&self, type_: TypeId) -> Vec<(TypeId, TypeId)> {
        let Type::Ref(type_) = self.get(type_) else {
            return vec![];
        };

        let params = self.get(type_.target).as_params().unwrap_or(&[]);
        params
            .into_iter()
            .map(|p| p.id)
            .zip(type_.own_args.iter())
            .map(|(p, a)| (p.clone(), *a))
            .collect()
    }

    /// Instantiate a member or method
    pub fn instantiate_member(&mut self, type_: TypeId, host: TypeId) -> TypeId {
        let host_args = self.get_args(host);
        let ty = self.instantiate(type_, &[]);
        self.add_host_args(ty, &host_args)
    }

    pub fn instantiate_return_type(&mut self, function: TypeId) -> TypeId {
        let type_ref = match self.get(function) {
            Type::Function(f) => return f.return_type,
            Type::Ref(r) => r,
            _ => panic!(),
        };
        match self.get(type_ref.target) {
            Type::Function(f) => {
                let host_args = type_ref.host_args.clone();
                let ty = self.instantiate(f.return_type, &[]);
                self.add_host_args(ty, &host_args)
            }
            _ => panic!(),
        }
    }
}
