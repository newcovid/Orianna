use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("JSON 序列化/反序列化错误: {0}")]
    Json(#[from] serde_json::Error),

    #[error("插件安全校验失败: {0}")]
    PluginValidation(String),

    #[error("公式解析错误: {0}")]
    ExpressionParse(String),

    #[error("无效参数: {0}")]
    InvalidInput(String),

    #[error("锁获取失败: {0}")]
    LockPoisoned(String),

    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
}

pub type CoreResult<T> = Result<T, CoreError>;
