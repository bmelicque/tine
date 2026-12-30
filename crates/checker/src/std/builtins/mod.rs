mod array;
mod json;
mod result;

use tine_symbols::symbols::*;
use tine_types::{
    store::TypeStore,
    types::{self, FunctionType},
};

use crate::TypeChecker;

impl TypeChecker {
    pub(crate) fn init_builtins(&mut self) {
        self.primitive_builtin("int", TypeStore::INTEGER);
        self.primitive_builtin("float", TypeStore::FLOAT);
        self.primitive_builtin("bool", TypeStore::BOOLEAN);
        self.primitive_builtin("str", TypeStore::STRING);
        self.to_string_builtin(&["int", "float"]);
        self.option_builtin();
        self.result_builtin();
        self.array_builtin();
        self.map_builtin();
        self.json_builtin();
        self.element_builtin();
        self.log_builtin();
        self.parse_builtin();
        self.eq_trait();
        self.hash_trait();
        self.from_json_trait();
    }

    fn primitive_builtin(&mut self, name: &str, ty: types::TypeId) {
        let symbol: PrimitiveTypeSymbolId = self.symbols.insert(PrimitiveTypeSymbol {
            name: name.to_string(),
            ty,
            public: true,
            ..Default::default()
        });
        self.current_scope().bind(name.into(), symbol.into());

        self.add_method(symbol, "eq", vec![ty], &["other"], TypeStore::BOOLEAN);
        self.add_method(symbol, "hash", vec![], &[], TypeStore::INTEGER);
        let return_type = self.result_type(ty, TypeStore::STRING);
        self.add_static_method(
            symbol,
            "fromJson",
            vec![TypeStore::STRING],
            &["src"],
            return_type,
        );

        let json = self.types.well_known("Json");
        self.add_static_method(symbol, "fromJsonValue", vec![json], &["src"], return_type);
    }

    fn to_string_builtin(&mut self, names: &[&str]) {
        for name in names {
            let symbol = self.builtin_id::<PrimitiveTypeSymbolId>(name).unwrap();
            self.add_method(symbol, "toString", vec![], &[], TypeStore::STRING);
        }
    }

    fn option_builtin(&mut self) {
        let ty = self.types.well_known("Option");
        let enum_id = self.insert::<EnumSymbolId>(EnumSymbol {
            name: "Option".into(),
            public: true,
            ty,
            ..Default::default()
        });

        let resolved = self.resolve(ty);
        let params = resolved.as_params().unwrap();
        assert_eq!(params.len(), 1);
        let some_type = params[0].id;
        let some = self.variant_with_arg(enum_id, ty, "Some", some_type);

        let none = self.insert::<VariantSymbolId>(VariantSymbol {
            name: "None".into(),
            owner: enum_id,
            body: vec![],
            ..Default::default()
        });

        let enum_ = self.symbols.get_mut(enum_id);
        enum_.variants = vec![some, none];

        self.add_method(enum_id, "isSome", vec![], &[], TypeStore::BOOLEAN);
        self.add_method(enum_id, "isNone", vec![], &[], TypeStore::BOOLEAN);
        self.add_method(enum_id, "default", vec![some_type], &["default"], some_type);

        let map_type_param = self.make_type_param("U");
        let map_type = self.intern(types::FunctionType {
            type_params: vec![],
            params: vec![some_type],
            return_type: map_type_param.id,
        });
        self.add_method(enum_id, "map", vec![map_type], &["f"], map_type_param.id);

        let return_type = self.result_type(ty, TypeStore::STRING);
        self.add_static_method(
            enum_id,
            "fromJson",
            vec![TypeStore::STRING],
            &["src"],
            return_type,
        );
        let json_type = self.types.well_known("Json");
        self.add_static_method(
            enum_id,
            "fromJsonValue",
            vec![json_type],
            &["src"],
            return_type,
        );
    }

    fn variant_with_arg(
        &mut self,
        enum_id: EnumSymbolId,
        enum_type: types::TypeId,
        variant_name: &str,
        arg_type: types::TypeId,
    ) -> VariantSymbolId {
        let some_arg = self.insert::<MemberSymbolId>(MemberSymbol {
            name: format!("_0"),
            public: true,
            owner: enum_id.into(),
            ty: arg_type,
            ..Default::default()
        });
        let some_variant_type = self.intern(FunctionType {
            type_params: vec![],
            params: vec![arg_type],
            return_type: enum_type,
        });
        self.insert::<VariantSymbolId>(VariantSymbol {
            name: variant_name.into(),
            owner: enum_id,
            body: vec![some_arg],
            ty: some_variant_type,
            ..Default::default()
        })
    }

    fn map_builtin(&mut self) {
        let map_type_id = self.types.well_known("Map");
        let map_type = self.resolve(map_type_id);
        let map_type = map_type.as_struct().unwrap();
        let key_id = map_type.params[0].id;
        let value_id = map_type.params[1].id;

        let map_symbol = self.insert::<StructSymbolId>(StructSymbol {
            name: "Map".into(),
            public: true,
            ty: map_type_id,
            ..Default::default()
        });

        self.add_static_method(map_symbol, "new", vec![], &[], map_type_id);

        let return_type = self.types.to_option(value_id);
        self.add_method(map_symbol, "get", vec![key_id], &["key"], return_type);

        self.add_method(
            map_symbol,
            "insert",
            vec![key_id, value_id],
            &["key", "value"],
            TypeStore::BOOLEAN,
        );

        self.add_method(map_symbol, "remove", vec![key_id], &["key"], return_type);
    }
    pub fn map_type(&mut self, key: types::TypeId, value: types::TypeId) -> types::TypeId {
        let map = self
            .symbols
            .find::<StructSymbolId, _>(|e| &e.name == "Map")
            .unwrap()
            .ty;
        self.intern(types::TypeRef::new(map, vec![key, value]))
    }

    fn element_builtin(&mut self) {
        self.insert::<StructSymbolId>(StructSymbol {
            name: "Element".into(),
            public: true,
            ty: TypeStore::ELEMENT,
            ..Default::default()
        });
    }

    fn log_builtin(&mut self) {
        let ty = self.intern(types::FunctionType {
            type_params: vec![],
            params: vec![TypeStore::STRING],
            return_type: TypeStore::UNIT,
        });
        self.insert::<FunctionSymbolId>(FunctionSymbol {
            name: "log".into(),
            public: true,
            param_names: vec!["text".to_string()],
            ty,
            docs: Some("Prints to the console, with a new line.".to_string()),
            ..Default::default()
        });
    }
    fn parse_builtin(&mut self) {
        let json = self.types.well_known("Json");
        let return_type = self.result_type(json, TypeStore::STRING);
        let ty = self.intern(types::FunctionType {
            type_params: vec![],
            params: vec![TypeStore::STRING],
            return_type,
        });
        self.insert::<FunctionSymbolId>(FunctionSymbol {
            name: "parse".into(),
            public: false,
            param_names: vec!["src".to_string()],
            ty,
            ..Default::default()
        });
    }

    fn eq_trait(&mut self) {
        let ty = self.types.well_known("Eq");
        let trait_id = self.insert::<TraitSymbolId>(TraitSymbol {
            name: "Eq".into(),
            public: true,
            ty,
            ..Default::default()
        });

        let ty = self.resolve(ty);
        let ty = ty.as_trait().expect("`Eq` should be a trait");
        assert_eq!(ty.methods.len(), 1);
        let method_type = ty.methods[0].clone();
        let method_id = self.symbols.insert::<MethodSymbolId>(MethodSymbol {
            name: "eq".into(),
            public: true,
            owner: trait_id.into(),
            param_names: vec!["other".into()],
            ty: method_type.def,
            receiver: MethodReceiverKind::Immutable,
            ..Default::default()
        });

        self.symbol_methods_mut(trait_id).push(method_id);
    }

    fn hash_trait(&mut self) {
        let ty = self.types.well_known("Hash");
        let trait_id = self.insert::<TraitSymbolId>(TraitSymbol {
            name: "Hash".into(),
            public: true,
            ty,
            ..Default::default()
        });

        let ty = self.resolve(ty);
        let ty = ty.as_trait().expect("`Hash` should be a trait");
        assert_eq!(ty.methods.len(), 1);
        let method_type = ty.methods[0].clone();
        let method_id = self.symbols.insert::<MethodSymbolId>(MethodSymbol {
            name: "hash".into(),
            public: true,
            owner: trait_id.into(),
            param_names: vec![],
            ty: method_type.def,
            receiver: MethodReceiverKind::Immutable,
            ..Default::default()
        });

        self.symbol_methods_mut(trait_id).push(method_id);
    }

    fn from_json_trait(&mut self) {
        let ty = self.types.well_known("FromJson");
        let trait_id = self.insert::<TraitSymbolId>(TraitSymbol {
            name: "FromJson".into(),
            public: true,
            ty,
            ..Default::default()
        });

        let ty = self.resolve(ty);
        let ty = ty.as_trait().expect("`FromJson` should be a trait");
        assert_eq!(ty.methods.len(), 1);
        let method_type = ty.methods[0].clone();
        let method_id = self.symbols.insert::<MethodSymbolId>(MethodSymbol {
            name: "fromJson".into(),
            public: true,
            owner: trait_id.into(),
            param_names: vec!["src".into()],
            ty: method_type.def,
            receiver: MethodReceiverKind::Static,
            ..Default::default()
        });

        self.symbol_methods_mut(trait_id).push(method_id);
    }

    fn make_type_param(&mut self, name: &str) -> types::TypeParam {
        let mut param = types::TypeParam {
            name: name.into(),
            ..Default::default()
        };
        param.id = self.intern_unique(param.clone());
        param
    }

    fn add_method<I>(
        &mut self,
        owner: I,
        name: &str,
        params: Vec<types::TypeId>,
        param_names: &[&str],
        return_type: types::TypeId,
    ) where
        I: Into<TypeSymbolId> + Copy,
    {
        self.add_method_helper(
            owner,
            name,
            params,
            param_names,
            return_type,
            MethodReceiverKind::Immutable,
        );
    }

    fn add_mutating_method<I>(
        &mut self,
        owner: I,
        name: &str,
        params: Vec<types::TypeId>,
        param_names: &[&str],
        return_type: types::TypeId,
    ) where
        I: Into<TypeSymbolId> + Copy,
    {
        self.add_method_helper(
            owner,
            name,
            params,
            param_names,
            return_type,
            MethodReceiverKind::Mutable,
        );
    }

    fn add_static_method<I>(
        &mut self,
        owner: I,
        name: &str,
        params: Vec<types::TypeId>,
        param_names: &[&str],
        return_type: types::TypeId,
    ) where
        I: Into<TypeSymbolId> + Copy,
    {
        self.add_method_helper(
            owner,
            name,
            params,
            param_names,
            return_type,
            MethodReceiverKind::Static,
        );
    }

    fn add_method_helper<I>(
        &mut self,
        owner: I,
        name: &str,
        params: Vec<types::TypeId>,
        param_names: &[&str],
        return_type: types::TypeId,
        receiver: MethodReceiverKind,
    ) where
        I: Into<TypeSymbolId> + Copy,
    {
        let fn_type = self.intern(types::FunctionType {
            params,
            return_type,
            ..Default::default()
        });
        let fn_symbol: MethodSymbolId = self.symbols.insert(MethodSymbol {
            name: name.into(),
            public: true,
            owner: owner.into(),
            param_names: param_names.iter().map(|&s| s.into()).collect(),
            receiver,
            ty: fn_type,
            ..Default::default()
        });
        self.symbol_methods_mut(owner).push(fn_symbol);
    }
}
