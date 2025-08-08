resource "aws_dynamodb_table" "relationship-table" {
  name         = "Relationship"
  billing_mode = "PAY_PER_REQUEST"
  hash_key     = "id"
  range_key    = "from_customer"

  attribute {
    name = "id"
    type = "S"
  }

  attribute {
    name = "from_customer"
    type = "S"
  }
}

output "RelationshipTable" {
  value = aws_dynamodb_table.customers-table.arn
}
