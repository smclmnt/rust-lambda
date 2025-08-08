use anyhow::{Context as AnyhowContext, Result, bail};
use async_graphql::{Context, ID, Object, SimpleObject};
use uuid::Uuid;

use crate::{
    CustomerStore,
    store::{RelationshipStore, RelationshipType},
};

#[derive(Default)]
pub struct RelationshipQuery;

#[Object]
impl RelationshipQuery {
    /// Retrieve all the customers who are related to the specified customer, optionally
    /// using the specified input type to filter.
    async fn direct_relationships(
        &self,
        context: &Context<'_>,
        #[graphql(desc = "the customer to inspect relationship for")] customer_id: ID,
        #[graphql(desc = "an optional relationship to analyzer")] relationship_type: Option<
            RelationshipType,
        >,
    ) -> Result<Vec<RelationshipInfo>> {
        let customers = context.data_unchecked::<CustomerStore>();
        let relationships = context.data_unchecked::<RelationshipStore>();

        let customer_id: Uuid = customer_id
            .parse()
            .with_context(|| "failed to parse the provided customer id")?;

        let customers = customers.all().await?;
        if customers
            .iter()
            .find(|customer| *customer.id() == customer_id)
            .is_none()
        {
            bail!("there is no customer with the specified id '{customer_id}");
        }

        let x = relationships
            .all()
            .await?
            .iter()
            .filter_map(|rel| {
                if rel.from_customer == customer_id
                    && (relationship_type.is_none()
                        || relationship_type.is_some_and(|rt| rt == rel.relationship_type))
                {
                    Some(RelationshipInfo {
                        from: customer_id.to_string(),
                        to: rel.to_customer.to_string(),
                        relationship_type: rel.relationship_type,
                    })
                } else {
                    None
                }
            })
            .collect::<Vec<RelationshipInfo>>();

        Ok(x)
    }
}

#[derive(Debug, SimpleObject)]
struct RelationshipInfo {
    pub from: String,
    pub to: String,
    #[graphql(name = "type")]
    pub relationship_type: RelationshipType,
}
