use tine_types::{
    store::TypeStore,
    types::{Type, TypeId},
};

use crate::{symbols::*, table::SymbolTable};

pub mod symbols;
pub mod table;

pub fn get_type_symbol_id(
    symbols: &SymbolTable,
    types: &TypeStore,
    mut ty: TypeId,
) -> Option<TypeSymbolId> {
    while let Type::Ref(r) = types.get(ty) {
        ty = r.target
    }
    symbols
        .find_id::<StructSymbolId, _>(|s| s.ty == ty)
        .map(Into::into)
        .or_else(|| {
            symbols
                .find_id::<EnumSymbolId, _>(|s| s.ty == ty)
                .map(Into::into)
        })
        .or_else(|| {
            symbols
                .find_id::<PrimitiveTypeSymbolId, _>(|s| s.ty == ty)
                .map(Into::into)
        })
        .or_else(|| {
            symbols
                .find_id::<TraitSymbolId, _>(|s| s.ty == ty)
                .map(Into::into)
        })
        .or_else(|| {
            symbols
                .find_id::<TypeAliasSymbolId, _>(|s| s.ty == ty)
                .map(Into::into)
        })
}
