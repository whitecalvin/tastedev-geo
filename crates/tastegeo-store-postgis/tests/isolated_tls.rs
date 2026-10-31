//! Certificate policy and cancellation against the explicitly owned lifecycle fixture.
use std::time::Duration;

#[tokio::test]
#[ignore = "requires the owned lifecycle TLS fixture and explicit expected outcome"]
async fn isolated_verified_tls_and_cancel() {
    let url = std::env::var("TASTEGEO_LIFECYCLE_TLS_URL").expect("owned TLS URL required");
    let expected = std::env::var("TASTEGEO_LIFECYCLE_TLS_SUCCESS")
        .expect("explicit TLS expectation required")
        == "true";
    let connected = tastegeo_postgis_transport::connect(&url).await;
    assert_eq!(connected.is_ok(), expected, "TLS trust/hostname policy");
    if let Ok((client, policy)) = connected {
        let row = client
            .query_one(
                "SELECT current_database(), marker FROM public.test_environment",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, String>(0), "tastegeo_lifecycle_20261031");
        assert_eq!(
            row.get::<_, String>(1),
            std::env::var("TASTEGEO_LIFECYCLE_MARKER").unwrap()
        );
        let token = client.cancel_token();
        let cancel = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            assert!(tastegeo_postgis_transport::cancel(token, policy).await);
        });
        let error = client
            .simple_query("SELECT pg_sleep(10)")
            .await
            .unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::QUERY_CANCELED)
        );
        cancel.await.unwrap();
        assert_eq!(
            client
                .query_one("SELECT 1", &[])
                .await
                .unwrap()
                .get::<_, i32>(0),
            1
        );
    }
}
