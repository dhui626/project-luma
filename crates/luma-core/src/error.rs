use thiserror::Error;

#[derive(Debug, Error)]
pub enum LumaError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("RAW decode error: {0}")]
    Decode(String),

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("Invalid metadata: {0}")]
    InvalidMetadata(String),

    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),

    #[error("Pipeline error: {0}")]
    Pipeline(String),

    #[error("Encode error: {0}")]
    Encode(String),

    #[error("Recipe/preset error: {0}")]
    Recipe(String),

    #[error("Operation cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, LumaError>;
