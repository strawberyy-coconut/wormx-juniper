use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Ident, Type};

use crate::model::{ScalarKind, TypeMap, map_type};

pub(crate) fn graphql_type(ty: &Type) -> syn::Result<TokenStream2> {
    let map = map_type(ty);
    let inner = match map.kind {
        ScalarKind::I64 => quote!(::wormx_juniper::BigInt),
        ScalarKind::String => quote!(::std::string::String),
        ScalarKind::I32 => quote!(i32),
        ScalarKind::F64 => quote!(f64),
        ScalarKind::Bool => quote!(bool),
        ScalarKind::Other => {
            let ty = &map.inner;
            quote!(#ty)
        }
    };
    if map.nullable {
        Ok(quote!(::std::option::Option<#inner>))
    } else {
        Ok(inner)
    }
}

pub(crate) fn graphql_output_expr(ident: &Ident, ty: &Type) -> syn::Result<TokenStream2> {
    let map = map_type(ty);
    let base = quote!(self.row.#ident);
    let inner = match map.kind {
        ScalarKind::I64 => {
            if map.nullable {
                quote!(#base.map(::wormx_juniper::BigInt))
            } else {
                quote!(::wormx_juniper::BigInt(#base))
            }
        }
        ScalarKind::String => quote!(#base.clone()),
        ScalarKind::I32 | ScalarKind::F64 | ScalarKind::Bool => quote!(#base),
        ScalarKind::Other => quote!(#base.clone()),
    };
    Ok(inner)
}

fn filter_type(ty: &Type) -> syn::Result<TokenStream2> {
    let map = map_type(ty);
    Ok(match map.kind {
        ScalarKind::String => quote!(::wormx_juniper::filters::StringFilter),
        ScalarKind::I64 => quote!(::wormx_juniper::filters::BigIntFilter),
        ScalarKind::I32 => quote!(::wormx_juniper::filters::IntFilter),
        ScalarKind::F64 => quote!(::wormx_juniper::filters::FloatFilter),
        ScalarKind::Bool => quote!(::wormx_juniper::filters::BoolFilter),
        ScalarKind::Other => {
            return Err(syn::Error::new_spanned(
                ty,
                "wormx-juniper does not yet have a filter mapping for this column type",
            ));
        }
    })
}

pub(crate) fn filter_input_type(ty: &Type) -> syn::Result<TokenStream2> {
    let inner = filter_type(ty)?;
    Ok(quote!(::std::option::Option<#inner>))
}

pub(crate) fn scalar_input_type_from_ty(ty: &Type) -> syn::Result<TokenStream2> {
    let map = map_type(ty);
    match map.kind {
        ScalarKind::I64 => Ok(quote!(::wormx_juniper::BigInt)),
        ScalarKind::String => Ok(quote!(::std::string::String)),
        ScalarKind::I32 => Ok(quote!(i32)),
        ScalarKind::F64 => Ok(quote!(f64)),
        ScalarKind::Bool => Ok(quote!(bool)),
        ScalarKind::Other => {
            let inner = &map.inner;
            Ok(quote!(#inner))
        }
    }
}

pub(crate) fn input_to_value(map: &TypeMap, value: TokenStream2) -> TokenStream2 {
    match map.kind {
        ScalarKind::I64 => {
            if map.nullable {
                quote!(#value.map(|v| v.0))
            } else {
                quote!(#value.0)
            }
        }
        _ => value,
    }
}
