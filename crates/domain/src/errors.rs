use thiserror::Error;

/// Domain-level errors. Crate `api` maps these to HTTP envelope responses.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("entidad no encontrada")]
    NotFound,
    #[error("conflicto: {0}")]
    Conflict(String),
    #[error("entrada inválida: {0}")]
    Invalid(String),
    #[error("stock insuficiente")]
    InsufficientStock,
    #[error("permiso denegado")]
    Forbidden,
    #[error("idempotency replay")]
    IdempotencyReplay,
    #[error("not implemented")]
    NotImplemented,
    #[error("db: {0}")]
    Db(Box<surrealdb::Error>),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

// Boxed so `DomainResult` stays small (`surrealdb::Error` is a large enum;
// otherwise clippy::result_large_err fires across every repo fn).
impl From<surrealdb::Error> for DomainError {
    fn from(e: surrealdb::Error) -> Self {
        Self::Db(Box::new(e))
    }
}

impl DomainError {
    /// Choque pasajero al confirmar: no quedó nada escrito y se puede reintentar.
    /// El motor pone este texto en todas las sentencias de un `COMMIT` que choca.
    /// «failed transaction» a secas NO es un choque: tapa el error de otra
    /// sentencia, que [`CheckTx::check_tx`] sí muestra. La capa `api` contesta 503
    /// («reintente») con un choque y 500 con lo demás.
    pub fn is_retryable_db_conflict(&self) -> bool {
        matches!(self, Self::Db(e) if e.to_string().contains("read or write conflict"))
    }

    /// SCREAMING_SNAKE code for the error envelope.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "NOT_FOUND",
            Self::Conflict(_) => "CONFLICT",
            Self::Invalid(_) => "INVALID_INPUT",
            Self::InsufficientStock => "INSUFFICIENT_STOCK",
            Self::Forbidden => "FORBIDDEN",
            Self::IdempotencyReplay => "IDEMPOTENCY_REPLAY",
            Self::NotImplemented => "NOT_IMPLEMENTED",
            Self::Db(_) => "DB_ERROR",
            Self::Other(_) => "INTERNAL_ERROR",
        }
    }
}

/// `.check()` para consultas con `BEGIN … COMMIT`: devuelve el error de la
/// sentencia que falló, con su tipo, y no el genérico que el motor pone en las
/// demás.
pub trait CheckTx {
    fn check_tx(self) -> DomainResult<surrealdb::Response>;
}

impl CheckTx for surrealdb::Response {
    fn check_tx(mut self) -> DomainResult<surrealdb::Response> {
        use surrealdb::error::Db;
        // `false < true`: primero los errores con motivo; entre ellos, el más temprano.
        let culprit = self.take_errors().into_iter().min_by_key(|(slot, e)| {
            (
                matches!(e, surrealdb::Error::Db(Db::QueryNotExecuted)),
                *slot,
            )
        });
        match culprit {
            Some((_, e)) => Err(e.into()),
            None => Ok(self),
        }
    }
}

pub type DomainResult<T> = std::result::Result<T, DomainError>;
