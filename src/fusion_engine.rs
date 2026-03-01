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
        format: &SourceFormat,
    ) -> Result<(), DscribeError> {
        // match format to Datafusion Format
        let df_format: Arc<dyn FileFormat> = match format {
            SourceFormat::Parquet => Arc::new(ParquetFormat::default()),
            SourceFormat::Csv => Arc::new(CsvFormat::default()),
            SourceFormat::Tsv => Arc::new(CsvFormat::default().with_delimiter(9)),
            SourceFormat::Json => Arc::new(JsonFormat::default()),
        };

        // match tabletype to get the correct path(local, s3, [other clouds in the future?])
        let path = match path_config {
            TableType::Local { root, filename } => {
                let local_fs = LocalFileSystem::new_with_prefix(root)?;
                let url = Url::parse("file://local_data/")?;
                self.ctx.register_object_store(&url, Arc::new(local_fs));
                format!("file://local_data/{filename}")
            }
            // TODO: implement S3. I want to fast-foward with local only for now
            TableType::S3(_config) => unreachable!(),
        };
        let options = ListingOptions::new(df_format);
        let table = ListingTable::try_new(
            ListingTableConfig::new(ListingTableUrl::parse(path)?)
                .with_listing_options(options)
                .infer_schema(&self.ctx.state())
                .await?,
        )?;

        self.ctx.register_table(table_name, Arc::new(table))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::common::TableType;
    use crate::fusion_engine::DataFusionEngine;
    use tokio;

    #[tokio::test]
    async fn load_table() {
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
}
