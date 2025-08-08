use async_graphql::{EmptySubscription, MergedObject};

use crate::{CustomerStore, store::RelationshipStore};

mod customers;
mod masked_customer;
mod query;
mod relationship_mutation;
mod relationship_query;

#[derive(MergedObject, Default)]
pub struct Query(relationship_query::RelationshipQuery, query::CustomerQuery);

#[derive(MergedObject, Default)]
pub struct Mutation(
    customers::CustomerMutations,
    relationship_mutation::RelationshipMutation,
);

pub type Schema = async_graphql::Schema<Query, Mutation, EmptySubscription>;

pub fn create_schema(customers: CustomerStore, relationships: RelationshipStore) -> self::Schema {
    self::Schema::build(Query::default(), Mutation::default(), EmptySubscription)
        .data(customers)
        .data(relationships)
        .finish()
}
