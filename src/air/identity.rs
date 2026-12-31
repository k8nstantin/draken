//! What this Mac is known by on its network: a certificate that it makes for itself, and the key to it.

use std::fmt;
use std::sync::Arc;

use ring::digest;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, version};

use crate::error::Error;
use crate::phone::proof::Seal;

/// The name in the certificate. constant: the same for everybody, so that it tells nothing about whose Mac it is.
pub const CALLED: &str = "draken.local";

/// A certificate and its key. The key is never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Identity {
    /// The certificate, as DER.
    pub certificate: Vec<u8>,
    /// The key, as PKCS 8.
    pub key: Vec<u8>,
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the identity of this Mac")
    }
}

fn failed(doing: &'static str) -> impl FnOnce(Box<dyn std::error::Error + Send + Sync>) -> Error {
    move |cause| Error::Encryption { doing, cause }
}

impl Identity {
    /// Makes a new one.
    ///
    /// # Errors
    /// When the Mac has no random numbers.
    pub fn make() -> Result<Self, Error> {
        let made = rcgen::generate_simple_self_signed([CALLED.to_owned()]);
        let made = made.map_err(|cause| failed("making the certificate")(cause.into()))?;
        Ok(Self {
            certificate: made.cert.der().to_vec(),
            key: made.signing_key.serialize_der(),
        })
    }

    /// The SHA-256 of the certificate, by which the phone knows this Mac.
    #[must_use]
    pub fn seal(&self) -> Seal {
        let mut seal = [0; 32];
        let made = digest::digest(&digest::SHA256, &self.certificate);
        // Both are as long as a SHA-256 is.
        for (to, from) in seal.iter_mut().zip(made.as_ref()) {
            *to = *from;
        }
        seal
    }

    /// How TLS is spoken with it: version 1.3 and no older one.
    ///
    /// # Errors
    /// When the key does not belong to the certificate, or one of them is damaged.
    #[expect(
        deprecated,
        reason = "ring has no key exchange that withstands a quantum computer; the other library needs a C compiler and CMake to build, and what goes over the home Wi-Fi is not worth it"
    )]
    pub fn speaks(&self) -> Result<Arc<ServerConfig>, Error> {
        let doing = "using the certificate";
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let speaks = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&version::TLS13])
            .map_err(|cause| failed(doing)(cause.into()))?
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(self.certificate.clone())],
                PrivateKeyDer::from(PrivatePkcs8KeyDer::from(self.key.clone())),
            )
            .map_err(|cause| failed(doing)(cause.into()))?;
        Ok(Arc::new(speaks))
    }
}

#[cfg(test)]
mod tests {
    use super::Identity;

    #[test]
    fn each_identity_is_another_one_and_can_be_used() {
        let (one, other) = (Identity::make().unwrap(), Identity::make().unwrap());
        assert_ne!(one.seal(), other.seal());
        assert_eq!(one.seal(), one.seal(), "always the same");
        assert!(one.speaks().is_ok());
        let mixed = Identity {
            key: other.key,
            certificate: one.certificate.clone(),
        };
        assert!(mixed.speaks().is_err());
        assert_eq!(format!("{one:?}"), "the identity of this Mac");
    }
}
