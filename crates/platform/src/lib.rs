//! `platform`: piezas de infraestructura que comparten los binarios
//! (`pharma-api`, `pharma-service`, `pharma`). No conoce reglas de negocio.
//!
//! - [`auth`]: emite y verifica JWT, y hashea claves con argon2id.
//! - [`telemetry`]: logs JSON y exportación OTLP opcional.
//! - [`jobs`]: trabajos programados y utilidades de respaldo.

pub mod auth;
pub mod jobs;
pub mod telemetry;
