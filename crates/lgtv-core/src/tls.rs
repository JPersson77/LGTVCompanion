//! All TLS setup for talking to TVs (SSAP on port 3001).
//!
//! CLAUDE.md: the crypto provider (`ring`) appears only in this module, so swapping
//! it, or replacing rustls, stays contained here.

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{
    CryptoProvider, WebPkiSupportedAlgorithms, verify_tls12_signature, verify_tls13_signature,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, ServerConfig, SignatureScheme};
use std::io;
use std::sync::{Arc, OnceLock};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

/// The one place the crypto provider is chosen.
// rustls 0.23.48 marks the ring provider deprecated because ring has no post-quantum
// key exchange. That only exists in TLS 1.3, and we use TLS 1.2 only, so it doesn't
// apply. In rustls 0.24 the providers move to separate crates (`rustls-ring`).
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// TLS 1.2 only, like the C++ `ssl::context::tlsv12_client` (plan.md, 2026-12-11).
const VERSIONS: &[&rustls::SupportedProtocolVersion] = &[&rustls::version::TLS12];

/// Client settings for TVs, built once. (`Arc` is a thread-safe reference-counted
/// pointer, like `std::shared_ptr`.)
fn client_config() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let provider = provider();
            let verifier = Arc::new(AcceptTvCertificate {
                algorithms: provider.signature_verification_algorithms,
            });
            let config = ClientConfig::builder_with_provider(provider)
                .with_protocol_versions(VERSIONS)
                .expect("the ring provider supports TLS 1.2")
                .dangerous()
                .with_custom_certificate_verifier(verifier)
                .with_no_client_auth();
            Arc::new(config)
        })
        .clone()
}

/// Run the TLS handshake on an open TCP connection to `host`.
///
/// Port of: LGTV Companion Service/web_os_client.cpp onConnect() / onSSLhandshake()
// PORT-NOTE: C++ sends `host` (the TV's IP) as SNI. rustls never sends an IP address
// as SNI (RFC 6066 allows only DNS names), so for an IP no SNI is sent. TVs don't
// appear to need it; verify on the TV.
pub async fn handshake(tcp: TcpStream, host: &str) -> io::Result<TlsStream<TcpStream>> {
    let name = ServerName::try_from(host.to_string())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    TlsConnector::from(client_config()).connect(name, tcp).await
}

/// Accepts whatever certificate the TV presents: TVs use self-signed certificates,
/// and the C++ app doesn't verify them either. The handshake signatures are still
/// checked with the provider's algorithms (CLAUDE.md), so the session keys really
/// come from the holder of that certificate.
// PORT-NOTE: candidate after parity: remember the certificate's fingerprint at
// pairing and check it on later connections (CLAUDE.md).
#[derive(Debug)]
struct AcceptTvCertificate {
    algorithms: WebPkiSupportedAlgorithms,
}

// Implementing a trait = providing the virtual functions of an abstract base class.
impl ServerCertVerifier for AcceptTvCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// Server settings for the mock TV in tests (kept here so the provider stays in one
/// place). Not used by the app.
#[doc(hidden)]
pub fn test_server_config(
    certificate: CertificateDer<'static>,
    key: PrivateKeyDer<'static>,
) -> Arc<ServerConfig> {
    let config = ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(VERSIONS)
        .expect("the ring provider supports TLS 1.2")
        .with_no_client_auth()
        .with_single_cert(vec![certificate], key)
        .expect("valid test certificate");
    Arc::new(config)
}
