use std::str::FromStr;

use anyhow::{Context as AnyhowContext, Result};
use async_graphql::{Context, ID, Object};
use tracing::instrument;
use uuid::Uuid;

use crate::{Customer, CustomerStore};

#[derive(Default)]
pub struct CustomerQuery;

pub struct CustomerResolver(crate::Customer);

#[Object]
impl CustomerResolver {
    async fn id(&self) -> ID {
        ID::from(self.0.id())
    }

    async fn name(&self) -> String {
        self.0.name().to_owned()
    }

    async fn email(&self) -> String {
        self.0.email().to_owned()
    }

    async fn address(&self) -> String {
        self.0.address().to_owned()
    }

    async fn phone(&self) -> String {
        self.0.phone().to_owned()
    }
}

impl From<Customer> for CustomerResolver {
    fn from(value: Customer) -> Self {
        Self(value)
    }
}

#[Object]
impl CustomerQuery {
    #[instrument(level = "debug", skip(self, context))]
    async fn customers(&self, context: &Context<'_>) -> Result<Vec<CustomerResolver>> {
        let customers = context.data_unchecked::<CustomerStore>();

        let result = customers.all().await?.into_iter().map(Into::into).collect();

        Ok(result)
    }

    #[instrument(level = "debug", skip(self, context))]
    async fn customer(
        &self,
        context: &Context<'_>,
        #[graphql(desc = "The identifier of the customer to find")] id: ID,
    ) -> Result<Option<CustomerResolver>> {
        let customers = context.data_unchecked::<CustomerStore>();

        let customer_id = Uuid::from_str(&id).with_context(|| "failed to process ID as a uuid")?;
        let customer = customers.find(&customer_id).await?.map(Into::into);

        Ok(customer)
    }
}

#[cfg(test)]
mod test {
    use super::super::create_schema;
    use super::*;
    use crate::Customer;
    use crate::customer_store::MockDynamoDbStore;
    use crate::store::RelationshipStore;
    use mockall::predicate::eq;
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use serde_json::{Value, json};
    use uuid::Uuid;

    #[tokio::test]
    #[rstest]
    #[case::empty(vec![])]
    #[case::single_customer(vec![
                Customer::builder()
                    .name("fred")
                    .address("bedrock")
                    .email("fred@flintstone.tv")
                    .phone("(111) 111-1111")
                    .build(),
            ])]
    #[case::customers(vec![
                Customer::builder()
                    .name("fred")
                    .address("bedrock")
                    .email("fred@flintstone.tv")
                    .phone("(111) 111-1111")
                    .build(),
                Customer::builder()
                    .name("wilma")
                    .address("bedrock")
                    .email("wilma@flintstone.tv")
                    .phone("(111) 111-1111")
                    .build(),
                Customer::builder()
                    .name("pebbles")
                    .address("bedrock")
                    .email("pebbles@flintstone.tv")
                    .phone("(111) 111-1111")
                    .build(),
            ])]

    async fn test_query_customers_empty(#[case] customers: Vec<Customer>) {
        let mut mock = MockDynamoDbStore::new();
        let customers_clone = customers.clone();
        mock.expect_all()
            .once()
            .returning(move || Ok(customers_clone.clone()));

        let schema = create_schema(CustomerStore::Mock(mock), RelationshipStore::mock());
        let result = schema.execute("{ customers { id } }").await;

        assert!(result.is_ok(), "graphql query failed");
        assert_eq!(
            json!({
                "customers": customers.iter().map(|customer|
                    json!({
                        "id": customer.id(),
                    })).collect::<Vec<Value>>(),
            }),
            result.data.into_json().unwrap()
        );
    }

    #[tokio::test]
    #[rstest]
    #[case::existing_customer(Uuid::from_u128(2))]
    #[should_panic]
    #[case::no_customer(Uuid::from_u128(8))]
    async fn test_get_customer(#[case] customer_id: Uuid) {
        let mut mock = MockDynamoDbStore::new();
        mock.expect_find()
            .with(eq(Uuid::from_u128(2)))
            .once()
            .returning(|id| {
                Ok(Some(
                    Customer::builder()
                        .id(*id)
                        .name("barney")
                        .address("bedrock")
                        .email("barney@rubble.tv")
                        .phone("(111) 111-1111")
                        .build(),
                ))
            });

        let schema = create_schema(CustomerStore::Mock(mock), RelationshipStore::mock());
        let result = schema
            .execute(format!(
                "{{ customer(id: \"{}\") {{ id name  email }} }}",
                Uuid::from_u128(2)
            ))
            .await;

        assert!(result.is_ok(), "graphql query failed");
        assert_eq!(
            json!({
                "customer":{
                        "id": customer_id,
                        "name": "barney",
                        "email": "barney@rubble.tv"
                    }
            }),
            result.data.into_json().unwrap()
        );
    }
}
