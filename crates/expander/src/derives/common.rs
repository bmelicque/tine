use tine_ast::{Identifier, NamedType, ParamBinder, Type};
use tine_common::locations::Location;

pub fn derive_implemented_type(
    name: &Option<Identifier>,
    params: &Option<Vec<Identifier>>,
    loc: Location,
) -> NamedType {
    let name = name.as_ref().unwrap();
    let args = derive_type_args(params, loc);
    NamedType {
        loc,
        name: name.clone(),
        args,
    }
}

fn derive_type_args(params: &Option<Vec<Identifier>>, loc: Location) -> Option<Vec<Type>> {
    params
        .as_ref()?
        .iter()
        .map(|param| derive_type_arg(param, loc).into())
        .collect::<Vec<_>>()
        .into()
}

fn derive_type_arg(param: &Identifier, loc: Location) -> Identifier {
    Identifier::new(param.as_str().to_string(), loc)
}

pub fn derive_param_binders(
    params: &Option<Vec<Identifier>>,
    trait_: &str,
    loc: Location,
) -> Option<Vec<ParamBinder>> {
    params
        .as_ref()?
        .iter()
        .map(|param| derive_param_binder(param, trait_, loc))
        .collect::<Vec<_>>()
        .into()
}

fn derive_param_binder(param: &Identifier, trait_: &str, loc: Location) -> ParamBinder {
    let param = derive_type_arg(param, loc);
    let constraint = Identifier::new(trait_.into(), loc);
    ParamBinder {
        loc,
        param,
        constraints: Some(vec![constraint]),
    }
}
