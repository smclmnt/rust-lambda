use super::CustomerStore;
use anyhow::Result;
use tokio::sync::OnceCell;
use tracing::debug;

#[derive(Debug)]
pub struct Application {
    customers: CustomerStore,
}

#[bon::bon]
impl Application {
    pub fn customers(&self) -> &CustomerStore {
        &self.customers
    }

    pub async fn default() -> Result<&'static Self> {
        static APP: OnceCell<Application> = OnceCell::const_new();

        APP.get_or_try_init(|| async {
            debug!("Initializing default application");

            Ok(Self {
                customers: super::customer_store::default_customer_store().await?,
            })
        })
        .await
    }

    #[builder(finish_fn = build)]
    pub async fn mock(customers: crate::MockDynamoDbStore) -> Result<Self> {
        Ok(Self {
            customers: CustomerStore::Mock(customers),
        })
    }
}
