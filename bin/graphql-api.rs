use ::tracing::instrument;
use anyhow::{Context, Result};
use async_graphql::{
    ParseRequestError,
    http::{MultipartOptions, receive_batch_body},
};
use lambda_http::{Body, Error, Request, Response, http::StatusCode, run, service_fn};

use sam_clement::{CustomerStore, graphql::Schema, store::RelationshipStore};
use tracing_subscriber::{EnvFilter, fmt::format::FmtSpan};

#[instrument(level = "Debug", name = "[graphql]", skip_all)]
pub async fn graphql_handler(schema: &Schema, request: Request) -> Result<Response<Body>> {
    let content_type = request
        .headers()
        .get("content-type")
        .and_then(|header| header.to_str().ok())
        .map(ToOwned::to_owned);

    let body = request.body().as_ref();
    let request = match receive_batch_body(content_type, body, MultipartOptions::default()).await {
        Err(ParseRequestError::PayloadTooLarge) => {
            return Ok(Response::builder()
                .status(StatusCode::PAYLOAD_TOO_LARGE)
                .body(Body::Empty)?);
        }
        Err(e) => {
            return Ok(Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .header("content-type", "text/plain")
                .body(Body::Text(e.to_string()))?);
        }
        Ok(request) => request,
    };

    let single_request = match request.into_single() {
        Ok(request) => request,
        Err(e) => {
            return Ok(Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .header("content-type", "text/plain")
                .body(Body::Text(e.to_string()))?);
        }
    };

    let response = schema.execute(single_request).await;

    let response_builder = Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json");

    let response_builder = if response.is_ok() {
        response_builder.header(
            "cache-control",
            response
                .cache_control
                .value()
                .unwrap_or(String::from("no-cache")),
        )
    } else {
        response_builder
    };

    Ok(response_builder.body(Body::Text(serde_json::to_string_pretty(&response)?))?)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_level(true)
        .with_ansi(cfg!(debug_assertions))
        .with_target(true)
        .with_span_events(FmtSpan::NEW | FmtSpan::CLOSE)
        .compact()
        .try_init()
        .expect("failed to initialize tracing");

    let customers = CustomerStore::default()
        .await
        .with_context(|| "Failed to initialize the default application")?;

    let relationships = RelationshipStore::default()
        .await
        .with_context(|| "failed to create the relationship store")?;

    let schema = sam_clement::graphql::create_schema(customers, relationships);
    let schema_ref = &schema;

    run(service_fn(move |request: Request| async move {
        graphql_handler(schema_ref, request).await
    }))
    .await
}
