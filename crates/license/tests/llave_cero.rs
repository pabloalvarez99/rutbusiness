//! Nadie sin la llave privada del emisor puede fabricar una licencia que el
//! binario acepte.
//!
//! La tabla de claves traía una clave de desarrollo de 32 bytes en cero. Ese
//! punto es de orden 4: con `s = 0` y `R` entre sus cuatro múltiplos, una firma
//! "válida" sale sola en pocos intentos.

use license::keys::LICENSER_KEYS;
use license::verify::parse_and_verify;

/// Codificaciones de los cuatro puntos del subgrupo de orden 4.
fn puntos_de_orden_bajo() -> [[u8; 32]; 4] {
    let mut identidad = [0u8; 32];
    identidad[0] = 1;
    let mut orden_dos = [0xff; 32];
    orden_dos[0] = 0xec;
    orden_dos[31] = 0x7f;
    let mut opuesto = [0u8; 32];
    opuesto[31] = 0x80;
    [identidad, orden_dos, [0u8; 32], opuesto]
}

fn base64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[test]
fn no_se_puede_falsificar_una_licencia_sin_llave_privada() {
    for (key_id, did) in LICENSER_KEYS {
        for intento in 0..64 {
            for r in puntos_de_orden_bajo() {
                let mut firma = [0u8; 64];
                firma[..32].copy_from_slice(&r);
                let licencia = serde_json::json!({
                    "schema_version": 1,
                    "license_id": format!("falsa-{intento}"),
                    "tenant_id": "00000000-0000-0000-0000-000000000000",
                    "tier": "enterprise",
                    "features": [],
                    "seat_count": 1,
                    "issued_at": "2026-01-01T00:00:00Z",
                    "expires_at": "2999-01-01T00:00:00Z",
                    "issuer_did": did,
                    "key_id": key_id,
                    "signature": base64(&firma),
                });
                let bytes = serde_json::to_vec(&licencia).expect("json");
                assert!(
                    parse_and_verify(&bytes).is_err(),
                    "licencia falsa aceptada con la clave {key_id} (intento {intento})"
                );
            }
        }
    }
}
