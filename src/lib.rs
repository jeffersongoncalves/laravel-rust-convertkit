//! ConvertKit (Kit) API v3 client for Laravel for Rust: subscribers, forms, sequences, tags and
//! broadcasts.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `CONVERTKIT_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertKitConfig {
    /// Public key (`CONVERTKIT_API_KEY`): forms, sequences and tags.
    pub api_key: Option<String>,
    /// Secret (`CONVERTKIT_API_SECRET`): subscribers, broadcasts, tag removal.
    pub api_secret: Option<String>,
    /// `CONVERTKIT_BASE_URL`, default `https://api.convertkit.com/v3`.
    pub base_url: String,
}

impl Default for ConvertKitConfig {
    fn default() -> Self {
        Self {
            api_key: None,
            api_secret: None,
            base_url: "https://api.convertkit.com/v3".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum ConvertKitError {
    /// The key or secret the endpoint needs isn't configured; nothing was sent.
    InvalidArgument(&'static str),
    /// ConvertKit refused the call: its `message` (or `error_message`), the HTTP status and the
    /// whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for ConvertKitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => f.write_str(message),
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "ConvertKit request failed: {error}"),
        }
    }
}

impl std::error::Error for ConvertKitError {}

pub type Result<T> = std::result::Result<T, ConvertKitError>;

/// Which credential an endpoint takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    Key,
    Secret,
}

/// A subscriber to add to a form, sequence or tag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subscriber {
    pub email: String,
    pub first_name: Option<String>,
    /// Custom fields, e.g. `json!({"company": "Acme"})`.
    pub fields: Option<Value>,
}

/// ConvertKit API v3 client.
#[derive(Debug, Clone, Default)]
pub struct ConvertKit {
    config: ConvertKitConfig,
}

fn page(page: Option<u32>) -> Value {
    page.map_or_else(|| json!({}), |page| json!({ "page": page }))
}

#[allow(clippy::missing_errors_doc)]
impl ConvertKit {
    #[must_use]
    pub fn new(config: ConvertKitConfig) -> Self {
        Self { config }
    }

    fn credential(&self, auth: Auth) -> Result<(&'static str, String)> {
        let (name, value, message) = match auth {
            Auth::Secret => (
                "api_secret",
                &self.config.api_secret,
                "A ConvertKit API secret is required for this endpoint. Set CONVERTKIT_API_SECRET.",
            ),
            Auth::Key => (
                "api_key",
                &self.config.api_key,
                "A ConvertKit API key is required for this endpoint. Set CONVERTKIT_API_KEY.",
            ),
        };
        value
            .clone()
            .filter(|v| !v.is_empty())
            .map(|v| (name, v))
            .ok_or(ConvertKitError::InvalidArgument(message))
    }

    /// Call any endpoint. GET/DELETE send `data` and the credential in the query string, the
    /// others in a JSON body.
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        data: Value,
        auth: Auth,
    ) -> Result<Value> {
        let (name, credential) = self.credential(auth)?;
        let mut data = match data {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        data.insert(name.into(), json!(credential));
        let http = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .accept_json();
        let request = match method {
            "GET" | "DELETE" => {
                let query: Vec<(String, String)> = data
                    .into_iter()
                    .map(|(k, v)| (k, v.as_str().map_or_else(|| v.to_string(), str::to_owned)))
                    .collect();
                let http = if method == "GET" {
                    http.get(path)
                } else {
                    http.delete(path)
                };
                http.query(query)
            }
            "PUT" => http.put(path).json(Value::Object(data)),
            _ => http.post(path).json(Value::Object(data)),
        };
        let response = request.send().await.map_err(ConvertKitError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["error_message"].as_str())
                .map_or_else(
                    || format!("ConvertKit API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(ConvertKitError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    #[must_use]
    pub const fn subscribers(&self) -> Subscribers<'_> {
        Subscribers(self)
    }

    #[must_use]
    pub const fn forms(&self) -> Lists<'_> {
        Lists(self, "forms")
    }

    #[must_use]
    pub const fn sequences(&self) -> Lists<'_> {
        Lists(self, "sequences")
    }

    #[must_use]
    pub const fn tags(&self) -> Lists<'_> {
        Lists(self, "tags")
    }

    pub async fn broadcasts(&self, page_number: Option<u32>) -> Result<Value> {
        self.request("GET", "/broadcasts", page(page_number), Auth::Secret)
            .await
    }

    /// A draft broadcast; `template` is an email layout template name.
    pub async fn create_broadcast(
        &self,
        subject: &str,
        content: &str,
        template: Option<&str>,
    ) -> Result<Value> {
        let mut body = json!({ "subject": subject, "content": content });
        if let Some(template) = template {
            body["email_layout_template"] = json!(template);
        }
        self.request("POST", "/broadcasts", body, Auth::Secret)
            .await
    }

    /// Remove a tag from a subscriber.
    pub async fn remove_tag(
        &self,
        tag_id: impl fmt::Display,
        subscriber_id: impl fmt::Display,
    ) -> Result<Value> {
        self.request(
            "DELETE",
            &format!("/subscribers/{subscriber_id}/tags/{tag_id}"),
            json!({}),
            Auth::Secret,
        )
        .await
    }
}

/// Subscribers (secret).
pub struct Subscribers<'a>(&'a ConvertKit);

#[allow(clippy::missing_errors_doc)]
impl Subscribers<'_> {
    pub async fn list(&self, page_number: Option<u32>) -> Result<Value> {
        self.0
            .request("GET", "/subscribers", page(page_number), Auth::Secret)
            .await
    }

    pub async fn get(&self, id: impl fmt::Display) -> Result<Value> {
        self.0
            .request(
                "GET",
                &format!("/subscribers/{id}"),
                json!({}),
                Auth::Secret,
            )
            .await
    }

    pub async fn update(
        &self,
        id: impl fmt::Display,
        first_name: Option<&str>,
        fields: Option<Value>,
    ) -> Result<Value> {
        let mut body = json!({});
        if let Some(first_name) = first_name {
            body["first_name"] = json!(first_name);
        }
        if let Some(fields) = fields {
            body["fields"] = fields;
        }
        self.0
            .request("PUT", &format!("/subscribers/{id}"), body, Auth::Secret)
            .await
    }

    pub async fn unsubscribe(&self, email: &str) -> Result<Value> {
        self.0
            .request(
                "PUT",
                "/unsubscribe",
                json!({ "email": email }),
                Auth::Secret,
            )
            .await
    }
}

/// Forms, sequences or tags (public key).
pub struct Lists<'a>(&'a ConvertKit, &'static str);

#[allow(clippy::missing_errors_doc)]
impl Lists<'_> {
    pub async fn list(&self) -> Result<Value> {
        self.0
            .request("GET", &format!("/{}", self.1), json!({}), Auth::Key)
            .await
    }

    pub async fn subscribe(&self, id: impl fmt::Display, subscriber: &Subscriber) -> Result<Value> {
        let mut body = json!({ "email": subscriber.email });
        if let Some(first_name) = &subscriber.first_name {
            body["first_name"] = json!(first_name);
        }
        if let Some(fields) = &subscriber.fields {
            body["fields"] = fields.clone();
        }
        self.0
            .request(
                "POST",
                &format!("/{}/{id}/subscribe", self.1),
                body,
                Auth::Key,
            )
            .await
    }
}

/// Reads `CONVERTKIT_*` and registers a shared [`ConvertKit`] (`Inject<ConvertKit>`).
pub struct ConvertKitServiceProvider;

impl ServiceProvider for ConvertKitServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = ConvertKitConfig::default();
        let filled = |key: &str| env.get::<String>(key).filter(|v| !v.is_empty());
        config.set(ConvertKitConfig {
            api_key: filled("CONVERTKIT_API_KEY"),
            api_secret: filled("CONVERTKIT_API_SECRET"),
            base_url: filled("CONVERTKIT_BASE_URL").unwrap_or(defaults.base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<ConvertKitConfig>().clone();
        app.instance(ConvertKit::new(config));
    }
}
