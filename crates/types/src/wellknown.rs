use crate::{store::TypeStore, types::*};

impl TypeStore {
    pub fn well_known(&self, name: &str) -> TypeId {
        *self.well_known.get(name).unwrap()
    }

    pub fn add_wellknown(&mut self) {
        // TODO: should be a trait
        let element = self.add(StructType {
            id: TypeStore::ELEMENT,
            // TODO: define fields & params
            params: vec![],
            fields: vec![],
        });
        self.add_alias(element, "Element".into());
        self.add_array();
        self.add_signal();
        self.add_listener();
        self.add_option();
        self.add_result();
        self.add_json();
        self.add_from_json();
        self.add_eq();
        self.add_hash();
        self.add_map();
    }

    fn add_array(&mut self) {
        self.add_wellknown_struct("Array");
    }
    pub fn to_array(&mut self, element_type: TypeId) -> TypeId {
        let array = self.well_known("Array");
        self.add(TypeRef::new(array, vec![element_type]))
    }
    pub fn array_param(&self) -> TypeId {
        let array_id = self.well_known("Array");
        let array = self.get(array_id).as_struct().unwrap();
        array.params[0].id
    }
    pub fn is_array_id(&self, id: TypeId) -> bool {
        id == self.well_known("Array")
    }

    fn add_signal(&mut self) {
        self.add_wellknown_struct("Signal");
    }
    pub fn to_signal(&mut self, target_type: TypeId) -> TypeId {
        let signal = self.well_known("Signal");
        self.add(TypeRef::new(signal, vec![target_type]))
    }
    pub fn signal_param(&self) -> TypeId {
        let signal_id = self.well_known("Signal");
        let signal = self.get(signal_id).as_struct().unwrap();
        signal.params[0].id
    }

    fn add_listener(&mut self) {
        self.add_wellknown_struct("Listener");
    }
    pub fn to_listener(&mut self, target_type: TypeId) -> TypeId {
        let listener = self.well_known("Listener");
        self.add(TypeRef::new(listener, vec![target_type]))
    }
    pub fn listener_param(&self) -> TypeId {
        let listener_id = self.well_known("Listener");
        let listener = self.get(listener_id).as_struct().unwrap();
        listener.params[0].id
    }

    // Check if the given `id` is for `Signal` or `Listener`
    pub fn is_signal_or_listener_id(&self, id: TypeId) -> bool {
        id == self.well_known("Signal") || id == self.well_known("Listener")
    }

    pub fn is_reactive(&self, id: TypeId) -> bool {
        if self.is_signal_or_listener_id(id) {
            return true;
        }
        match self.get(id) {
            Type::Ref(r) => self.is_signal_or_listener_id(r.target),
            _ => false,
        }
    }

    fn add_option(&mut self) {
        let some_param = self.add_param("T".into(), None);
        let some = Variant::new("Some".into(), vec![some_param.id]);
        let none = Variant::new("None".into(), vec![]);
        let id = self.add_unique(EnumType {
            variants: vec![some, none],
            params: vec![some_param],
            ..Default::default()
        });
        self.add_alias(id, "Option".into());
        self.well_known.insert("Option".into(), id);
    }

    pub fn to_option(&mut self, some_type: TypeId) -> TypeId {
        let option = self.well_known("Option");
        self.add(TypeRef::new(option, vec![some_type]))
    }
    pub fn option_param(&self) -> TypeId {
        let option_id = self.well_known("Option");
        let option = self.get(option_id).as_enum().unwrap();
        option.params[0].id
    }

    fn add_result(&mut self) {
        let ok_param = self.add_param("T".into(), None);
        let ok = Variant::new("Ok".into(), vec![ok_param.id]);
        let error_param = self.add_param("E".into(), None);
        let error = Variant::new("Error".into(), vec![error_param.id]);
        let result_id = self.add_unique(EnumType {
            variants: vec![ok, error],
            params: vec![ok_param, error_param],
            ..Default::default()
        });
        self.add_alias(result_id, "Result".into());
        self.well_known.insert("Result".into(), result_id);
    }
    pub fn to_result(&mut self, ok: TypeId, error: TypeId) -> TypeId {
        let map = self.well_known("Result");
        self.add(TypeRef::new(map, vec![ok, error]))
    }

    fn add_json(&mut self) {
        let id = self.add_unique(StructType::default());
        self.add_alias(id, "Json".to_string());
        self.well_known.insert("Json".into(), id);

        let id = self.add_unique(StructType::default());
        self.add_alias(id, "JsonObject".to_string());
        self.well_known.insert("JsonObject".into(), id);
    }

    fn add_from_json(&mut self) {
        let self_type = self.add(Type::SelfType);
        let return_type = self.to_result(self_type, TypeStore::STRING);
        let method = self.add(FunctionType {
            type_params: vec![],
            params: vec![TypeStore::STRING],
            return_type,
        });

        let id = self.add(TraitType {
            methods: vec![TraitMethod {
                name: "fromJson".into(),
                def: method,
            }],
            ..Default::default()
        });
        self.add_alias(id, "FromJson".to_string());
        self.well_known.insert("FromJson".into(), id);
    }

    fn add_eq(&mut self) {
        let self_type = self.add(Type::SelfType);

        let expected_method_type = self.arena.len() as TypeId;

        let eq_method_type = self.add(FunctionType {
            params: vec![self_type],
            type_params: vec![],
            return_type: TypeStore::BOOLEAN,
        });

        let eq_trait_type = self.add(TraitType {
            params: vec![],
            methods: vec![TraitMethod {
                name: "eq".into(),
                def: expected_method_type,
            }],
        });

        assert_eq!(expected_method_type, eq_method_type);

        self.add_alias(eq_trait_type, "Eq".into());
        self.well_known.insert("Eq".into(), eq_trait_type);
    }

    fn add_hash(&mut self) {
        let method_type = self.add(FunctionType {
            params: vec![],
            type_params: vec![],
            return_type: TypeStore::INTEGER,
        });

        let trait_type = self.add(TraitType {
            params: vec![],
            methods: vec![TraitMethod::new("hash".into(), method_type)],
        });

        self.add_alias(trait_type, "Hash".into());
        self.well_known.insert("Hash".into(), trait_type);
    }

    fn add_map(&mut self) {
        let eq_trait = self.well_known("Eq");
        let hash_trait = self.well_known("Hash");
        let key_param = self.add_param("K".into(), Some(vec![eq_trait, hash_trait]));
        let value_param = self.add_param("V".into(), None);

        let entry = self.add(TupleType::from(vec![key_param.id, value_param.id]));
        let entries = self.to_array(entry);
        let id = self.add_unique(StructType {
            params: vec![key_param, value_param],
            fields: vec![StructField::new("entries".to_string(), entries)],
            ..Default::default()
        });
        self.add_alias(id, "Map".to_string());
        self.well_known.insert("Map".into(), id);
    }
    pub fn to_map(&mut self, key_type: TypeId, value_type: TypeId) -> TypeId {
        let map = self.well_known("Map");
        self.add(TypeRef::new(map, vec![key_type, value_type]))
    }

    fn add_wellknown_struct(&mut self, name: &str) {
        let param = self.add_param("T".into(), None);

        let id = self.add_unique(StructType {
            fields: vec![StructField::new("inner".into(), param.id)],
            params: vec![param],
            ..Default::default()
        });
        self.add_alias(id, name.to_string());
        self.well_known.insert(name.into(), id);
    }
}
