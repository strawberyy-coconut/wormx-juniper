use proc_macro2::TokenStream as TokenStream2;
use quote::{ToTokens, quote};
use syn::Ident;

use crate::model::{Column, ScalarKind};
use crate::types::filter_input_type;

pub(crate) fn expand_filter(
    ident: &Ident,
    filter_ident: &Ident,
    columns: &[Column],
) -> syn::Result<TokenStream2> {
    let filter_fields = columns
        .iter()
        // Columns outside the built-in scalar set (dates, decimals, ...) are
        // exposed on the GraphQL object but have no generated filter input.
        .filter(|col| !matches!(col.map.kind, ScalarKind::Other))
        .map(|col| {
            let field_ident = &col.ident;
            let ty = filter_input_type(&col.ty)?;
            Ok(quote! { pub #field_ident: #ty })
        })
        .collect::<syn::Result<Vec<_>>>()?;
    let filter_checks = columns.iter().map(|col| filter_check_tokens(ident, col));
    let filter_bounds = filter_bounds_tokens(columns);

    Ok(quote! {
        #[derive(Debug, Clone, Default, ::juniper::GraphQLInputObject)]
        pub struct #filter_ident {
            #(#filter_fields,)*
            #[graphql(name = "and")]
            pub and_: ::std::option::Option<::std::vec::Vec<#filter_ident>>,
            #[graphql(name = "or")]
            pub or_: ::std::option::Option<::std::vec::Vec<#filter_ident>>,
            #[graphql(name = "not")]
            pub not_: ::std::option::Option<::std::boxed::Box<#filter_ident>>,
        }

        impl #filter_ident {
            pub fn to_expr<D>(&self) -> ::std::option::Option<::wormx_juniper::wormx_core::Expr<bool, D>>
            where
                #filter_bounds
            {
                let mut parts: ::std::vec::Vec<::wormx_juniper::wormx_core::Expr<bool, D>> = ::std::vec::Vec::new();
                #(#filter_checks)*
                if let ::std::option::Option::Some(list) = &self.and_ {
                    for sub in list {
                        if let ::std::option::Option::Some(expr) = sub.to_expr::<D>() {
                            parts.push(expr);
                        }
                    }
                }
                let mut base = parts.into_iter().reduce(|a, b| a.and(b));
                if let ::std::option::Option::Some(list) = &self.or_ {
                    let mut or_parts = ::std::vec::Vec::new();
                    for sub in list {
                        if let ::std::option::Option::Some(expr) = sub.to_expr::<D>() {
                            or_parts.push(expr);
                        }
                    }
                    if let ::std::option::Option::Some(or_expr) = or_parts.into_iter().reduce(|a, b| a.or(b)) {
                        base = match base {
                            ::std::option::Option::Some(expr) => ::std::option::Option::Some(expr.and(or_expr)),
                            ::std::option::Option::None => ::std::option::Option::Some(or_expr),
                        };
                    }
                }
                if let ::std::option::Option::Some(not) = &self.not_ {
                    if let ::std::option::Option::Some(expr) = not.as_ref().to_expr::<D>() {
                        let negated = expr.not();
                        base = match base {
                            ::std::option::Option::Some(expr) => ::std::option::Option::Some(expr.and(negated)),
                            ::std::option::Option::None => ::std::option::Option::Some(negated),
                        };
                    }
                }
                base
            }
        }
    })
}

fn filter_check_tokens(entity: &Ident, col: &Column) -> TokenStream2 {
    let field_ident = &col.ident;
    let filter_ident = &col.ident;
    let accessor = quote!(#entity::fields().#field_ident());
    match col.map.kind {
        ScalarKind::String => quote! {
            if let ::std::option::Option::Some(filter) = &self.#filter_ident {

                if let ::std::option::Option::Some(v) = &filter.eq {
                    parts.push(#accessor.eq::<D, _>(v.clone()));
                }
                if let ::std::option::Option::Some(v) = &filter.ne {
                    parts.push(#accessor.ne::<D, _>(v.clone()));
                }
                if let ::std::option::Option::Some(v) = &filter.r#in {
                    parts.push(#accessor.in_list::<D, _, _>(v.clone()));
                }
                if let ::std::option::Option::Some(v) = &filter.not_in {
                    parts.push(#accessor.not_in_list::<D, _, _>(v.clone()));
                }
                if let ::std::option::Option::Some(v) = &filter.contains {
                    parts.push(#accessor.like::<D, _>(format!("%{}%", ::wormx_juniper::filters::escape_like(v))));
                }
                if let ::std::option::Option::Some(v) = &filter.starts_with {
                    parts.push(#accessor.like::<D, _>(format!("{}%", ::wormx_juniper::filters::escape_like(v))));
                }
                if let ::std::option::Option::Some(v) = &filter.ends_with {
                    parts.push(#accessor.like::<D, _>(format!("%{}", ::wormx_juniper::filters::escape_like(v))));
                }
                if let ::std::option::Option::Some(v) = &filter.like {
                    parts.push(#accessor.like::<D, _>(v.clone()));
                }
                if let ::std::option::Option::Some(v) = filter.is_null {
                    if v {
                        parts.push(#accessor.is_null::<D>());
                    } else {
                        parts.push(#accessor.is_not_null::<D>());
                    }
                }
            }
        },
        ScalarKind::I64 => quote! {
            if let ::std::option::Option::Some(filter) = &self.#filter_ident {

                if let ::std::option::Option::Some(v) = &filter.eq {
                    parts.push(#accessor.eq::<D, _>(v.0));
                }
                if let ::std::option::Option::Some(v) = &filter.ne {
                    parts.push(#accessor.ne::<D, _>(v.0));
                }
                if let ::std::option::Option::Some(v) = &filter.gt {
                    parts.push(#accessor.gt::<D, _>(v.0));
                }
                if let ::std::option::Option::Some(v) = &filter.gte {
                    parts.push(#accessor.ge::<D, _>(v.0));
                }
                if let ::std::option::Option::Some(v) = &filter.lt {
                    parts.push(#accessor.lt::<D, _>(v.0));
                }
                if let ::std::option::Option::Some(v) = &filter.lte {
                    parts.push(#accessor.le::<D, _>(v.0));
                }
                if let ::std::option::Option::Some(v) = &filter.r#in {
                    parts.push(#accessor.in_list::<D, _, _>(v.iter().map(|x| x.0).collect::<::std::vec::Vec<_>>()));
                }
                if let ::std::option::Option::Some(v) = &filter.not_in {
                    parts.push(#accessor.not_in_list::<D, _, _>(v.iter().map(|x| x.0).collect::<::std::vec::Vec<_>>()));
                }
                if let ::std::option::Option::Some(v) = filter.is_null {
                    if v {
                        parts.push(#accessor.is_null::<D>());
                    } else {
                        parts.push(#accessor.is_not_null::<D>());
                    }
                }
            }
        },
        ScalarKind::I32 => quote! {
            if let ::std::option::Option::Some(filter) = &self.#filter_ident {

                if let ::std::option::Option::Some(v) = filter.eq { parts.push(#accessor.eq::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.ne { parts.push(#accessor.ne::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.gt { parts.push(#accessor.gt::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.gte { parts.push(#accessor.ge::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.lt { parts.push(#accessor.lt::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.lte { parts.push(#accessor.le::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = &filter.r#in { parts.push(#accessor.in_list::<D, _, _>(v.clone())); }
                if let ::std::option::Option::Some(v) = &filter.not_in { parts.push(#accessor.not_in_list::<D, _, _>(v.clone())); }
                if let ::std::option::Option::Some(v) = filter.is_null {
                    if v { parts.push(#accessor.is_null::<D>()); } else { parts.push(#accessor.is_not_null::<D>()); }
                }
            }
        },
        ScalarKind::F64 => quote! {
            if let ::std::option::Option::Some(filter) = &self.#filter_ident {

                if let ::std::option::Option::Some(v) = filter.eq { parts.push(#accessor.eq::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.ne { parts.push(#accessor.ne::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.gt { parts.push(#accessor.gt::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.gte { parts.push(#accessor.ge::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.lt { parts.push(#accessor.lt::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.lte { parts.push(#accessor.le::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = &filter.r#in { parts.push(#accessor.in_list::<D, _, _>(v.clone())); }
                if let ::std::option::Option::Some(v) = &filter.not_in { parts.push(#accessor.not_in_list::<D, _, _>(v.clone())); }
                if let ::std::option::Option::Some(v) = filter.is_null {
                    if v { parts.push(#accessor.is_null::<D>()); } else { parts.push(#accessor.is_not_null::<D>()); }
                }
            }
        },
        ScalarKind::Bool => quote! {
            if let ::std::option::Option::Some(filter) = &self.#filter_ident {

                if let ::std::option::Option::Some(v) = filter.eq { parts.push(#accessor.eq::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.ne { parts.push(#accessor.ne::<D, _>(v)); }
                if let ::std::option::Option::Some(v) = filter.is_null {
                    if v { parts.push(#accessor.is_null::<D>()); } else { parts.push(#accessor.is_not_null::<D>()); }
                }
            }
        },
        ScalarKind::Other => TokenStream2::new(),
    }
}

#[cfg(test)]
mod tests {
    use syn::{Ident, Type, parse_str};

    use crate::model::map_type;

    use super::*;

    fn column(name: &str, rust_type: &str) -> Column {
        let ty: Type = parse_str(rust_type).expect("valid Rust type");
        Column {
            ident: Ident::new(name, proc_macro2::Span::call_site()),
            map: map_type(&ty),
            ty,
            primary_key: false,
            has_default: false,
            identity: false,
            generated: false,
        }
    }

    #[test]
    fn skips_filter_fields_for_unsupported_scalar_types() {
        let columns = [
            column("id", "i64"),
            column("created_at", "::chrono::NaiveDate"),
            column("amount", "::rust_decimal::Decimal"),
        ];
        let tokens = expand_filter(
            &Ident::new("Widget", proc_macro2::Span::call_site()),
            &Ident::new("WidgetFilter", proc_macro2::Span::call_site()),
            &columns,
        )
        .expect("unsupported column types should not fail filter expansion")
        .to_string();

        assert!(tokens.contains("pub id"));
        assert!(!tokens.contains("created_at"), "{tokens}");
        assert!(!tokens.contains("amount"), "{tokens}");
    }
}

fn filter_bounds_tokens(columns: &[Column]) -> TokenStream2 {
    let d = quote!(D);
    let db = quote!(<#d as ::wormx_juniper::wormx_core::Dialect>::DB);
    let mut preds = vec![
        quote!(#d: ::wormx_juniper::wormx_core::Dialect),
        quote!(#db: ::wormx_juniper::__private::sqlx_core::database::Database),
    ];
    let mut seen = std::collections::HashSet::new();
    for col in columns {
        let full = &col.ty;
        let inner = &col.map.inner;
        let _ = full;
        let inner_key = inner.to_token_stream().to_string();
        if seen.insert(("inner", inner_key)) {
            preds.push(quote!(#inner: ::std::clone::Clone + ::std::marker::Send + 'static + for<'__q> ::wormx_juniper::__private::sqlx_core::encode::Encode<'__q, #db> + ::wormx_juniper::__private::sqlx_core::types::Type<#db>));
        }
    }
    quote!(#(#preds),*)
}
