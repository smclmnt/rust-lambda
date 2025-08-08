use anyhow::{Context as AnyhowContext, Result, bail};
use async_graphql::{Context, ID, Object};
use uuid::Uuid;

use crate::{
    CustomerStore,
    store::{RelationshipStore, RelationshipType},
};

#[derive(Default)]
pub struct RelationshipMutation;

#[Object]
impl RelationshipMutation {
    /// Retrieve all the customers who are related to the specified customer, optionally
    /// using the specified input type to filter.
    async fn note_relationship(
        &self,
        context: &Context<'_>,
        #[graphql(desc = "the customer the relationship originates from")] from_customer: ID,
        #[graphql(desc = "the customer the relationship goes to")] to_customer: ID,
        #[graphql(desc = "The relationship type")] relationship_type: RelationshipType,
    ) -> Result<bool> {
        let customers = context.data_unchecked::<CustomerStore>();
        let relationships = context.data_unchecked::<RelationshipStore>();

        let from_customer: Uuid = from_customer
            .parse()
            .with_context(|| "failed to parse the provided from customer id")?;

        let to_customer: Uuid = to_customer
            .parse()
            .with_context(|| "failed to parse the provided to customer id")?;

        let customer_list = customers.all().await?;
        if customer_list
            .iter()
            .find(|c| *c.id() == from_customer)
            .is_none()
        {
            bail!("The from customer '{from_customer} does not exist");
        }

        if customer_list
            .iter()
            .find(|c| *c.id() == to_customer)
            .is_none()
        {
            bail!("The to customer '{to_customer} does not exist");
        }

        if relationships
            .check(&from_customer, &to_customer)
            .await
            .is_ok_and(|rel| rel.is_some())
        {
            relationships
                .update(&from_customer, &to_customer, relationship_type.into())
                .await?;
        } else {
            relationships
                .create(&from_customer, &to_customer, relationship_type.into())
                .await?;
        }

        Ok(true)
    }
}
