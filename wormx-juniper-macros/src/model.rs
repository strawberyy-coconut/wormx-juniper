use quote::format_ident;
use syn::{GenericArgument, Ident, PathArguments, Type};

pub(crate) struct Column {
    pub(crate) ident: Ident,
    pub(crate) ty: Type,
    pub(crate) map: TypeMap,
    pub(crate) primary_key: bool,
    pub(crate) has_default: bool,
    pub(crate) identity: bool,
    pub(crate) generated: bool,
}

pub(crate) struct Relation {
    pub(crate) ident: Ident,
    pub(crate) target: Ident,
    pub(crate) target_path: syn::Path,
    pub(crate) kind: RelationKind,
}

pub(crate) enum RelationKind {
    HasMany,
    BelongsToNullable,
    BelongsTo,
}

pub(crate) struct TypeMap {
    pub(crate) inner: Type,
    pub(crate) nullable: bool,
    pub(crate) kind: ScalarKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScalarKind {
    String,
    I64,
    I32,
    F64,
    Bool,
    Other,
}

pub(crate) fn parse_option_inner(ty: &Type) -> Option<Type> {
    let Type::Path(path) = ty else { return None };
    if path.qself.is_some() {
        return None;
    }
    let last = path.path.segments.last()?;
    if last.ident != "Option" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    args.args.iter().find_map(|arg| match arg {
        GenericArgument::Type(inner) => Some(inner.clone()),
        _ => None,
    })
}

pub(crate) fn classify_scalar(ty: &Type) -> ScalarKind {
    let Type::Path(path) = ty else {
        return ScalarKind::Other;
    };
    if path.qself.is_some() {
        return ScalarKind::Other;
    }
    let Some(last) = path.path.segments.last() else {
        return ScalarKind::Other;
    };
    match last.ident.to_string().as_str() {
        "String" => ScalarKind::String,
        "i64" => ScalarKind::I64,
        "i32" => ScalarKind::I32,
        "f64" => ScalarKind::F64,
        "bool" => ScalarKind::Bool,
        _ => ScalarKind::Other,
    }
}

pub(crate) fn parse_deferred(ty: &Type) -> Option<Type> {
    let Type::Path(path) = ty else { return None };
    if path.qself.is_some() {
        return None;
    }
    let last = path.path.segments.last()?;
    if last.ident != "Deferred" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    args.args.iter().find_map(|arg| match arg {
        GenericArgument::Type(inner) => Some(inner.clone()),
        _ => None,
    })
}

pub(crate) fn target_path_and_ident(ty: &Type, suffix: &str) -> syn::Result<(syn::Path, Ident)> {
    let Type::Path(path) = ty else {
        return Err(syn::Error::new_spanned(
            ty,
            "unsupported relation target type",
        ));
    };
    let mut path = path.path.clone();
    let last = path
        .segments
        .last_mut()
        .ok_or_else(|| syn::Error::new_spanned(ty, "empty relation target path"))?;
    let target = last.ident.clone();
    last.ident = format_ident!("{}{}", target, suffix);
    Ok((path, target))
}

pub(crate) fn parse_doc_flags(attrs: &[syn::Attribute]) -> (bool, bool, bool, bool) {
    let mut flags = (false, false, false, false);
    for attr in attrs {
        if !attr.path().is_ident("doc") {
            continue;
        }
        if let syn::Meta::NameValue(nv) = &attr.meta
            && let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s),
                ..
            }) = &nv.value
        {
            let text = s.value();
            if text.starts_with("SQL type:") {
                if text.contains("primary key") {
                    flags.0 = true;
                }
                if text.contains("has default") || text.contains("default `") {
                    flags.1 = true;
                }
                if text.contains("identity") {
                    flags.2 = true;
                }
                if text.contains("generated") {
                    flags.3 = true;
                }
            }
        }
    }
    flags
}

pub(crate) fn map_type(ty: &Type) -> TypeMap {
    if let Some(inner) = parse_option_inner(ty) {
        let kind = classify_scalar(&inner);
        TypeMap {
            inner,
            nullable: true,
            kind,
        }
    } else {
        let kind = classify_scalar(ty);
        TypeMap {
            inner: ty.clone(),
            nullable: false,
            kind,
        }
    }
}

pub(crate) fn parse_vec_inner(ty: &Type) -> Option<Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    if last.ident != "Vec" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    args.args.iter().find_map(|arg| match arg {
        GenericArgument::Type(inner) => Some(inner.clone()),
        _ => None,
    })
}
