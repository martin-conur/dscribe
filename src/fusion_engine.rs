use crate::common::{S3Config, SourceFormat, TableType};
use crate::error::DscribeError;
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
    ) -> Result<(), DscribeError> {
        // match format to Datafusion Format
        todo!();
    }
}
