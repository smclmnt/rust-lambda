resource "aws_dynamodb_table" "customers-table" {
  name         = "Customers"
  billing_mode = "PAY_PER_REQUEST"
  hash_key     = "id"

  attribute {
    name = "id"
    type = "S"
  }

  attribute {
    name = "email"
    type = "S"
  }

  global_secondary_index {
    name            = "customer_email_index"
    hash_key        = "email"
    projection_type = "KEYS_ONLY"
  }
}

output "CustomersTable" {
  value = aws_dynamodb_table.customers-table.arn
}
