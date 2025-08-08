use anyhow::{Context as AnyhowContext, Result, anyhow, bail};
use async_graphql::{Context, ID, InputObject, Object};
use std::str::FromStr;
use tracing::instrument;
use uuid::Uuid;

use crate::{Customer, CustomerStore, graphql::query::CustomerResolver};

#[derive(Default)]
pub struct CustomerMutations;

#[Object]
impl CustomerMutations {
    #[instrument(level = "debug", skip(self, context))]
    async fn create_customer(
        &self,
        context: &Context<'_>,
        input: CreateCustomerInput,
    ) -> Result<ID> {
        let customers = context.data_unchecked::<CustomerStore>();
        let customer = Customer::from(input);

        customer.is_valid()?;
        if customers
            .customer_exists(customer.email())
            .await
            .map_err(|e| anyhow!("failed to execute customer exists check: {e}"))?
        {
            bail!(
                "the email '{}' is already assigned to a customer",
                customer.email()
            );
        }

        let customer = customers
            .create(customer)
            .await
            .map_err(|e| anyhow!("failed to create customer in the store : {e}"))?;

        Ok(customer.id().into())
    }

    #[instrument(level = "debug", skip(self, context))]
    async fn delete_customer(&self, context: &Context<'_>, id: ID) -> Result<bool> {
        let customers = context.data_unchecked::<CustomerStore>();

        let customer_id = Uuid::from_str(&id).with_context(|| "unable to parse customer id")?;
        Ok(customers
            .delete(&customer_id)
            .await
            .with_context(|| "failed to delete customer from store")?)
    }

    #[instrument(level = "debug", skip(self, context))]
    async fn update_customer(
        &self,
        context: &Context<'_>,
        id: ID,
        updates: UpdateCustomerInput,
    ) -> Result<CustomerResolver> {
        let customers = context.data_unchecked::<CustomerStore>();

        let customer_id = Uuid::from_str(&id).with_context(|| "unable to parse customer id")?;

        let Some(customer) = customers
            .find(&customer_id)
            .await
            .with_context(|| "failed to execute query to find customer")?
        else {
            bail!("Unable to locate customer '{}'", id.as_str());
        };

        let updated_customer = Customer::builder()
            .id(*customer.id())
            .name(
                updates
                    .name
                    .unwrap_or_else(|| customer.name().to_owned())
                    .trim(),
            )
            .address(
                updates
                    .address
                    .unwrap_or_else(|| customer.address().to_owned())
                    .trim(),
            )
            .email(
                updates
                    .email
                    .unwrap_or_else(|| customer.email().to_owned())
                    .trim(),
            )
            .phone(
                updates
                    .phone
                    .unwrap_or_else(|| customer.phone().to_owned())
                    .trim(),
            )
            .build();

        updated_customer.is_valid()?;
        let customer = customers.update(updated_customer).await?;

        Ok(customer.into())
    }
}

#[derive(InputObject, Debug, Clone)]
struct CreateCustomerInput {
    name: String,
    email: String,
    address: String,
    phone: String,
}

impl From<CreateCustomerInput> for Customer {
    fn from(value: CreateCustomerInput) -> Self {
        Customer::builder()
            .name(value.name.trim())
            .address(value.address.trim())
            .email(value.email.trim())
            .phone(value.phone.trim())
            .build()
    }
}

#[derive(Debug, InputObject, Clone)]
struct UpdateCustomerInput {
    name: Option<String>,
    email: Option<String>,
    address: Option<String>,
    phone: Option<String>,
}

#[cfg(test)]
mod test {
    use super::super::create_schema;
    use super::*;
    use crate::customer_store::MockDynamoDbStore;
    use crate::{Customer, store::RelationshipStore};
    use mockall::predicate::eq;
    use pretty_assertions::assert_eq;
    use rstest::{fixture, rstest};
    use serde_json::json;
    use uuid::Uuid;

    #[tokio::test]
    #[rstest]
    #[case::delete_existing(Uuid::from_u128(6), true)]
    #[case::non_existing(Uuid::from_u128(1), false)]
    async fn test_delete_customer(#[case] customer_id: Uuid, #[case] expected: bool) {
        let mut mock = MockDynamoDbStore::new();

        mock.expect_delete()
            .once()
            .returning(move |id| Ok(*id == Uuid::from_u128(6)));

        let schema = create_schema(CustomerStore::Mock(mock), RelationshipStore::mock());
        let result = schema
            .execute(format!(
                "mutation {{ deleteCustomer(id: \"{}\") }}",
                customer_id,
            ))
            .await;

        assert!(result.is_ok(), "graphql query failed");
        assert_eq!(
            json!({
                "deleteCustomer": expected
            }),
            result.data.into_json().unwrap()
        );
    }

    #[fixture]
    fn test_customer() -> Customer {
        Customer::builder()
            .name("test customer")
            .address("test address")
            .email("test@customer.com")
            .phone("(000) 000-0000")
            .build()
    }

    #[tokio::test]
    #[rstest]
    #[case::update_name(&[("name", "customer-name-update")])]
    #[case::update_phone(&[("phone", "+1 (111) 222-7777")])]
    #[case::update_email(&[("email", "update@new.com")])]
    #[case::update_address(&[("address", "updated-address")])]
    #[case::name_and_phone(&[("name", "new customer name"), ("phone", "(333) 111-2222")])]
    #[should_panic]
    #[case::invalid_name(&[("name", "")])]
    #[should_panic]
    #[case::invalid_phone(&[("phone", "111-2222")])]
    #[should_panic]
    #[case::invalid_email(&[("email", "update")])]
    #[should_panic]
    #[case::invalid_address(&[("address", " ")])]
    async fn test_update_customer(test_customer: Customer, #[case] updates: &[(&str, &str)]) {
        let mut mock = MockDynamoDbStore::new();

        let test_customer_clone = test_customer.clone();
        mock.expect_find()
            .with(eq(test_customer.id().clone()))
            .returning(move |_id| Ok(Some(test_customer_clone.clone())));

        let customer_id_clone = test_customer.id().clone();
        let updated_customer = test_customer.clone();
        let customer_updates = updates
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect::<Vec<(String, String)>>();

        mock.expect_update()
            .once()
            .withf(move |customer| customer_id_clone == *customer.id())
            .returning(move |_id| {
                use serde_json::Value;

                let mut map = serde_json::to_value(&updated_customer)
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .clone();
                for (name, value) in customer_updates.iter() {
                    use serde_json::Value;

                    assert_ne!("id", name);
                    map.insert(name.to_string(), Value::String(value.to_string()));
                }

                Ok(serde_json::from_value(Value::Object(map)).unwrap())
            });

        let schema = create_schema(CustomerStore::Mock(mock), RelationshipStore::mock());

        let result = schema
            .execute(format!(
                r#"mutation {{
                         updateCustomer(
                            id: "{}", 
                            updates: {{ {} }}
                        ) {{ 
                        name
                        address
                        email 
                        phone }}
                    }}"#,
                test_customer.id(),
                updates
                    .iter()
                    .map(|(name, value)| format!("{name}: \"{value}\""))
                    .collect::<Vec<String>>()
                    .join(" ")
            ))
            .await;

        assert!(result.is_ok(), "graphql query failed");
        let json_value = result.data.into_json().unwrap();

        let updated = json_value.get("updateCustomer").unwrap();
        for (name, value) in updates.iter().cloned() {
            assert_eq!(value, updated.get(name).unwrap().as_str().unwrap());
        }
    }
}
