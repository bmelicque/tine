use crate::{store::TypeStore, types::*};

impl TypeStore {
    pub fn infer(&mut self, ty: TypeId) -> Result<TypeId, ()> {
        use crate::types::Type::*;
        match self.get(ty).clone() {
            Placeholder(p) => self.infer_placeholder(p),

            Function(f) => self.infer_function_type(f),
            Ref(r) => self.infer_type_ref(r),
            Tuple(t) => self.infer_tuple_type(t),
            _ => Ok(ty),
        }
    }

    fn infer_placeholder(&mut self, placeholder: Placeholder) -> Result<TypeId, ()> {
        match self.resolved_placeholders.get(&placeholder).copied() {
            Some(resolved) => self.infer(resolved),
            None => Err(()),
        }
    }

    fn infer_function_type(&mut self, ty: FunctionType) -> Result<TypeId, ()> {
        let params = ty
            .params
            .into_iter()
            .map(|p| self.infer(p))
            .collect::<Result<Vec<_>, _>>()?;
        let return_type = self.infer(ty.return_type)?;
        let ty = self.add(FunctionType {
            type_params: ty.type_params,
            params,
            return_type,
        });
        Ok(ty)
    }

    fn infer_type_ref(&mut self, ty: TypeRef) -> Result<TypeId, ()> {
        let own_args = ty
            .own_args
            .into_iter()
            .map(|a| self.infer(a))
            .collect::<Result<Vec<_>, _>>()?;
        let host_args = ty
            .host_args
            .into_iter()
            .map(|(param, arg)| Ok((param.clone(), self.infer(arg)?)))
            .collect::<Result<Vec<_>, _>>()?;
        let self_type = match ty.self_type {
            Some(ty) => Some(self.infer(ty)?),
            None => None,
        };
        let ty = self.add(TypeRef {
            target: ty.target,
            own_args,
            host_args,
            self_type,
        });
        Ok(ty)
    }

    fn infer_tuple_type(&mut self, ty: TupleType) -> Result<TypeId, ()> {
        let elements = ty
            .elements
            .into_iter()
            .map(|e| self.infer(e))
            .collect::<Result<Vec<_>, _>>()?;
        let ty = self.add(TupleType {
            params: vec![],
            elements,
        });
        Ok(ty)
    }
}
