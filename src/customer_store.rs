use std::collections::HashMap;

use anyhow::{Result, anyhow, bail};
use aws_config::BehaviorVersion;
use aws_sdk_dynamodb::{
    Client,
    types::{AttributeValue, ReturnValue},
};
use mockall::automock;
use tracing::{debug, error, instrument};
use uuid::Uuid;

use super::customer::Customer;

#[derive(Debug)]
pub struct DynamoDbStore(Client);

/// This enum exists to provide an abstraction for testing around storing a customer,
/// async and traits are well flushed out in rust so while a Box<dyn CustomerStore> would
/// be a great path, it doesn't work when the functions need to be async.
#[derive(Debug)]
pub enum CustomerStore {
    Dynamodb(DynamoDbStore),
    Mock(MockDynamoDbStore),
}

impl CustomerStore {
    pub async fn default() -> Result<Self> {
        Ok(Self::Dynamodb(DynamoDbStore::initialize().await?))
    }

    pub async fn create(&self, customer: Customer) -> Result<Customer> {
        match self {
            Self::Dynamodb(store) => store.create(customer).await,
            Self::Mock(store) => store.create(customer).await,
        }
    }

    pub async fn find(&self, customer_id: &Uuid) -> Result<Option<Customer>> {
        match self {
            Self::Dynamodb(store) => store.find(customer_id).await,
            Self::Mock(store) => store.find(customer_id).await,
        }
    }

    pub async fn customer_exists(&self, email: impl AsRef<str>) -> Result<bool> {
        match self {
            Self::Dynamodb(store) => store.customer_exists(email.as_ref()).await,
            Self::Mock(store) => store.customer_exists(email.as_ref()).await,
        }
    }

    pub async fn all(&self) -> Result<Vec<Customer>> {
        match self {
            Self::Dynamodb(store) => store.all().await,
            Self::Mock(store) => store.all().await,
        }
    }

    pub async fn delete(&self, customer_id: &Uuid) -> Result<bool> {
        match self {
            Self::Dynamodb(store) => store.delete(customer_id).await,
            Self::Mock(store) => store.delete(customer_id).await,
        }
    }

    pub async fn update(&self, customer: Customer) -> Result<Customer> {
        match self {
            Self::Dynamodb(store) => store.update(customer).await,
            Self::Mock(store) => store.update(customer).await,
        }
    }
}

#[automock]
impl DynamoDbStore {
    const TABLE: &str = "Customers";

    async fn initialize() -> Result<Self> {
        let aws_config = aws_config::load_defaults(BehaviorVersion::latest()).await;
        let client = Client::new(&aws_config);
        Ok(Self(client))
    }

    pub async fn all(&self) -> Result<Vec<Customer>> {
        let result = self
            .0
            .scan()
            .table_name(Self::TABLE)
            .send()
            .await
            .map_err(|e| anyhow!("failed to create customer in dynamodb: {e}"))?;

        Ok(result
            .items()
            .into_iter()
            .map(Customer::try_from)
            .collect::<Result<Vec<Customer>, _>>()?
            .into_iter()
            .filter(|customer| customer.is_valid().is_ok())
            .collect())
    }

    #[instrument(level = "debug", skip_all)]
    pub async fn create(&self, customer: Customer) -> Result<Customer> {
        let customer_id = Uuid::now_v7();

        let result = self
            .0
            .put_item()
            .table_name(Self::TABLE)
            .item("id", AttributeValue::S(customer_id.to_string()))
            .item("name", AttributeValue::S(customer.name().to_owned()))
            .item("email", AttributeValue::S(customer.email().to_owned()))
            .item("address", AttributeValue::S(customer.address().to_owned()))
            .item("phone", AttributeValue::S(customer.phone().to_owned()))
            .send()
            .await
            .map_err(|e| anyhow!("failed to create customer in dynamodb: {e}"))?;

        debug!(
            result = ?result,
            "successfully created item in dynamodb store [{}]",
            customer_id
        );

        Ok(Customer::builder()
            .id(customer_id)
            .name(customer.name())
            .address(customer.address())
            .email(customer.email())
            .phone(customer.phone())
            .build())
    }

    #[instrument(level = "debug", skip(self))]
    pub async fn delete(&self, customer_id: &Uuid) -> Result<bool> {
        let result = self
            .0
            .delete_item()
            .table_name(Self::TABLE)
            .key("id", AttributeValue::S(customer_id.to_string()))
            .return_values(ReturnValue::AllOld)
            .send()
            .await
            .map_err(|e| {
                anyhow!(
                    "failed to delete customer '{}' from dynamodb: {}",
                    customer_id,
                    e
                )
            })?;

        Ok(result.attributes.is_some())
    }

    #[instrument(level = "debug", skip(self))]
    pub async fn update(&self, customer: Customer) -> Result<Customer> {
        // This could be smarter about the updates but there are only 4 fields
        // and this was simple.
        let mut updates: HashMap<String, AttributeValue> = HashMap::new();
        updates.insert(
            String::from(":name"),
            AttributeValue::S(customer.name().to_owned()),
        );
        updates.insert(
            String::from(":email"),
            AttributeValue::S(customer.email().to_owned()),
        );
        updates.insert(
            String::from(":address"),
            AttributeValue::S(customer.address().to_owned()),
        );
        updates.insert(
            String::from(":phone"),
            AttributeValue::S(customer.phone().to_owned()),
        );

        let update_names = HashMap::from([
            (String::from("#name"), String::from("name")),
            (String::from("#phone"), String::from("phone")),
            (String::from("#address"), String::from("address")),
            (String::from("#email"), String::from("email")),
        ]);

        let result = self
            .0
            .update_item()
            .table_name(Self::TABLE)
            .key("id", AttributeValue::S(customer.id().to_string()))
            .update_expression(
                "SET #email = :email, #phone = :phone, #address = :address, #name = :name",
            )
            .set_expression_attribute_names(Some(update_names))
            .set_expression_attribute_values(Some(updates))
            .return_values(ReturnValue::AllNew)
            .send()
            .await
            .inspect_err(|e| {
                error!(
                    customer = ?customer,
                    error = ?e,
                    "failed to commit update to dynamodb"
                )
            })
            .map_err(|e| {
                anyhow!(
                    "failed to update customer '{}' from dynamodb: {}",
                    customer.id(),
                    e
                )
            })?;

        let Some(attributes) = result.attributes() else {
            bail!(
                "dynamodb returned no attributes for update of '{}'",
                customer.id()
            );
        };

        Ok(Customer::try_from(attributes)?)
    }

    #[instrument(level = "debug", skip_all)]
    pub async fn find(&self, customer_id: &Uuid) -> Result<Option<Customer>> {
        let result = self
            .0
            .query()
            .table_name(Self::TABLE)
            .key_condition_expression("id = :id")
            .expression_attribute_values(":id", AttributeValue::S(customer_id.to_string()))
            .limit(1)
            .send()
            .await
            .map_err(|e| anyhow!("failed to fond customer in dynamodb: {e}"))?;

        if let Some(item) = result.items().first() {
            Ok(Some(Customer::try_from(item)?))
        } else {
            Ok(None)
        }
    }

    #[instrument(level = "debug", skip_all)]
    pub async fn customer_exists(&self, email: &str) -> Result<bool> {
        let result = self
            .0
            .scan()
            .table_name(Self::TABLE)
            .limit(1)
            .filter_expression("email = :email")
            .expression_attribute_values(":email", AttributeValue::S(email.to_owned()))
            .send()
            .await
            .map_err(|e| anyhow!("failed to scan dynamodb for email '{email}': {e}"))?;

        Ok(!result.items().is_empty())
    }
}

impl TryFrom<&HashMap<String, AttributeValue>> for Customer {
    type Error = anyhow::Error;

    fn try_from(value: &HashMap<String, AttributeValue>) -> Result<Self> {
        let id = value
            .get("id")
            .and_then(|v| v.as_s().ok())
            .ok_or_else(|| anyhow!("expected an 'id' attribute"))?;

        let email = value
            .get("email")
            .and_then(|v| v.as_s().ok())
            .ok_or_else(|| anyhow!("expected 'email' value"))?;

        let address = value
            .get("address")
            .and_then(|v| v.as_s().ok())
            .cloned()
            .unwrap_or_default();

        let name = value
            .get("name")
            .and_then(|v| v.as_s().ok())
            .cloned()
            .unwrap_or_default();

        let phone = value
            .get("phone")
            .and_then(|v| v.as_s().ok())
            .cloned()
            .unwrap_or_default();

        Ok(Customer::builder()
            .id(id.parse()?)
            .address(address)
            .name(name)
            .email(email)
            .phone(phone)
            .build())
    }
}

pub(crate) async fn default_customer_store() -> Result<CustomerStore> {
    DynamoDbStore::initialize()
        .await
        .map(CustomerStore::Dynamodb)
}
