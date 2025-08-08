use anyhow::{Result, bail};
use bon::Builder;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Represents a single customer in the system
#[derive(Debug, Clone, Deserialize, Serialize, Builder, PartialEq)]
#[builder(on(String, into))]
pub struct Customer {
    // Unique customer identifier
    #[builder(default = Uuid::now_v7())]
    #[serde(default)]
    id: Uuid,
    // Customer name
    name: String,
    // Customer email
    email: String,
    // Customer address
    address: String,
    /// the phone number for the customer
    phone: String,
}

impl Customer {
    /// Validate this instance is valid, a customer must have a name which is non-empty,
    /// a non-empty email address which contains an '@', and a non-empty address
    pub fn is_valid(&self) -> Result<()> {
        // customers must have a valid name
        if self.name.is_empty() {
            bail!("a customer cannot have an empty name");
        }

        if self.email.is_empty() || self.email.find('@').is_none() {
            bail!("a customer's email; address must be non-empty and contain an '@");
        }

        if self.address.is_empty() {
            bail!("a customer cannot have an empty address");
        }

        let re_phone =
            Regex::new(r#"^(?xi) (\+\d{1,3}\s*)? \((\d{3})\) (\s*) (\d{3}) - (\d{4})$"#)?;

        if self.phone.is_empty() || !re_phone.is_match(&self.phone) {
            bail!(
                "a customer phone must be non-empty and of the following format '+X (XXX) XXX-XXXX', the country code is optional"
            );
        }

        Ok(())
    }

    pub fn id(&self) -> &Uuid {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn phone(&self) -> &str {
        &self.phone
    }
}

/// Create a customer from a JSON value
impl TryFrom<Value> for Customer {
    type Error = anyhow::Error;
    fn try_from(value: Value) -> std::result::Result<Self, Self::Error> {
        let customer: Self = serde_json::from_value(value)?;
        customer.is_valid()?;
        Ok(customer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use serde_json::json;

    #[rstest]
    #[case::valid(json!({
        "id": Uuid::now_v7(),
        "name": "customer name",
        "email": "customer@email.com",
        "address": "customer address",
        "phone": "(000) 000-0000",
    }))]
    #[should_panic]
    #[case::no_name(json!({
        "id": Uuid::now_v7(),
        "email": "customer@email.com",
        "address": "customer address",
        "phone": "(000) 000-0000",

    }))]
    #[should_panic]
    #[case::empty_name(json!({
        "id": Uuid::now_v7(),
        "name": "",
        "email": "customer@email.com",
        "phone": "(000) 000-0000",
        "address": "customer address"
    }))]
    #[should_panic]
    #[case::no_email(json!({
        "id": Uuid::now_v7(),
        "name": "customer name",
        "phone": "(000) 000-0000",
        "address": "customer address"
    }))]
    #[should_panic]
    #[case::empty_email(json!({
        "id": Uuid::now_v7(),
        "name": "customer name",
        "email": "",
        "phone": "(000) 000-0000",
        "address": "customer address"
    }))]
    #[should_panic]
    #[case::email_invalid(json!({
        "id": Uuid::now_v7(),
        "name": "customer name",
        "email": "email.com",
        "phone": "(000) 000-0000",
        "address": "customer address"
    }))]
    #[should_panic]
    #[case::no_address(json!({
        "id": Uuid::now_v7(),
        "email": "customer@email.com",
        "phone": "(000) 000-0000",
        "name": "customer name",
    }))]
    #[should_panic]
    #[case::empty_address(json!({
        "id": Uuid::now_v7(),
        "name": "customer name",
        "phone": "(000) 000-0000",
        "email": "customer@email.com",
        "address": ""
    }))]
    #[should_panic]
    #[case::phone_invalid(json!({
        "id": Uuid::now_v7(),
        "name": "customer name",
        "email": "email.com",
        "phone": "(000) 00-0000",
        "address": "customer address"
    }))]
    #[should_panic]
    #[case::no_phone(json!({
        "id": Uuid::now_v7(),
        "email": "customer@email.com",
        "name": "customer name",
    }))]
    #[should_panic]
    #[case::empty_phone(json!({
        "id": Uuid::now_v7(),
        "name": "customer name",
        "phone": "",
        "email": "customer@email.com",
        "address": ""
    }))]
    fn test_from_value(#[case] value: Value) {
        Customer::try_from(value).unwrap();
    }

    #[rstest]
    fn test_builder() {
        let customer_id = Uuid::now_v7();
        let customer = Customer::builder()
            .id(customer_id)
            .address("customer address")
            .name("customer name")
            .email("customer@email.com")
            .phone("(111) 222-3333")
            .build();

        let customer_two: Customer = serde_json::from_value(json!({
            "id": customer_id,
            "name": "customer name",
            "email": "customer@email.com",
            "address": "customer address",
            "phone": "(111) 222-3333",
        }))
        .unwrap();

        assert_eq!(customer, customer_two)
    }

    #[rstest]
    fn test_default_id() {
        let customer = Customer::try_from(json!({
            "name": "customer name",
            "email": "customer@email.com",
            "address": "customer address",
            "phone": "+1 (000) 000-0000",
        }))
        .unwrap();

        assert_eq!(customer.id, Uuid::default());
        assert_eq!(customer.id, Uuid::nil());
    }
}
