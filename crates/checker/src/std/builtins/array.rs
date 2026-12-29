use tine_symbols::symbols::*;
use tine_types::{store::TypeStore, types::*};

use crate::TypeChecker;

impl TypeChecker {
    pub(super) fn array_builtin(&mut self) {
        let ty = self.types.well_known("Array");
        let array_symbol = self.insert::<StructSymbolId>(StructSymbol {
            name: "Array".into(),
            public: true,
            ty,
            ..Default::default()
        });

        self.add_method(array_symbol, "length", vec![], &[], TypeStore::INTEGER);

        let array_param = self.types.array_param();
        let return_type = self.types.to_option(array_param);
        self.add_method(
            array_symbol,
            "get",
            vec![TypeStore::INTEGER],
            &["index"],
            return_type,
        );

        self.add_mutating_method(
            array_symbol,
            "set",
            vec![TypeStore::INTEGER, array_param],
            &["index", "value"],
            TypeStore::BOOLEAN,
        );

        self.add_mutating_method(
            array_symbol,
            "push",
            vec![array_param],
            &["element"],
            TypeStore::UNIT,
        );

        self.add_mutating_method(array_symbol, "pop", vec![], &[], return_type);

        let json = self.types.well_known("Json");
        let from_json_return = self.result_type(ty, TypeStore::STRING);
        self.add_static_method(
            array_symbol,
            "fromJson",
            vec![TypeStore::STRING],
            &["src"],
            from_json_return,
        );
        self.add_static_method(
            array_symbol,
            "fromJsonValue",
            vec![json],
            &["src"],
            from_json_return,
        );

        self.array_map(array_symbol);
        self.array_filter(array_symbol);
    }

    fn array_map(&mut self, array_symbol: StructSymbolId) {
        let mut type_param = TypeParam {
            name: "U".into(),
            ..Default::default()
        };
        type_param.id = self.intern_unique(type_param.clone());
        let array_param = self.types.array_param();
        let cb_type = self.intern(FunctionType {
            type_params: vec![],
            params: vec![array_param],
            return_type: type_param.id,
        });
        let return_type = self.types.to_array(type_param.id);
        let fn_type = self.intern(FunctionType {
            type_params: vec![type_param],
            params: vec![cb_type],
            return_type,
        });
        let map_method_symbol: MethodSymbolId = self.symbols.insert(MethodSymbol {
            name: "map".into(),
            public: true,
            owner: array_symbol.into(),
            param_names: vec!["f".into()],
            receiver: MethodReceiverKind::Immutable,
            ty: fn_type,
            ..Default::default()
        });
        self.symbol_methods_mut(array_symbol)
            .push(map_method_symbol);
    }

    fn array_filter(&mut self, array_symbol: StructSymbolId) {
        let array_param = self.types.array_param();
        let predicate_type = self.intern(FunctionType {
            type_params: vec![],
            params: vec![array_param],
            return_type: TypeStore::BOOLEAN,
        });
        let return_type = self.types.to_array(array_param);
        let fn_type = self.intern(FunctionType {
            type_params: vec![],
            params: vec![predicate_type],
            return_type,
        });
        let filter_method_symbol: MethodSymbolId = self.symbols.insert(MethodSymbol {
            name: "filter".into(),
            public: true,
            owner: array_symbol.into(),
            param_names: vec!["predicate".into()],
            receiver: MethodReceiverKind::Immutable,
            ty: fn_type,
            ..Default::default()
        });
        self.symbol_methods_mut(array_symbol)
            .push(filter_method_symbol);
    }
}
