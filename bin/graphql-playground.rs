use async_graphql::http::GraphiQLSource;
use lambda_http::{Body, Error, Request, Response, http::StatusCode, run, service_fn, tracing};

/// - https://github.com/awslabs/aws-lamcbda-rust-runtime/tree/main/examples
pub async fn function_handler(_event: Request) -> Result<Response<Body>, Error> {
    let playground = GraphiQLSource::build()
        .endpoint("/v1")
        .header("authorization", "Bearer api_key")
        .finish();

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/html")
        .body(Body::Text(playground))?)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing::init_default_subscriber();

    run(service_fn(function_handler)).await
}
