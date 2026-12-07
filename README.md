![Laravel Rust ConvertKit](banners/laravel-rust-convertkit.png)

# Laravel Rust ConvertKit

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-convertkit?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-convertkit/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-convertkit/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-convertkit/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-convertkit?style=flat-square)](LICENSE.md)

[ConvertKit (Kit)](https://kit.com/) API v3 client for [Laravel for Rust](https://laravel.com/rust): subscribers, forms, sequences, tags and broadcasts.

Rust port of [jeffersongoncalves/laravel-convertkit](https://github.com/jeffersongoncalves/laravel-convertkit). Forms, sequences and tags share one `Lists` resource (`list`, `subscribe`).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-convertkit = { git = "https://github.com/jeffersongoncalves/laravel-rust-convertkit" }
```

```rust
providers.add(laravel_rust_convertkit::ConvertKitServiceProvider);
```

| Env | Default | |
|---|---|---|
| `CONVERTKIT_API_KEY` | unset | Public key: forms, sequences, tags |
| `CONVERTKIT_API_SECRET` | unset | Secret: subscribers, broadcasts, tag removal |
| `CONVERTKIT_BASE_URL` | `https://api.convertkit.com/v3` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_convertkit::{ConvertKit, Subscriber};
use serde_json::json;

async fn signup(kit: Inject<ConvertKit>) -> laravel::Result<()> {
    let ann = Subscriber {
        email: "ann@acme.com".into(),
        first_name: Some("Ann".into()),
        fields: Some(json!({ "company": "Acme" })),
    };
    kit.forms().subscribe(1234, &ann).await?;
    kit.tags().subscribe(55, &ann).await?;
    kit.sequences().list().await?;
    let page = kit.subscribers().list(Some(1)).await?;
    kit.create_broadcast("December news", "<p>Hi!</p>", None).await?;
    Ok(())
}
```

| Call | Credential |
|---|---|
| `forms()`, `sequences()`, `tags()`: `list()`, `subscribe(id, &Subscriber)` | key |
| `subscribers()`: `list(page)`, `get(id)`, `update(id, first_name, fields)`, `unsubscribe(email)` | secret |
| `broadcasts(page)`, `create_broadcast(subject, content, template)`, `remove_tag(tag, subscriber)` | secret |

Every call returns the API's JSON as `serde_json::Value`; `request(method, path, data, Auth::Key | Auth::Secret)` reaches any other endpoint.

## Errors

`Result<Value, ConvertKitError>`: `InvalidArgument` (the key or secret the endpoint needs isn't set; nothing was sent), `Api { status, message, body }` with ConvertKit's `message` or `error_message`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
