pub enum TableType {
    Local { root: String, filename: String },
    S3(S3Config),
}

#[derive(Debug)]
pub struct S3Config {
    pub bucket: String,
    pub prefix: String,
    pub region: String,
    pub anonymous: bool,
    pub collect_stats: Option<bool>,
}

impl S3Config {
    pub fn new(
        bucket: &str,
        prefix: &str,
        region: &str,
        anonymous: bool,
        collect_stats: Option<bool>,
    ) -> S3Config {
        S3Config {
            bucket: bucket.into(),
            prefix: prefix.into(),
            region: region.into(),
            anonymous,
            collect_stats,
        }
    }
}

pub enum SourceFormat {
    Parquet,
    Csv,
    Tsv,
    Json,
    // Excel(Sheet) // needs implementation
}
