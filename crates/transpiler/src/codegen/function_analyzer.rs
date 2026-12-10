//! This module explores function definitions accross the program to detect
//! function bodies that contain static method calls on type param.
//!
//! A simple example would be:
//! ```tine
//! fn parse<T: FromJson>(src: str) -> T {
//!     T.fromJson(src)
//! }
//! ```
//!
//! In the example above, the runtime needs to know what `T` is to correctly
//! call the `fromJson` method.
//!
//! Since the `parse` function's runtime implementation needs to what the
//! concrete type constructor is, it will be generated like this:
//! ```js
//! function parse(T, src) {
//!     return T.fromJson(src)
//! }
//! ```
//! Knowing whether the constructor is needed at runtime cannot be derived only
//! from the function's signature, hence this module.

use tine_ir::*;
use tine_symbols::{symbols::*, table::SymbolTable};
use tine_types::{store::TypeStore, types};

pub fn find_params_used_as_static_hosts(
    program: &Program,
    symbols: &SymbolTable,
    types: &TypeStore,
) -> Vec<types::TypeParam> {
    program
        .walk()
        .filter_map(|node| node.as_expression())
        .filter_map(|expr| expr.as_identifier())
        .filter_map(|ident| ident.symbol.as_method())
        .filter_map(|method| handle_method(method, symbols, types))
        .collect()
}

fn handle_method(
    method: MethodSymbolId,
    symbols: &SymbolTable,
    types: &TypeStore,
) -> Option<types::TypeParam> {
    let symbol = symbols.get(method);
    let owner = symbol.owner;
    let owner_type = symbols.get_symbol(owner.into()).ty();
    types.get(owner_type).as_param().cloned()
}
