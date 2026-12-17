use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, quote};
use syn::Ident;

use crate::model::{Column, Relation};

pub(crate) fn entity_bounds_tokens(
    ident: &Ident,
    columns: &[Column],
    relations: &[Relation],
) -> TokenStream2 {
    let d = quote!(D);
    let db = quote!(<#d as ::wormx_juniper::wormx_core::Dialect>::DB);
    let row = quote!(<#db as ::wormx_juniper::__private::sqlx_core::database::Database>::Row);
    let mut preds = Vec::new();
    preds.push(quote!(#d: ::wormx_juniper::wormx_core::Dialect + ::std::clone::Clone + ::std::marker::Send + ::std::marker::Sync + 'static));
    preds.push(quote!(#db: ::wormx_juniper::__private::sqlx_core::database::Database));
    preds.push(quote!(<#db as ::wormx_juniper::__private::sqlx_core::database::Database>::Arguments: ::wormx_juniper::__private::sqlx_core::arguments::IntoArguments<#db>));
    preds.push(quote!(for<'__c> &'__c mut <#db as ::wormx_juniper::__private::sqlx_core::database::Database>::Connection: ::wormx_juniper::__private::sqlx_core::executor::Executor<'__c, Database = #db>));
    preds.push(quote!(#ident: ::wormx_juniper::wormx_core::Table + ::std::marker::Send + ::std::marker::Unpin + for<'__r> ::wormx_juniper::__private::sqlx_core::from_row::FromRow<'__r, #row>));
    preds.push(quote!(for<'__i> &'__i str: ::wormx_juniper::__private::sqlx_core::column::ColumnIndex<#row>));
    preds.push(quote!(usize: ::wormx_juniper::__private::sqlx_core::column::ColumnIndex<#row>));
    preds.push(quote!(i64: for<'__q> ::wormx_juniper::__private::sqlx_core::decode::Decode<'__q, #db> + ::wormx_juniper::__private::sqlx_core::types::Type<#db>));
    let mut seen = std::collections::HashSet::new();
    for col in columns {
        let full = &col.ty;
        let inner = &col.map.inner;
        let full_key = full.to_token_stream().to_string();
        if seen.insert(("full", full_key)) {
            preds.push(quote!(#full: for<'__r> ::wormx_juniper::__private::sqlx_core::decode::Decode<'__r, #db> + ::wormx_juniper::__private::sqlx_core::types::Type<#db>));
        }
        let inner_key = inner.to_token_stream().to_string();
        if seen.insert(("inner", inner_key)) {
            preds.push(quote!(#inner: ::std::clone::Clone + ::std::marker::Send + 'static + for<'__q> ::wormx_juniper::__private::sqlx_core::encode::Encode<'__q, #db> + for<'__q> ::wormx_juniper::__private::sqlx_core::decode::Decode<'__q, #db> + ::wormx_juniper::__private::sqlx_core::types::Type<#db>));
        }
    }
    for rel in relations {
        let target = &rel.target;
        let key = target.to_string();
        if seen.insert(("target", key)) {
            preds.push(quote!(#target: ::wormx_juniper::wormx_core::Table + ::std::clone::Clone + ::std::marker::Send + ::std::marker::Unpin + for<'__r> ::wormx_juniper::__private::sqlx_core::from_row::FromRow<'__r, #row>));
        }
    }
    quote!(#(#preds),*)
}

pub(crate) fn mutation_bounds_tokens(
    ident: &Ident,
    columns: &[Column],
    relations: &[Relation],
) -> TokenStream2 {
    let base = entity_bounds_tokens(ident, columns, relations);
    quote!(#base, D: ::wormx_juniper::wormx_core::SupportsReturning)
}
