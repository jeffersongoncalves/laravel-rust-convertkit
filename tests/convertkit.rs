use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_convertkit::{ConvertKit, ConvertKitConfig, ConvertKitError, Subscriber};
use serde_json::{Value, json};

fn kit(secret: Option<&str>) -> ConvertKit {
    ConvertKit::new(ConvertKitConfig {
        api_key: Some("pub".into()),
        api_secret: secret.map(str::to_owned),
        ..ConvertKitConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn uses_key_or_secret() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "subscription": { "id": 1 } }));
            let kit = kit(Some("sec"));
            kit.tags()
                .subscribe(
                    7,
                    &Subscriber {
                        email: "ann@acme.com".into(),
                        first_name: Some("Ann".into()),
                        ..Subscriber::default()
                    },
                )
                .await?;
            kit.subscribers().list(Some(2)).await?;
            kit.remove_tag(7, 42).await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.convertkit.com/v3/tags/7/subscribe"
            );
            assert_eq!(
                sent[0].json::<Value>().unwrap(),
                json!({ "email": "ann@acme.com", "first_name": "Ann", "api_key": "pub" })
            );
            assert_eq!(
                sent[1].url(),
                "https://api.convertkit.com/v3/subscribers?page=2&api_secret=sec"
            );
            assert_eq!(sent[2].method(), "DELETE");
            assert_eq!(
                sent[2].url(),
                "https://api.convertkit.com/v3/subscribers/42/tags/7?api_secret=sec"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response().status(401).json(
                    json!({ "error": "Authorization Failed", "message": "API Key not valid" }),
                ),
            );
            assert!(matches!(
                kit(None).subscribers().list(None).await,
                Err(ConvertKitError::InvalidArgument(_))
            ));
            match kit(None).forms().list().await {
                Err(ConvertKitError::Api {
                    status, message, ..
                }) => {
                    assert_eq!((status, message.as_str()), (401, "API Key not valid"));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
