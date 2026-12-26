use tine_symbols::symbols::*;
use tine_types::{store::TypeStore, types::*};

use crate::TypeChecker;

impl TypeChecker {
    pub fn result_builtin(&mut self) {
        let ty = self.types.well_known("Result");
        let enum_id = self.insert::<EnumSymbolId>(EnumSymbol {
            name: "Result".into(),
            public: true,
            ty,
            ..Default::default()
        });

        let resolved = self.resolve(ty);
        let params = resolved.as_params().unwrap();
        assert_eq!(params.len(), 2);
        let ok_type = params[0].id;
        let ok = self.variant_with_arg(enum_id, ty, "Ok", ok_type);

        let error_type = params[1].id;
        let error = self.variant_with_arg(enum_id, ty, "Error", error_type);

        let enum_ = self.symbols.get_mut(enum_id);
        enum_.variants = vec![ok, error];

        self.add_method(enum_id, "isOk", vec![], &[], TypeStore::BOOLEAN);
        let ok_option = self.types.to_option(ok_type);
        self.add_method(enum_id, "asOk", vec![], &[], ok_option);
        self.add_method(enum_id, "isError", vec![], &[], TypeStore::BOOLEAN);
        let error_option = self.types.to_option(error_type);
        self.add_method(enum_id, "asError", vec![], &[], error_option);

        self.ok_builtin(params[0].clone(), params[1].clone());
        self.error_builtin(params[0].clone(), params[1].clone());
    }

    fn ok_builtin(&mut self, ok: TypeParam, error: TypeParam) {
        let result = self.types.well_known("Result");
        let ty = self.intern(FunctionType {
            params: vec![ok.id],
            type_params: vec![ok, error],
            return_type: result,
        });
        self.insert::<FunctionSymbolId>(FunctionSymbol {
            name: "Ok".into(),
            public: false,
            param_names: vec!["ok".to_string()],
            ty,
            ..Default::default()
        });
    }

    fn error_builtin(&mut self, ok: TypeParam, error: TypeParam) {
        let result = self.types.well_known("Result");
        let ty = self.intern(FunctionType {
            params: vec![error.id],
            type_params: vec![ok, error],
            return_type: result,
        });
        self.insert::<FunctionSymbolId>(FunctionSymbol {
            name: "Error".into(),
            public: false,
            param_names: vec!["error".to_string()],
            ty,
            ..Default::default()
        });
    }

    pub fn result_type(&mut self, ok: TypeId, error: TypeId) -> TypeId {
        let result = self.types.well_known("Result");
        self.intern(TypeRef::new(result, vec![ok, error]))
    }
}
