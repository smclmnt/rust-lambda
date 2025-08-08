use async_graphql::{ID, Object};

use crate::Customer;

pub struct MaskedCustomer(Customer);

#[Object]
impl MaskedCustomer {
    async fn id(&self) -> ID {
        ID::from(self.0.id())
    }

    async fn name(&self) -> String {
        self.0.name().to_owned()
    }

    async fn email(&self) -> String {
        Self::mask(self.0.email())
    }

    async fn address(&self) -> String {
        Self::mask(self.0.address())
    }

    async fn phone(&self) -> String {
        Self::mask(self.0.phone())
    }
}

impl MaskedCustomer {
    fn mask(data: &str) -> String {
        let mut bytes = Vec::<u8>::with_capacity(data.len());
        bytes.fill(b'X');
        String::from_utf8_lossy(&bytes).to_string()
    }
}

impl From<Customer> for MaskedCustomer {
    fn from(value: Customer) -> Self {
        Self(value)
    }
}
