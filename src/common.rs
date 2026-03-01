pub enum TableType {
    Local { root: String, filename: String },
    S3(S3Config),
}

#[derive(Debug)]
pub struct S3Config {
    pub datasource_type: String,
    pub bucket: String,
    pub prefix: String,
    pub region: String,
    pub anonymous: bool,
}

pub enum SourceFormat {
    Parquet,
    Csv,
    Tsv,
    Json,
    // Excel(Sheet) // needs implementation
}
