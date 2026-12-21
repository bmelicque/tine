use tine_ast as ast;
use tine_common::locations::Locatable;
use tine_ir as ir;
use tine_symbols::symbols::*;

use crate::{substitutions::SubstitutionTable, TypeChecker};

impl TypeChecker {
    pub fn visit_enum_definition(&mut self, node: ast::EnumDefinition) -> Vec<ir::Statement> {
        self.visit_meta_attributes(node.meta);
        let Some(name) = node.name else {
            self.fallback_check_enum_body(node.items);
            return vec![];
        };
        if self.check_duplicate_identifier(&name) {
            self.fallback_check_enum_body(node.items);
            return vec![];
        }
        let owner = EnumSymbol {
            public: node.public,
            docs: node.docs.map(|d| d.text),
            name: name.text.clone(),
            defined_at: name.loc,
            ..Default::default()
        };

        let (variants, method_nodes) = split_enum_body(node.items.unwrap_or(vec![]));

        let (mut self_, type_params) = self.with_type_params(node.params);

        // Variants
        let variants = variants
            .into_iter()
            .filter_map(|v| self_.visit_enum_variant(v))
            .collect::<Vec<_>>();
        let owner_id = self_.insert_enum(owner, type_params, variants, vec![]);
        let ty = self_.symbol_type_id(owner_id);

        let mut self_ = self_.with_this(ty);
        let methods =
            self_.infer_method_symbols(&method_nodes, owner_id.into(), &SubstitutionTable::new());
        let symbol = self_.symbols.get_mut(owner_id);
        symbol.methods.extend(methods.values().copied());

        let def = ir::EnumDefinition {
            loc: node.loc,
            symbol: owner_id.into(),
        };
        let mut stmts: Vec<ir::Statement> = self_
            .visit_methods(&method_nodes, methods)
            .into_iter()
            .map(Into::into)
            .collect();
        stmts.insert(0, def.into());
        stmts
    }

    fn visit_enum_variant(&mut self, variant: ast::VariantDefinition) -> Option<VariantSymbol> {
        let Some(ident) = variant.name else {
            self.fallback_check_variant_body(variant.body);
            return None;
        };
        let body = variant
            .body
            .map_or(vec![], |body| self.visit_variant_body(body));

        Some(VariantSymbol {
            docs: variant.docs.map(|d| d.text),
            name: ident.text,
            body,
            defined_at: ident.loc,
            ..Default::default()
        })
    }

    fn visit_variant_body(&mut self, body: ast::VariantBody) -> Vec<MemberSymbolId> {
        body.elements
            .into_iter()
            .enumerate()
            .map(|(i, (public, ty))| self.visit_variant_body_element(ty, public, i))
            .collect::<Vec<_>>()
    }

    fn visit_variant_body_element(
        &mut self,
        ty: ast::Type,
        public: bool,
        i: usize,
    ) -> MemberSymbolId {
        let loc = ty.loc();
        let ty = self.visit_type(ty);
        self.symbols.insert(MemberSymbol {
            name: format!("_{}", i),
            public,
            ty,
            defined_at: loc.zeroed(),
            ..Default::default()
        })
    }

    fn fallback_check_enum_body(&mut self, body: Option<Vec<ast::EnumItem>>) {
        let Some(body) = body else { return };
        body.into_iter().for_each(|item| {
            self.fallback_check_enum_item(item);
        })
    }

    fn fallback_check_enum_item(&mut self, item: ast::EnumItem) {
        match item {
            ast::EnumItem::Variant(v) => {
                self.fallback_check_variant_body(v.body);
            }
            ast::EnumItem::Method(_) => {}
        }
    }

    fn fallback_check_variant_body(&mut self, body: Option<ast::VariantBody>) {
        if let Some(body) = body {
            body.elements
                .into_iter()
                .map(|e| self.visit_type(e.1))
                .for_each(drop);
        }
    }
}

fn split_enum_body(
    body: Vec<ast::EnumItem>,
) -> (Vec<ast::VariantDefinition>, Vec<ast::MethodDefinition>) {
    let mut variants = Vec::new();
    let mut methods = Vec::new();

    for item in body {
        match item {
            ast::EnumItem::Variant(i) => variants.push(i),
            ast::EnumItem::Method(i) => methods.push(i),
        }
    }

    (variants, methods)
}

#[cfg(test)]
mod tests {
    use tine_types::{store::TypeStore, types::Type};

    use crate::utils::Ast;

    use super::*;

    #[test]
    fn test_unit_variant() {
        let node = ast::EnumDefinition {
            name: Some(Ast::identifier("Mock")),
            items: Some(vec![ast::EnumItem::Variant(Ast::variant(
                "MockVariant",
                None,
            ))]),
            ..Default::default()
        };

        let mut tc = TypeChecker::new();
        let mut stmts = tc.visit_enum_definition(node);
        let _ = stmts.remove(0).as_enum().expect("expected an enum");

        let variant = tc
            .symbols
            .find::<VariantSymbolId, _>(|s| s.name == "MockVariant")
            .expect("expected to find variant");

        assert!(matches!(tc.resolve(variant.ty), Type::Enum(_)))
    }

    #[test]
    fn test_variant_with_param() {
        let node = ast::EnumDefinition {
            name: Some(Ast::identifier("Mock")),
            items: Some(vec![ast::EnumItem::Variant(Ast::variant(
                "MockVariant",
                Some(vec![Ast::identifier("int").into()]),
            ))]),
            ..Default::default()
        };

        let mut tc = TypeChecker::new();
        let mut stmts = tc.visit_enum_definition(node);
        let _ = stmts.remove(0).as_enum().expect("expected an enum");

        let variant = tc
            .symbols
            .find::<VariantSymbolId, _>(|s| s.name == "MockVariant")
            .expect("expected to find variant");

        let Type::Function(f) = tc.resolve(variant.ty) else {
            panic!("expected a function");
        };
        assert_eq!(f.params[0], TypeStore::INTEGER);
        assert!(matches!(tc.resolve(f.return_type), Type::Enum(_)))
    }
}
