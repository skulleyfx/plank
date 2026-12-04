//! Post-quantum hybrid key exchange coverage for the QUIC TLS layer.
//!
//! The transport uses the aws-lc-rs rustls provider with `prefer-post-quantum`,
//! so a client offers X25519MLKEM768 first and falls back to X25519, P-256 and
//! P-384.  These tests need the `openssl` command-line tool to mint a throwaway
//! loopback certificate.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kynet::Server as _;

use rustls::crypto::aws_lc_rs::{self as rlc, kx_group};
use rustls::crypto::{CryptoProvider, SupportedKxGroup};

use crate::native::RecordingCertificateVerifier;

/// The production fixed UDP payload used by the native transport tests.
const NATIVE_MTU: u16 = 1344;

struct TestCert {
    dir: PathBuf,
    cert: PathBuf,
    key: PathBuf,
    der_sha256: Vec<u8>,
}

impl TestCert {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "plank-pq-kx-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let cert = dir.join("cert.pem");
        let key = dir.join("key.pem");
        let der = dir.join("cert.der");
        let ok = Command::new("openssl")
            .args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1"])
            .args(["-nodes", "-days", "1", "-subj", "/CN=localhost"])
            .args(["-addext", "subjectAltName=DNS:localhost"])
            .arg("-keyout")
            .arg(&key)
            .arg("-out")
            .arg(&cert)
            .output()
            .expect("openssl is required for the key exchange tests")
            .status
            .success();
        assert!(ok, "openssl failed to create the test certificate");
        let ok = Command::new("openssl")
            .args(["x509", "-in"])
            .arg(&cert)
            .args(["-outform", "DER", "-out"])
            .arg(&der)
            .status()
            .unwrap()
            .success();
        assert!(ok, "openssl failed to convert the test certificate");
        let der_sha256 = aws_lc_rs_digest(&std::fs::read(&der).unwrap());
        Self { dir, cert, key, der_sha256 }
    }
}

impl Drop for TestCert {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn aws_lc_rs_digest(data: &[u8]) -> Vec<u8> {
    ::aws_lc_rs::digest::digest(&::aws_lc_rs::digest::SHA256, data).as_ref().to_vec()
}

fn provider_with_groups(groups: Vec<&'static dyn SupportedKxGroup>) -> Arc<CryptoProvider> {
    let mut provider = rlc::default_provider();
    provider.kx_groups = groups;
    Arc::new(provider)
}

fn client_config(
    provider: Arc<CryptoProvider>,
    expected_sha256: Vec<u8>,
) -> rustls::ClientConfig {
    let verifier = RecordingCertificateVerifier::new(
        Some(expected_sha256),
        Arc::new(Mutex::new(None)),
    );
    rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth()
}

async fn start_server(
    cert: &TestCert,
    provider: Arc<CryptoProvider>,
) -> (kynet::common::CommonServer, SocketAddr) {
    let chain = kynet::cert::load_cert_from_pem_file(Path::new(&cert.cert)).await.unwrap();
    let key = kynet::cert::load_private_key_from_pem_file(Path::new(&cert.key)).await.unwrap();
    let probe = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let addr = probe.local_addr().unwrap();
    drop(probe);
    let options = kynet::common::CommonServerOptions {
        max_idle_timeout: Some(Duration::from_secs(10)),
        keep_alive_interval: Some(Duration::from_secs(1)),
        max_udp_payload_size: Some(NATIVE_MTU),
        congestion_controller_factory: None,
        datagram_pacer: None,
    };
    let server =
        kynet::common::CommonServer::start_on_addr_with_provider(
            addr,
            vec![chain],
            key,
            &options,
            provider,
        )
        .unwrap();
    (server, addr)
}

async fn handshake(cert: &TestCert, provider: Arc<CryptoProvider>, mtu: u16) {
    handshake_with_server(cert, provider, Arc::new(rlc::default_provider()), mtu).await;
}

async fn handshake_with_server(
    cert: &TestCert,
    provider: Arc<CryptoProvider>,
    server_provider: Arc<CryptoProvider>,
    mtu: u16,
) {
    let (server, addr) = start_server(cert, server_provider).await;
    let tls = client_config(provider, cert.der_sha256.clone());
    let options = kynet::quinn::QuinnClientOptions {
        max_idle_timeout: Some(Duration::from_secs(10)),
        keep_alive_interval: Some(Duration::from_secs(1)),
        max_udp_payload_size: Some(mtu),
        certificate_hash: None,
        ..Default::default()
    };
    let (accepted, connected) = tokio::time::timeout(
        Duration::from_secs(10),
        async {
            tokio::join!(
                server.accept(),
                kynet::Connection::quinn_connect(addr, "localhost", Some(tls), &options),
            )
        },
    )
    .await
    .expect("QUIC handshake timed out");
    accepted.expect("server accept failed").expect("server closed");
    connected.expect("client handshake failed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quic_handshake_completes_with_mlkem_only_client() {
    let cert = TestCert::new("mlkem");
    handshake(&cert, provider_with_groups(vec![kx_group::X25519MLKEM768]), NATIVE_MTU).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quic_handshake_completes_with_x25519_only_client() {
    let cert = TestCert::new("x25519");
    handshake(&cert, provider_with_groups(vec![kx_group::X25519]), NATIVE_MTU).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quic_handshake_completes_with_p256_only_client() {
    let cert = TestCert::new("p256");
    handshake(&cert, provider_with_groups(vec![kx_group::SECP256R1]), NATIVE_MTU).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quic_handshake_completes_with_default_groups_at_minimum_mtu() {
    // QUIC's minimum datagram size: the hybrid ClientHello must still fit
    // across Initial packets.
    let cert = TestCert::new("default1200");
    handshake(&cert, Arc::new(rlc::default_provider()), 1200).await;
}

/// Drives a rustls QUIC handshake in memory and returns the negotiated key
/// exchange group name and the plain ClientHello size.
async fn negotiate(
    cert: &TestCert,
    client_provider: Arc<CryptoProvider>,
) -> (rustls::NamedGroup, usize) {
    let (group, hello, _) = negotiate_with(cert, client_provider, Arc::new(rlc::default_provider())).await;
    (group, hello)
}

/// Returns the group, the first ClientHello size and how many non-empty
/// flights the client sent (2 normally, 3 when the server sent a
/// HelloRetryRequest).
async fn negotiate_with(
    cert: &TestCert,
    client_provider: Arc<CryptoProvider>,
    server_provider: Arc<CryptoProvider>,
) -> (rustls::NamedGroup, usize, usize) {
    use rustls::quic::{ClientConnection, ServerConnection, Version};

    let chain = vec![kynet::cert::load_cert_from_pem_file(&cert.cert).await.unwrap()];
    let key = kynet::cert::load_private_key_from_pem_file(&cert.key).await.unwrap();
    let mut server_config = rustls::ServerConfig::builder_with_provider(server_provider)
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(chain, key)
    .unwrap();
    server_config.alpn_protocols = vec![b"kymux".to_vec()];
    let mut client_config = client_config(client_provider, cert.der_sha256.clone());
    client_config.alpn_protocols = vec![b"kymux".to_vec()];

    let mut client = ClientConnection::new(
        Arc::new(client_config),
        Version::V1,
        "localhost".try_into().unwrap(),
        vec![0u8; 16],
    )
    .unwrap();
    let mut server =
        ServerConnection::new(Arc::new(server_config), Version::V1, vec![0u8; 16]).unwrap();

    let mut client_hello_len = 0;
    let mut client_flights = 0;
    for round in 0..16 {
        let mut c2s = Vec::new();
        client.write_hs(&mut c2s);
        if round == 0 {
            client_hello_len = c2s.len();
        }
        if !c2s.is_empty() {
            client_flights += 1;
            server.read_hs(&c2s).unwrap();
        }
        let mut s2c = Vec::new();
        server.write_hs(&mut s2c);
        if !s2c.is_empty() {
            client.read_hs(&s2c).unwrap();
        }
        if !client.is_handshaking() && !server.is_handshaking() {
            break;
        }
    }
    assert!(!client.is_handshaking(), "client handshake did not finish");
    assert!(!server.is_handshaking(), "server handshake did not finish");
    let group = client.negotiated_key_exchange_group().expect("no negotiated group").name();
    assert_eq!(server.negotiated_key_exchange_group().unwrap().name(), group);
    (group, client_hello_len, client_flights)
}

#[tokio::test]
async fn hybrid_group_is_negotiated_when_both_sides_support_it() {
    let cert = TestCert::new("neg-default");
    let (group, hello) = negotiate(&cert, Arc::new(rlc::default_provider())).await;
    assert_eq!(group, rustls::NamedGroup::X25519MLKEM768);
    // The ML-KEM-768 encapsulation key alone is 1184 bytes, so the ClientHello
    // no longer fits in a single UDP payload at the 1344 byte transport MTU, so
    // it must span two Initial packets.
    assert!(hello > usize::from(NATIVE_MTU), "ClientHello is only {hello} bytes");
    eprintln!("default-provider ClientHello: {hello} bytes");
}

#[tokio::test]
async fn x25519_only_client_falls_back_to_x25519() {
    let cert = TestCert::new("neg-x25519");
    let (group, hello) = negotiate(&cert, provider_with_groups(vec![kx_group::X25519])).await;
    assert_eq!(group, rustls::NamedGroup::X25519);
    eprintln!("x25519-only ClientHello: {hello} bytes");
}

#[test]
fn default_provider_prefers_hybrid_then_classical_groups() {
    let names: Vec<_> = rlc::default_provider().kx_groups.iter().map(|g| g.name()).collect();
    assert_eq!(
        &names[..4],
        &[
            rustls::NamedGroup::X25519MLKEM768,
            rustls::NamedGroup::X25519,
            rustls::NamedGroup::secp256r1,
            rustls::NamedGroup::secp384r1,
        ]
    );
}

fn old_ring_host_groups() -> Arc<CryptoProvider> {
    provider_with_groups(vec![kx_group::X25519, kx_group::SECP256R1, kx_group::SECP384R1])
}

#[tokio::test]
async fn new_client_falls_back_to_x25519_against_old_host() {
    let cert = TestCert::new("old-host-neg");
    let (group, _, flights) = negotiate_with(
        &cert,
        Arc::new(rlc::default_provider()),
        old_ring_host_groups(),
    )
    .await;
    assert_eq!(group, rustls::NamedGroup::X25519);
    // rustls also sends an X25519 key share next to the hybrid one, so an old
    // host needs no HelloRetryRequest (a retry would add a third client flight:
    // ClientHello, ClientHello2, Finished).
    assert_eq!(flights, 2, "unexpected HelloRetryRequest round");
    let (_, _, flights) = negotiate_with(
        &cert,
        Arc::new(rlc::default_provider()),
        Arc::new(rlc::default_provider()),
    )
    .await;
    assert_eq!(flights, 2, "new host must not need a HelloRetryRequest");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quic_handshake_completes_against_old_host_at_1344() {
    let cert = TestCert::new("old-host-1344");
    handshake_with_server(&cert, Arc::new(rlc::default_provider()), old_ring_host_groups(), 1344).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quic_handshake_completes_against_old_host_at_1200() {
    let cert = TestCert::new("old-host-1200");
    handshake_with_server(&cert, Arc::new(rlc::default_provider()), old_ring_host_groups(), 1200).await;
}
