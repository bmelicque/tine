use tine_ast as ast;
use tine_symbols::symbols::TraitSymbolId;

use crate::TypeChecker;

impl TypeChecker {
    /// Do extra stuff with meta attributes.
    ///
    /// By this point, attributes should have already be expanded in the
    /// expander phase. This method only add `reads` to the relevant traits.
    pub fn visit_meta_attributes(&mut self, meta: Option<Vec<ast::MetaAttribute>>) {
        let Some(meta) = meta else { return };

        meta.into_iter()
            .filter_map(|m| Some((m.name.clone()?, m.args.clone())))
            .for_each(|(n, args)| self.visit_meta_attribute(n, args));
    }

    fn visit_meta_attribute(&mut self, name: ast::Identifier, args: Option<Vec<ast::Identifier>>) {
        match name.as_str() {
            "derive" => self.visit_derive_attribute(args),
            _ => {}
        }
    }

    fn visit_derive_attribute(&mut self, traits: Option<Vec<ast::Identifier>>) {
        let Some(traits) = traits else { return };
        for trait_ in traits {
            let name = trait_.as_str();
            let loc = trait_.loc;
            let symbol = self.symbols.find_id::<TraitSymbolId, _>(|s| s.name == name);
            let Some(symbol) = symbol else { continue };
            self.symbols.get_mut(symbol).access.read(loc);
        }
    }
}
