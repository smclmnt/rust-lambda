use std::collections::HashMap;

use anyhow::{Result, anyhow};
use async_graphql::Enum;
use aws_sdk_dynamodb::{Client, types::AttributeValue};
use mockall::automock;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize, Enum, Copy)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RelationshipType {
    #[graphql(name = "FRIEND")]
    Friend,
    #[graphql(name = "REFERRED_BY")]
    ReferredBy,
    #[graphql(name = "SAME_HOUSEHOLD")]
    SameHousehold,
}

#[derive(Debug, Serialize, Deserialize, Clone, Eq, PartialEq)]
pub struct Relationship {
    pub from_customer: Uuid,
    pub to_customer: Uuid,
    pub relationship_type: RelationshipType,
}

pub enum RelationshipStore {
    DynamoDb(DynamoDbRelationshipStore),
    Mock(MockDynamoDbRelationshipStore),
}

/// Abstraction around the storage for the relationships, we use an enum because rust doesn't currently
/// work well with dyn traits that contain async methods.
impl RelationshipStore {
    pub async fn all(&self) -> Result<Vec<Relationship>> {
        match self {
            Self::DynamoDb(store) => store.all().await,
            Self::Mock(store) => store.all().await,
        }
    }

    pub async fn create(
        &self,
        customer_from: &Uuid,
        customer_to: &Uuid,
        relationship_type: RelationshipType,
    ) -> Result<()> {
        match self {
            Self::DynamoDb(store) => {
                store
                    .create(customer_from, customer_to, relationship_type)
                    .await
            }
            Self::Mock(store) => {
                store
                    .create(customer_from, customer_to, relationship_type)
                    .await
            }
        }
    }

    pub async fn delete(&self, customer_from: &Uuid, customer_to: &Uuid) -> Result<()> {
        match self {
            Self::DynamoDb(store) => store.delete(customer_from, customer_to).await,
            Self::Mock(store) => store.delete(customer_from, customer_to).await,
        }
    }

    pub async fn check(
        &self,
        customer_from: &Uuid,
        customer_to: &Uuid,
    ) -> Result<Option<RelationshipType>> {
        match self {
            Self::DynamoDb(store) => store.check(customer_from, customer_to).await,
            Self::Mock(store) => store.check(customer_from, customer_to).await,
        }
    }

    pub async fn update(
        &self,
        customer_from: &Uuid,
        customer_to: &Uuid,
        relationship_type: RelationshipType,
    ) -> Result<()> {
        match self {
            Self::DynamoDb(store) => {
                store
                    .update(customer_from, customer_to, relationship_type)
                    .await
            }
            Self::Mock(store) => {
                store
                    .update(customer_from, customer_to, relationship_type)
                    .await
            }
        }
    }

    pub async fn default() -> Result<Self> {
        Ok(Self::DynamoDb(
            DynamoDbRelationshipStore::initialize().await?,
        ))
    }

    pub fn mock() -> Self {
        Self::Mock(MockDynamoDbRelationshipStore::new())
    }
}

pub struct DynamoDbRelationshipStore(Client);

impl DynamoDbRelationshipStore {
    const TABLE: &str = "Relationship";
}

#[automock]
impl DynamoDbRelationshipStore {
    pub async fn initialize() -> Result<Self> {
        let aws_config = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
        let client = Client::new(&aws_config);
        Ok(Self(client))
    }

    pub async fn all(&self) -> Result<Vec<Relationship>> {
        let result = self
            .0
            .scan()
            .table_name(Self::TABLE)
            .send()
            .await
            .map_err(|e| anyhow!("failed to query relationships: {e}"))?;

        Ok(result
            .items()
            .iter()
            .map(Relationship::try_from)
            .collect::<Result<Vec<Relationship>>>()?)
    }

    pub async fn create(
        &self,
        customer_from: &Uuid,
        customer_to: &Uuid,
        relationship_type: RelationshipType,
    ) -> Result<()> {
        self.0
            .put_item()
            .table_name(Self::TABLE)
            .item("id", AttributeValue::S(Uuid::now_v7().to_string()))
            .item(
                "from_customer",
                AttributeValue::S(customer_from.to_string()),
            )
            .item("to_customer", AttributeValue::S(customer_to.to_string()))
            .item(
                "relationship_type",
                AttributeValue::S(serde_json::to_string(&relationship_type)?),
            )
            .send()
            .await
            .inspect_err(|e| {
                tracing::error!(
                    error = ?e,
                    from = ?customer_from,
                    to = ?customer_to,
                    type = ?relationship_type,
                    "unable to create new relationship in dynamodb: {e}"
                )
            })
            .map_err(|e| anyhow!("failed to create new relationship in the table: {e}"))?;

        Ok(())
    }

    pub async fn delete(&self, _customer_from: &Uuid, _customer_to: &Uuid) -> Result<()> {
        todo!()
    }

    pub async fn check(
        &self,
        _customer_from: &Uuid,
        _customer_to: &Uuid,
    ) -> Result<Option<RelationshipType>> {
        Ok(None)
    }

    pub async fn update(
        &self,
        _customer_from: &Uuid,
        _customer_to: &Uuid,
        _relationship_type: RelationshipType,
    ) -> Result<()> {
        todo!()
    }
}

impl TryFrom<&HashMap<String, AttributeValue>> for Relationship {
    type Error = anyhow::Error;

    fn try_from(value: &HashMap<String, AttributeValue>) -> std::result::Result<Self, Self::Error> {
        let map = value
            .iter()
            .fold(Map::<String, Value>::new(), |mut map, (name, v)| {
                map.insert(name.to_owned(), Value::String(v.as_s().unwrap().to_owned()));
                map
            });

        tracing::error!("----->  {map:?}");
        Ok(serde_json::from_value(Value::Object(map))?)
    }
}
