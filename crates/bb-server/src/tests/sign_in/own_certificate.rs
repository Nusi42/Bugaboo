//! The certificate the server created itself, for the AI apps of the organization (*Connect an AI
//! app*): where it is and the file, for administrators only, and only the public certificate.

use std::sync::Arc;

use axum::http::StatusCode;
use bb_api::{LimitsConfig, ProbeHandle, router};
use bb_app::status::RunningDatabase;
use bb_testing::{TestResult, each_database};

use super::http::{ADA_EMAIL, Browser, called, options};
use super::rig::{PASSWORD, Rig};
use crate::probe::Probe;

const WHERE: &str = "/api/v1/admin/certificate";
const FILE: &str = "/api/v1/admin/certificate/file";
const CONNECTION: &str = "/api/v1/oauth/connection";
/// A certificate as the file holds it: the test needs no real one, only its bytes.
const PEM: &str = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n";

/// The router of the rig with a probe that knows the certificate file, if there is one.
fn app(rig: &Rig, certificate: Option<std::path::PathBuf>) -> axum::Router {
    let mut options = options(rig, LimitsConfig::default());
    options.probe = ProbeHandle::new(Arc::new(
        Probe::new(
            rig.database.clone(),
            rig.seal.clone(),
            RunningDatabase::BuiltIn,
            None,
            rig.services.log_writes(),
            rig.folder.path().to_path_buf(),
        )
        .with_own_certificate(certificate),
    ));
    router(options)
}

#[tokio::test]
async fn ai_22_only_an_administrator_sees_and_downloads_the_certificate_the_server_created()
-> TestResult {
    each_database("ai_22_own_certificate", async |db| {
        let rig = Rig::start(db).await?;
        let file = rig.folder.path().join("own-cert.pem");
        std::fs::write(&file, PEM)?;
        let app = app(&rig, Some(file.clone()));
        let used = called();
        let mut ada = Browser::new(&app, &used);
        ada.set_up(&rig).await?;

        // The administrator sees where the file is and downloads the public certificate.
        let seen = ada.send("GET", WHERE, None).await?;
        assert_eq!(seen.status, StatusCode::OK, "{}", seen.body);
        assert_eq!(seen.body["path"], file.display().to_string());
        let got = ada.send("GET", FILE, None).await?;
        assert_eq!(got.status, StatusCode::OK);
        assert_eq!(got.header("content-type"), "application/x-pem-file");
        assert_eq!(got.header("content-length"), PEM.len().to_string());

        // Anybody else is refused both, and somebody not signed in is told to sign in.
        let mut bob = ada.invite("bob@example.test", "Bob").await?;
        for path in [WHERE, FILE] {
            let refused = bob.send("GET", path, None).await?;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{path}");
            let mut stranger = Browser::new(&app, &used);
            let unknown = stranger.send("GET", path, None).await?;
            assert_eq!(unknown.status, StatusCode::UNAUTHORIZED, "{path}");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn ai_22_a_server_without_a_certificate_of_its_own_has_none_to_show() -> TestResult {
    each_database("ai_22_no_own_certificate", async |db| {
        let rig = Rig::start(db).await?;
        let app = app(&rig, None);
        let used = called();
        let mut ada = Browser::new(&app, &used);
        ada.set_up(&rig).await?;
        for path in [WHERE, FILE] {
            let none = ada.send("GET", path, None).await?;
            assert_eq!(none.status, StatusCode::NOT_FOUND, "{path}");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn ai_22_the_page_to_connect_an_app_knows_whether_the_server_created_its_certificate()
-> TestResult {
    each_database("ai_22_connection_own_certificate", async |db| {
        let rig = Rig::start(db).await?;
        let file = rig.folder.path().join("own-cert.pem");
        std::fs::write(&file, PEM)?;
        let used = called();
        // With a certificate of its own: everybody who is signed in learns that there is one, but
        // not where it is (that stays with the administrators).
        let with = app(&rig, Some(file.clone()));
        let mut ada = Browser::new(&with, &used);
        ada.set_up(&rig).await?;
        let mut bob = ada.invite("bob@example.test", "Bob").await?;
        let seen = bob.send("GET", CONNECTION, None).await?;
        assert_eq!(seen.status, StatusCode::OK, "{}", seen.body);
        assert_eq!(seen.body["own_certificate"], serde_json::json!(true));
        assert!(!seen.body.to_string().contains("own-cert.pem"));
        // Without one: the page has no certificate to talk about.
        let without = app(&rig, None);
        let mut ada = Browser::new(&without, &used);
        ada.sign_in(ADA_EMAIL, PASSWORD).await?;
        let none = ada.send("GET", CONNECTION, None).await?;
        assert_eq!(none.body["own_certificate"], serde_json::json!(false));
        Ok(())
    })
    .await
}
