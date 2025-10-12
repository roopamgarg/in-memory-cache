use std::env;
use std::sync::Arc;

use redis_like_cache::{serve, Cache, CacheBuilder};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = env::var("CACHE_ADDR").unwrap_or_else(|_| "127.0.0.1:6379".to_string());

    let mut builder = CacheBuilder::default();
    if let Ok(raw) = env::var("CACHE_SHARDS") {
        if let Ok(shards) = raw.parse() {
            builder = builder.shards(shards);
        }
    }
    if let Ok(raw) = env::var("CACHE_MAX_BYTES") {
        if let Ok(max_bytes) = raw.parse() {
            builder = builder.max_bytes(max_bytes);
        }
    }

    let cache = Arc::new(Cache::new(builder.build()));
    serve(&addr, cache).await
}

