use tine_symbols::{symbols::*, table::SymbolIndex};
use tine_types::types::*;

use crate::TypeChecker;

impl TypeChecker {
    pub(crate) fn insert<I>(&mut self, s: I::SymbolKind) -> I
    where
        I: SymbolIndex + Clone + Into<SymbolId>,
    {
        let name = s.name().to_string();
        let id: I = self.symbols.insert(s);
        self.current_scope().bind(name, id.clone().into());
        id
    }

    pub(crate) fn insert_struct(
        &mut self,
        struct_: StructSymbol,
        members: Vec<MemberSymbol>,
        methods: Vec<MethodSymbol>,
    ) {
        let owner = self.insert::<StructSymbolId>(struct_);

        let members = members
            .into_iter()
            .map(|member| {
                self.insert::<MemberSymbolId>(MemberSymbol {
                    owner: owner.into(),
                    ..member
                })
            })
            .collect::<Vec<_>>();

        let methods = self.insert_methods(methods, owner.into());

        let owner = self.symbols.get_mut(owner);
        owner.members.extend(members);
        owner.methods.extend(methods);
    }

    pub(crate) fn insert_enum(
        &mut self,
        enum_: EnumSymbol,
        enum_params: Vec<TypeParam>,
        variants: Vec<VariantSymbol>,
        methods: Vec<MethodSymbol>,
    ) -> EnumSymbolId {
        let owner_id = self.insert::<EnumSymbolId>(enum_);
        let variant_types = variants.iter().map(|v| self.variant_type(v)).collect();
        let owner_type = self.intern_unique(EnumType {
            params: enum_params,
            variants: variant_types,
            ..Default::default()
        });

        let variants = variants
            .into_iter()
            .map(|v| self.insert_variant(v, owner_id, owner_type))
            .collect::<Vec<_>>();

        let methods = self.insert_methods(methods, owner_id.into());

        let owner = self.symbols.get_mut(owner_id);
        owner.variants.extend(variants);
        owner.methods.extend(methods);
        owner_id
    }

    fn variant_type(&mut self, variant: &VariantSymbol) -> Variant {
        let name = variant.name.clone();
        let args = variant
            .body
            .iter()
            .map(|member| self.symbol_type_id(*member))
            .collect();
        Variant { name, args }
    }

    fn insert_variant(
        &mut self,
        mut variant: VariantSymbol,
        owner: EnumSymbolId,
        owner_type: TypeId,
    ) -> VariantSymbolId {
        variant.owner = owner.into();
        variant.ty = self.variant_symbol_type(&variant, owner_type);
        for member in &variant.body {
            self.symbols.get_mut(*member).owner = owner.into();
        }
        self.insert::<VariantSymbolId>(variant)
    }

    fn variant_symbol_type(&mut self, variant: &VariantSymbol, owner_type: TypeId) -> TypeId {
        if variant.body.is_empty() {
            return owner_type;
        }
        let params = variant
            .body
            .iter()
            .map(|m| self.symbol_type_id(*m))
            .collect();
        self.intern(FunctionType {
            type_params: vec![],
            params,
            return_type: owner_type,
        })
    }

    fn insert_methods(
        &mut self,
        methods: Vec<MethodSymbol>,
        owner: TypeSymbolId,
    ) -> Vec<MethodSymbolId> {
        methods
            .into_iter()
            .map(|method| self.insert::<MethodSymbolId>(MethodSymbol { owner, ..method }))
            .collect::<Vec<_>>()
    }
}
