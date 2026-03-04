use crate::common::{SourceFormat, TableType};
use crate::error::DscribeError;
use arrow::array::RecordBatch;
use aws_config::BehaviorVersion;
use aws_credential_types::provider::ProvideCredentials;
use datafusion::common::DFSchema;
use datafusion::datasource::file_format::{
    csv::CsvFormat, json::JsonFormat, parquet::ParquetFormat, FileFormat,
};
use datafusion::datasource::listing::*;
use datafusion::prelude::*;
use object_store::aws::AmazonS3Builder;
use object_store::local::LocalFileSystem;
use std::sync::Arc;
use url::Url;

pub struct DataFusionEngine {
    ctx: SessionContext,
}

impl DataFusionEngine {
    pub async fn new() -> Result<Self, DscribeError> {
        let config = SessionConfig::new().with_information_schema(true);
        let ctx = SessionContext::new_with_config(config);

        Ok(DataFusionEngine { ctx })
    }

    pub async fn register_table(
        &self,
        table_name: &str,
        path_config: &TableType,
        format: &SourceFormat,
    ) -> Result<(), DscribeError> {
        // match format to Datafusion Format
        let df_format: Arc<dyn FileFormat> = match format {
            SourceFormat::Parquet => Arc::new(ParquetFormat::default()),
            SourceFormat::Csv => Arc::new(CsvFormat::default()),
            SourceFormat::Tsv => Arc::new(CsvFormat::default().with_delimiter(9)),
            SourceFormat::Json => Arc::new(JsonFormat::default()),
        };

        let options: ListingOptions = match path_config {
            TableType::Local { root, filename } => ListingOptions::new(df_format),
            TableType::S3(config) => {
                if let Some(collect_stat) = config.collect_stats {
                    ListingOptions::new(df_format).with_collect_stat(collect_stat)
                } else {
                    // If no collect_stats (None) then false as default
                    ListingOptions::new(df_format).with_collect_stat(false)
                }
            }
        };

        // match tabletype to get the correct path(local, s3, [other clouds in the future?])
        let path = match path_config {
            TableType::Local { root, filename } => {
                let local_fs = LocalFileSystem::new_with_prefix(root)?;
                let url = Url::parse("file://local_data/")?;
                self.ctx.register_object_store(&url, Arc::new(local_fs));
                format!("file://local_data/{filename}")
            }
            TableType::S3(config) => {
                let mut s3_builder = AmazonS3Builder::new()
                    .with_bucket_name(&config.bucket)
                    .with_region(&config.region);

                if config.anonymous {
                    s3_builder = s3_builder.with_skip_signature(true);
                } else {
                    let aws_config = aws_config::defaults(BehaviorVersion::latest())
                        .region(aws_config::Region::new(config.region.clone()))
                        .load()
                        .await;

                    let credentials = aws_config
                        .credentials_provider()
                        .ok_or(DscribeError::AwsCredentialProviderError)?;

                    let creds = credentials.provide_credentials().await?;

                    s3_builder = s3_builder
                        .with_access_key_id(creds.access_key_id())
                        .with_secret_access_key(creds.secret_access_key());
                }
                let s3 = s3_builder.build()?;

                let path = format!("s3://{}", &config.bucket);
                let s3_path = Url::parse(&path)?;
                self.ctx.register_object_store(&s3_path, Arc::new(s3));
                format!("s3://{}/{}", &config.bucket, &config.prefix)
            }
        };
        let table = ListingTable::try_new(
            ListingTableConfig::new(ListingTableUrl::parse(path)?)
                .with_listing_options(options)
                .infer_schema(&self.ctx.state())
                .await?,
        )?;

        self.ctx.register_table(table_name, Arc::new(table))?;
        Ok(())
    }

    pub async fn run_query(self, query: &str) -> Result<Vec<RecordBatch>, DscribeError> {
        let df = self.ctx.sql(query).await?;
        Ok(df.collect().await?)
    }
}

#[cfg(test)]
mod tests {
    use crate::common::{S3Config, TableType};
    use crate::fusion_engine::DataFusionEngine;
    use tokio;

    #[tokio::test]
    async fn load_local_table() {
        let path_config = TableType::Local {
            root: "data_examples".to_string(),
            filename: "onlinefoods.csv".to_string(),
        };

        let engine = DataFusionEngine::new().await.unwrap();
        engine
            .register_table(
                "online_foods",
                &path_config,
                &crate::common::SourceFormat::Csv,
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn load_s3_table() {
        let s3_config = S3Config::new(
            "noaa-ghcn-pds",
            "csv/by-year",
            "us-east-1",
            true,
            Some(false),
        );
        let s3_table_path = TableType::S3(s3_config);

        let engine = DataFusionEngine::new().await.unwrap();
        engine
            .register_table("weather", &s3_table_path, &crate::common::SourceFormat::Csv)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn debug_s3_listing() {
        use futures::stream::StreamExt;
        use futures::TryStreamExt;
        use object_store::aws::AmazonS3Builder;
        use object_store::ObjectStore;

        let s3 = AmazonS3Builder::new()
            .with_bucket_name("noaa-ghcn-pds")
            .with_region("us-east-1")
            .with_skip_signature(true)
            .build()
            .unwrap();

        let prefix = object_store::path::Path::from("csv/by_year");
        let files: Vec<_> = s3.list(Some(&prefix)).take(5).try_collect().await.unwrap();

        for f in &files {
            eprintln!("file: {} size: {}", f.location, f.size);
        }
        assert!(!files.is_empty());
    }

    #[tokio::test]
    async fn debug_s3_head() {
        use object_store::aws::AmazonS3Builder;
        use object_store::path::Path;
        use object_store::ObjectStore;

        let s3 = AmazonS3Builder::new()
            .with_bucket_name("noaa-ghcn-pds")
            .with_region("us-east-1")
            .with_skip_signature(true)
            .build()
            .unwrap();

        let path = Path::from("csv/by_year/2024.csv");
        match s3.head(&path).await {
            Ok(meta) => eprintln!("found: {} size: {}", meta.location, meta.size),
            Err(e) => eprintln!("error: {e:?}"),
        }
    }

    #[tokio::test]
    async fn query_local_table() {
        let path_config = TableType::Local {
            root: "data_examples".to_string(),
            filename: "onlinefoods.csv".to_string(),
        };

        let engine = DataFusionEngine::new().await.unwrap();
        engine
            .register_table(
                "online_foods",
                &path_config,
                &crate::common::SourceFormat::Csv,
            )
            .await
            .unwrap();
        let result = engine
            .run_query("SELECT * FROM online_foods LIMIT 10;")
            .await
            .unwrap();

        assert_eq!(result.get(0).unwrap().num_rows(), 10)
    }

    #[tokio::test]
    async fn query_s3_table() {
        let s3_config = S3Config::new(
            "noaa-ghcn-pds",
            "csv/by_year",
            "us-east-1",
            true,
            Some(false),
        );
        let s3_table_path = TableType::S3(s3_config);

        let engine = DataFusionEngine::new().await.unwrap();
        engine
            .register_table("weather", &s3_table_path, &crate::common::SourceFormat::Csv)
            .await
            .unwrap();
        let result = engine
            .run_query("SELECT * FROM weather LIMIT 10;")
            .await
            .unwrap();

        assert_eq!(result.get(0).unwrap().num_rows(), 10);
        assert_eq!(result.get(0).unwrap().num_columns(), 8);
    }
}
