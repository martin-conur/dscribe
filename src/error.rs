use thiserror::Error;

#[derive(Debug, Error)]
pub enum DscribeError {
    #[error("DataFusion error: {0}")]
    DataFusion(#[from] datafusion::error::DataFusionError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Object Store error: {0}")]
    ObjectStoreError(#[from] object_store::Error),
    #[error("Url parse error: {0}")]
    UrlParseError(#[from] url::ParseError),
    #[error("AWS Credential error: {0}")]
    AwsCredentialError(#[from] aws_credential_types::provider::error::CredentialsError),
    #[error("AWS Credential Provider error")]
    AwsCredentialProviderError,
}
