//! Cifrado en reposo (AES-256-GCM) de credenciales guardadas en SQLite.
//!
//! Origen de la clave maestra, en este orden:
//! 1. `ORQESTRAI_MASTER_KEY`: 64 caracteres hex (32 bytes). Generar con `openssl rand -hex 32`.
//! 2. Archivo `ORQESTRAI_MASTER_KEY_FILE` (por defecto `~/.orqestrai/master.key`). Si no existe,
//!    se genera una clave aleatoria y se guarda con permisos 600.
//!
//! No hay clave fija de respaldo: si no se puede obtener una clave persistente, el arranque falla.

use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use std::path::PathBuf;
use std::sync::OnceLock;
use tracing::{error, info};

static MASTER_KEY: OnceLock<[u8; 32]> = OnceLock::new();

fn decode_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn parse_key(hex: &str) -> Option<[u8; 32]> {
    decode_hex(hex.trim())?.try_into().ok()
}

fn key_file_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ORQESTRAI_MASTER_KEY_FILE") {
        if !p.trim().is_empty() {
            return Some(PathBuf::from(p.trim()));
        }
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".orqestrai").join("master.key"))
}

fn write_key_file(path: &PathBuf, key: &[u8; 32]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(encode_hex(key).as_bytes())?;
    f.write_all(b"\n")
}

fn resolve_master_key() -> Result<[u8; 32], String> {
    if let Ok(hex) = std::env::var("ORQESTRAI_MASTER_KEY") {
        if !hex.trim().is_empty() {
            return parse_key(&hex).ok_or_else(|| {
                "ORQESTRAI_MASTER_KEY debe tener 64 caracteres hexadecimales (openssl rand -hex 32)".to_string()
            });
        }
    }

    let path = key_file_path()
        .ok_or("No se pudo determinar la ruta de la clave maestra (define HOME u ORQESTRAI_MASTER_KEY_FILE)")?;
    if path.exists() {
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
        return parse_key(&content)
            .ok_or_else(|| format!("{} no contiene una clave válida de 64 caracteres hex", path.display()));
    }

    let key: [u8; 32] = Aes256Gcm::generate_key(&mut OsRng).into();
    write_key_file(&path, &key).map_err(|e| format!("No se pudo crear {}: {}", path.display(), e))?;
    info!("🔐 Clave maestra nueva generada en {}", path.display());
    Ok(key)
}

/// Resuelve la clave maestra al arrancar el hub. Devuelve error si la configuración es inválida,
/// para detectarlo en el arranque y no al guardar o leer una credencial.
pub fn init_master_key() -> Result<(), String> {
    if MASTER_KEY.get().is_some() {
        return Ok(());
    }
    let key = resolve_master_key()?;
    let _ = MASTER_KEY.set(key);
    Ok(())
}

pub fn get_master_key() -> [u8; 32] {
    *MASTER_KEY.get_or_init(|| match resolve_master_key() {
        Ok(k) => k,
        Err(e) => {
            // Solo en procesos que no llamaron a init_master_key (p. ej. tests o subcomandos CLI).
            // Lo cifrado con una clave efímera no podrá leerse tras reiniciar.
            error!("❌ {}. Se usa una clave efímera solo para este proceso.", e);
            Aes256Gcm::generate_key(&mut OsRng).into()
        }
    })
}

pub fn encrypt_token(plaintext: &str, master_key: &[u8; 32]) -> Result<(Vec<u8>, Vec<u8>), String> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(master_key));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_bytes())
        .map_err(|e| format!("Fallo al cifrar credencial: {:?}", e))?;

    Ok((ciphertext, nonce.to_vec()))
}

pub fn decrypt_token(ciphertext: &[u8], nonce_bytes: &[u8], master_key: &[u8; 32]) -> Result<String, String> {
    if nonce_bytes.len() != 12 {
        return Err("Tamaño de nonce inválido (esperado 12 bytes)".to_string());
    }

    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(master_key));
    let nonce = Nonce::from_slice(nonce_bytes);

    let decrypted_bytes = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| format!("Fallo al descifrar credencial: {:?}", e))?;

    String::from_utf8(decrypted_bytes).map_err(|e| format!("Texto plano UTF-8 corrupto: {:?}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_random_key() {
        let key: [u8; 32] = Aes256Gcm::generate_key(&mut OsRng).into();
        let other: [u8; 32] = Aes256Gcm::generate_key(&mut OsRng).into();
        let (c, n) = encrypt_token("ghp_test", &key).unwrap();
        assert_eq!(decrypt_token(&c, &n, &key).unwrap(), "ghp_test");
        assert!(decrypt_token(&c, &n, &other).is_err());
    }

    #[test]
    fn parse_key_validates_length_and_hex() {
        assert!(parse_key(&"ab".repeat(32)).is_some());
        assert!(parse_key("abcd").is_none());
        assert!(parse_key(&"zz".repeat(32)).is_none());
    }

    #[test]
    fn key_file_is_created_with_restricted_permissions() {
        let dir = std::env::temp_dir().join(format!("orq-key-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("master.key");
        let key: [u8; 32] = Aes256Gcm::generate_key(&mut OsRng).into();
        write_key_file(&path, &key).unwrap();
        assert_eq!(parse_key(&std::fs::read_to_string(&path).unwrap()), Some(key));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(write_key_file(&path, &key).is_err(), "no debe sobrescribir una clave existente");
        let _ = std::fs::remove_dir_all(dir);
    }
}
