use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, Ident, Visibility};

use crate::bounds::{entity_bounds_tokens, mutation_bounds_tokens};
use crate::filter::expand_filter;
use crate::model::{
    Column, Relation, RelationKind, map_type, parse_deferred, parse_doc_flags, parse_option_inner,
    parse_vec_inner, target_path_and_ident,
};
use crate::types::{graphql_output_expr, graphql_type, input_to_value, scalar_input_type_from_ty};

pub(crate) fn expand_entity(input: DeriveInput) -> syn::Result<TokenStream2> {
    let ident = input.ident.clone();
    let Data::Struct(data) = input.data else {
        return Err(syn::Error::new_spanned(
            ident,
            "JuniperEntity only supports structs",
        ));
    };
    let Fields::Named(fields) = data.fields else {
        return Err(syn::Error::new_spanned(
            ident,
            "JuniperEntity requires named fields",
        ));
    };

    let mut columns = Vec::new();
    let mut relations = Vec::new();

    for field in fields.named {
        let Some(field_ident) = field.ident.clone() else {
            continue;
        };
        let ty = field.ty.clone();
        if matches!(field.vis, Visibility::Public(_)) {
            let (primary_key, has_default, identity, generated) = parse_doc_flags(&field.attrs);
            let map = map_type(&ty);
            columns.push(Column {
                ident: field_ident,
                ty,
                map,
                primary_key,
                has_default,
                identity,
                generated,
            });
        } else if let Some(deferred_inner) = parse_deferred(&ty) {
            let (kind, target_ty) = if let Some(vec_inner) = parse_vec_inner(&deferred_inner) {
                (RelationKind::HasMany, vec_inner)
            } else if let Some(opt_inner) = parse_option_inner(&deferred_inner) {
                (RelationKind::BelongsToNullable, opt_inner)
            } else {
                (RelationKind::BelongsTo, deferred_inner)
            };
            let (target_path, target) = target_path_and_ident(&target_ty, "Graphql")?;
            relations.push(Relation {
                ident: field_ident,
                target,
                target_path,
                kind,
            });
        }
    }

    if columns.is_empty() {
        return Err(syn::Error::new_spanned(
            ident,
            "entity has no public columns",
        ));
    }

    let gql_ident = format_ident!("{}Graphql", ident);
    let filter_ident = format_ident!("{}Filter", ident);
    let order_field_ident = format_ident!("{}OrderField", ident);
    let order_ident = format_ident!("{}Order", ident);
    let connection_ident = format_ident!("{}Connection", ident);
    let connection_name = connection_ident.to_string();
    let create_input_ident = format_ident!("Create{}Input", ident);
    let update_input_ident = format_ident!("Update{}Input", ident);
    let repository_ident = format_ident!("{}Repository", ident);

    let dialect_ident = quote!(D);
    let entity_bounds = entity_bounds_tokens(&ident, &columns, &relations);
    let gql_struct_name = ident.to_string();

    let gql_struct = quote! {
        #[derive(Debug, Clone)]
        pub struct #gql_ident<#dialect_ident>
        where
            #dialect_ident: ::wormx_juniper::wormx_core::Dialect + ::std::clone::Clone,
        {
            row: #ident,
            _marker: ::std::marker::PhantomData<fn() -> #dialect_ident>,
        }

        impl<#dialect_ident> #gql_ident<#dialect_ident>
        where
            #dialect_ident: ::wormx_juniper::wormx_core::Dialect + ::std::clone::Clone,
        {
            pub fn new(row: #ident) -> Self {
                Self {
                    row,
                    _marker: ::std::marker::PhantomData,
                }
            }

            pub fn row(&self) -> &#ident {
                &self.row
            }

            pub fn into_row(self) -> #ident {
                self.row
            }
        }
    };

    let mut column_methods = Vec::new();
    for col in &columns {
        let field_ident = &col.ident;
        let ret_ty = graphql_type(&col.ty)?;
        let expr = graphql_output_expr(field_ident, &col.ty)?;
        column_methods.push(quote! {
            fn #field_ident(&self) -> #ret_ty {
                #expr
            }
        });
    }

    let relation_methods = relations.iter().map(|rel| {
        let field_ident = &rel.ident;
        let target_path = &rel.target_path;
        let target_ty = quote!(#target_path<#dialect_ident>);
        let body = match rel.kind {
            RelationKind::HasMany => quote! {
                if let ::std::option::Option::Some(loaded) = self.row.#field_ident().loaded() {
                    return ::std::result::Result::Ok(
                        loaded.iter().cloned().map(|row| <#target_ty>::new(row)).collect()
                    );
                }
                let rows = ::wormx_juniper::wormx_core::Db::query(ctx.db(), self.row.#field_ident())
                    .exec()
                    .await
                    .map_err(|error| ::wormx_juniper::juniper::FieldError::from(error.to_string()))?;
                ::std::result::Result::Ok(rows.into_iter().map(|row| <#target_ty>::new(row)).collect())
            },
            RelationKind::BelongsToNullable | RelationKind::BelongsTo => quote! {
                if let ::std::option::Option::Some(loaded) = self.row.#field_ident().loaded() {
                    return ::std::result::Result::Ok(
                        ::std::option::Option::Some(<#target_ty>::new(loaded.clone()))
                    );
                }
                let row = ::wormx_juniper::wormx_core::Db::query(ctx.db(), self.row.#field_ident())
                    .first()
                    .await
                    .map_err(|error| ::wormx_juniper::juniper::FieldError::from(error.to_string()))?;
                ::std::result::Result::Ok(row.map(|row| <#target_ty>::new(row)))
            },
        };
        let ret = match rel.kind {
            RelationKind::HasMany => quote!(::std::vec::Vec<#target_ty>),
            RelationKind::BelongsToNullable | RelationKind::BelongsTo => {
                quote!(::std::option::Option<#target_ty>)
            }
        };
        quote! {
            async fn #field_ident(
                &self,
                ctx: &::wormx_juniper::Context<#dialect_ident>,
            ) -> ::std::result::Result<#ret, ::wormx_juniper::juniper::FieldError> {
                #body
            }
        }
    });

    let gql_impl = quote! {
        #[::juniper::graphql_object(context = ::wormx_juniper::Context<#dialect_ident>, name = #gql_struct_name)]
        impl<#dialect_ident> #gql_ident<#dialect_ident>
        where
            #entity_bounds
        {
            #(#column_methods)*
            #(#relation_methods)*
        }
    };

    let filter_struct = expand_filter(&ident, &filter_ident, &columns)?;

    let order_variants = columns.iter().map(|col| {
        let field_ident = &col.ident;
        let variant = format_ident!(
            "{}",
            heck_like_upper_camel(field_ident.to_string().trim_start_matches("r#"))
        );
        let gql_name = field_ident.to_string().trim_start_matches("r#").to_string();
        quote! {
            #[graphql(name = #gql_name)]
            #variant
        }
    });
    let order_variant_names: Vec<Ident> = columns
        .iter()
        .map(|col| {
            format_ident!(
                "{}",
                heck_like_upper_camel(col.ident.to_string().trim_start_matches("r#"))
            )
        })
        .collect();
    let order_arms = columns
        .iter()
        .zip(order_variant_names.iter())
        .map(|(col, variant)| {
            let field_ident = &col.ident;
            quote! {
                #order_field_ident::#variant => {
                    let column = #ident::fields().#field_ident();
                    if direction == ::wormx_juniper::OrderDirection::Desc {
                        column.desc::<D>()
                    } else {
                        column.asc::<D>()
                    }
                }
            }
        });

    let order_struct = quote! {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, ::juniper::GraphQLEnum)]
        #[graphql(rename_all = "none")]
        pub enum #order_field_ident {
            #(#order_variants,)*
        }

        #[derive(Debug, Clone, Copy, ::juniper::GraphQLInputObject)]
        pub struct #order_ident {
            pub field: #order_field_ident,
            pub direction: ::std::option::Option<::wormx_juniper::OrderDirection>,
        }

        impl #order_ident {
            pub fn to_order<D>(&self) -> ::wormx_juniper::wormx_core::Order<D>
            where
                D: ::wormx_juniper::wormx_core::Dialect,
            {
                let direction = self.direction.unwrap_or(::wormx_juniper::OrderDirection::Asc);
                match self.field {
                    #(#order_arms)*
                }
            }
        }
    };

    let pk = columns.iter().find(|c| c.primary_key && !c.map.nullable);

    let create_fields = columns
        .iter()
        .map(|col| {
            let field_ident = &col.ident;
            let scalar = scalar_input_type_from_ty(&col.ty)?;
            let optional = col.map.nullable
                || col.primary_key
                || col.has_default
                || col.identity
                || col.generated;
            if optional {
                Ok(quote! {
                    pub #field_ident: ::std::option::Option<#scalar>
                })
            } else {
                Ok(quote! {
                    pub #field_ident: #scalar
                })
            }
        })
        .collect::<syn::Result<Vec<_>>>()?;

    let create_values = create_value_stmts(&ident, &columns, &format_ident!("insert"));
    let upsert_values = create_value_stmts(&ident, &columns, &format_ident!("upsert"));
    let upsert_assignments = columns
        .iter()
        .filter(|col| !col.primary_key)
        .map(|col| {
            let field_ident = &col.ident;
            quote! {
                upsert = upsert.update_from_input(#ident::fields().#field_ident());
            }
        })
        .collect::<Vec<_>>();
    let upsert_conflicts = columns
        .iter()
        .filter(|col| col.primary_key)
        .map(|col| {
            let field_ident = &col.ident;
            quote! {
                upsert = upsert.conflict_on(#ident::fields().#field_ident());
            }
        })
        .collect::<Vec<_>>();
    let has_pk = columns.iter().any(|col| col.primary_key);

    let update_fields = columns
        .iter()
        .filter(|col| !col.identity && !col.generated)
        .map(|col| {
            let field_ident = &col.ident;
            let scalar = scalar_input_type_from_ty(&col.ty)?;
            Ok(quote! {
                pub #field_ident: ::std::option::Option<#scalar>
            })
        })
        .collect::<syn::Result<Vec<_>>>()?;

    let update_values = update_value_stmts(&ident, &columns, &format_ident!("update"));

    let mutation_bounds = mutation_bounds_tokens(&ident, &columns, &relations);
    let pk_param = if let Some(pk) = pk {
        let pk_ty = &pk.map.inner;
        quote!(id: #pk_ty)
    } else {
        quote!(id: ::std::primitive::i64)
    };
    let find_body = if let Some(pk) = pk {
        let pk_field = &pk.ident;
        quote! {
            db.query(#ident::all())
                .filter(#ident::fields().#pk_field().eq::<D, _>(id))
                .first()
                .await
        }
    } else {
        quote! {
            let _ = id;
            ::std::result::Result::Ok(::std::option::Option::None)
        }
    };
    let pk_filter = pk_filter_stmt(&ident, pk, &format_ident!("var"));
    let update_pk_filter = pk_filter_stmt(&ident, pk, &format_ident!("update"));

    let create_struct = quote! {
        #[derive(Debug, Clone, ::juniper::GraphQLInputObject)]
        pub struct #create_input_ident {
            #(#create_fields,)*
        }

        #[derive(Debug, Clone, ::juniper::GraphQLInputObject)]
        pub struct #update_input_ident {
            #(#update_fields,)*
        }
    };

    let connection = quote! {
        #[derive(Debug, Clone)]
        pub struct #connection_ident<#dialect_ident>
        where
            #dialect_ident: ::wormx_juniper::wormx_core::Dialect + ::std::clone::Clone,
        {
            pub nodes: ::std::vec::Vec<#gql_ident<#dialect_ident>>,
            pub total_count: ::wormx_juniper::BigInt,
            pub has_next_page: bool,
        }

        #[::juniper::graphql_object(context = ::wormx_juniper::Context<#dialect_ident>, name = #connection_name)]
        impl<#dialect_ident> #connection_ident<#dialect_ident>
        where
            #entity_bounds
        {
            fn nodes(&self) -> &[#gql_ident<#dialect_ident>] {
                &self.nodes
            }

            fn total_count(&self) -> ::wormx_juniper::BigInt {
                self.total_count
            }

            fn has_next_page(&self) -> bool {
                self.has_next_page
            }
        }
    };

    let repository = quote! {
        pub struct #repository_ident<D>(::std::marker::PhantomData<fn() -> D>);

        impl<D> #repository_ident<D>
        where
            #entity_bounds
        {
            pub async fn find(
                db: &::wormx_juniper::wormx_core::Db<D>,
                #pk_param,
            ) -> ::std::result::Result<::std::option::Option<#ident>, ::wormx_juniper::__private::sqlx_core::Error> {
                #find_body
            }

            pub async fn list(
                db: &::wormx_juniper::wormx_core::Db<D>,
                filter: ::std::option::Option<#filter_ident>,
                order: ::std::option::Option<::std::vec::Vec<#order_ident>>,
                first: ::std::option::Option<i32>,
                offset: ::std::option::Option<i32>,
            ) -> ::std::result::Result<::std::vec::Vec<#ident>, ::wormx_juniper::__private::sqlx_core::Error> {
                let mut query = db.query(#ident::all());
                if let ::std::option::Option::Some(filter) = &filter {
                    if let ::std::option::Option::Some(expr) = filter.to_expr::<D>() {
                        query = query.filter(expr);
                    }
                }
                if let ::std::option::Option::Some(orders) = order {
                    for order in orders {
                        query = query.order_by(order.to_order::<D>());
                    }
                }
                if let ::std::option::Option::Some(first) = first {
                    if first >= 0 {
                        query = query.limit(first as u64);
                    }
                }
                if let ::std::option::Option::Some(offset) = offset {
                    if offset >= 0 {
                        query = query.offset(offset as u64);
                    }
                }
                query.exec().await
            }

            pub async fn count(
                db: &::wormx_juniper::wormx_core::Db<D>,
                filter: ::std::option::Option<#filter_ident>,
            ) -> ::std::result::Result<u64, ::wormx_juniper::__private::sqlx_core::Error> {
                let mut query = db.query(#ident::all());
                if let ::std::option::Option::Some(filter) = &filter {
                    if let ::std::option::Option::Some(expr) = filter.to_expr::<D>() {
                        query = query.filter(expr);
                    }
                }
                query.count().await
            }

            pub async fn connection(
                db: &::wormx_juniper::wormx_core::Db<D>,
                filter: ::std::option::Option<#filter_ident>,
                order: ::std::option::Option<::std::vec::Vec<#order_ident>>,
                first: ::std::option::Option<i32>,
                offset: ::std::option::Option<i32>,
            ) -> ::std::result::Result<#connection_ident<D>, ::wormx_juniper::__private::sqlx_core::Error> {
                let total = Self::count(db, filter.clone()).await?;
                let rows = Self::list(db, filter, order, first, offset).await?;
                let has_next_page = first.is_some_and(|limit| {
                    let start = offset.unwrap_or(0).max(0) as u64;
                    total > start + limit.max(0) as u64
                });
                ::std::result::Result::Ok(#connection_ident {
                    nodes: rows.into_iter().map(#gql_ident::new).collect(),
                    total_count: ::wormx_juniper::BigInt(total as i64),
                    has_next_page,
                })
            }
        }
    };

    let upsert_method = if has_pk {
        quote! {
            pub async fn upsert(
                db: &::wormx_juniper::wormx_core::Db<D>,
                input: #create_input_ident,
            ) -> ::std::result::Result<#ident, ::wormx_juniper::__private::sqlx_core::Error>
            where
                D: ::wormx_juniper::wormx_core::SupportsUpsert,
            {
                let mut upsert = db.upsert::<#ident>();
                #(#upsert_values)*
                #(#upsert_conflicts)*
                #(#upsert_assignments)*
                upsert.returning().exec().await
            }
        }
    } else {
        TokenStream2::new()
    };

    let mutations = quote! {
        impl<D> #repository_ident<D>
        where
            #mutation_bounds
        {
            pub async fn create(
                db: &::wormx_juniper::wormx_core::Db<D>,
                input: #create_input_ident,
            ) -> ::std::result::Result<#ident, ::wormx_juniper::__private::sqlx_core::Error> {
                let mut insert = db.insert::<#ident>();
                #(#create_values)*
                insert.returning().exec().await
            }

            pub async fn update(
                db: &::wormx_juniper::wormx_core::Db<D>,
                #pk_param,
                input: #update_input_ident,
            ) -> ::std::result::Result<::std::vec::Vec<#ident>, ::wormx_juniper::__private::sqlx_core::Error> {
                let mut update = db.update::<#ident>();
                #(#update_values)*
                #update_pk_filter
                update.returning().exec().await
            }

            pub async fn delete(
                db: &::wormx_juniper::wormx_core::Db<D>,
                #pk_param,
            ) -> ::std::result::Result<::std::vec::Vec<#ident>, ::wormx_juniper::__private::sqlx_core::Error> {
                let mut var = db.delete::<#ident>();
                #pk_filter
                var.returning().exec().await
            }

            #upsert_method
        }

        impl<D> #repository_ident<D>
        where
            #mutation_bounds,
            D: ::wormx_juniper::wormx_core::SupportsUpdateLimit,
        {
            pub async fn update_limited(
                db: &::wormx_juniper::wormx_core::Db<D>,
                #pk_param,
                input: #update_input_ident,
                limit: u64,
            ) -> ::std::result::Result<::std::vec::Vec<#ident>, ::wormx_juniper::__private::sqlx_core::Error> {
                let mut update = db.update::<#ident>();
                #(#update_values)*
                #update_pk_filter
                update = update.limit(limit);
                update.returning().exec().await
            }
        }

        impl<D> #repository_ident<D>
        where
            #mutation_bounds,
            D: ::wormx_juniper::wormx_core::SupportsDeleteLimit,
        {
            pub async fn delete_limited(
                db: &::wormx_juniper::wormx_core::Db<D>,
                #pk_param,
                limit: u64,
            ) -> ::std::result::Result<::std::vec::Vec<#ident>, ::wormx_juniper::__private::sqlx_core::Error> {
                let mut var = db.delete::<#ident>();
                #pk_filter
                var = var.limit(limit);
                var.returning().exec().await
            }
        }
    };

    Ok(quote! {
        #gql_struct
        #gql_impl
        #filter_struct
        #order_struct
        #create_struct
        #connection
        #repository
        #mutations
    })
}

fn create_value_stmts(entity: &Ident, columns: &[Column], var: &Ident) -> Vec<TokenStream2> {
    columns
        .iter()
        .filter(|col| !col.identity && !col.generated)
        .map(|col| {
            let field_ident = &col.ident;
            let optional = col.map.nullable
                || col.primary_key
                || col.has_default
                || col.identity
                || col.generated;
            let convert = input_to_value(&col.map, quote!(value));
            let set = quote! {
                #var = #var.value(#entity::fields().#field_ident(), #convert);
            };
            if optional {
                quote! {
                    if let ::std::option::Option::Some(value) = input.#field_ident {
                        #set
                    }
                }
            } else {
                quote! {
                    {
                        let value = input.#field_ident;
                        #set
                    }
                }
            }
        })
        .collect()
}

fn update_value_stmts(entity: &Ident, columns: &[Column], var: &Ident) -> Vec<TokenStream2> {
    columns
        .iter()
        .filter(|col| !col.identity && !col.generated)
        .map(|col| {
            let field_ident = &col.ident;
            let convert = input_to_value(&col.map, quote!(value));
            quote! {
                if let ::std::option::Option::Some(value) = input.#field_ident {
                    #var = #var.set(#entity::fields().#field_ident(), #convert);
                }
            }
        })
        .collect()
}

fn pk_filter_stmt(entity: &Ident, pk: Option<&Column>, var: &Ident) -> TokenStream2 {
    if let Some(pk) = pk {
        let pk_field = &pk.ident;
        quote! {
            #var = #var.filter(#entity::fields().#pk_field().eq::<D, _>(id));
        }
    } else {
        quote!(let _ = id;)
    }
}

fn heck_like_upper_camel(input: &str) -> String {
    input
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect()
}
