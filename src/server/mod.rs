use std::io;
use std::sync::Arc;

use bytes::Bytes;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use crate::cache::Cache;

/// Start a simple line-based TCP server.
pub async fn serve(addr: &str, cache: Arc<Cache>) -> io::Result<()> {
    let listener = TcpListener::bind(addr).await?;
    loop {
        let (socket, _) = listener.accept().await?;
        let cache = Arc::clone(&cache);
        tokio::spawn(async move {
            if let Err(err) = handle_connection(socket, cache).await {
                eprintln!("connection error: {err}");
            }
        });
    }
}

async fn handle_connection(stream: TcpStream, cache: Arc<Cache>) -> io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            break;
        }

        let trimmed = line.trim_end_matches(|c| c == '\n' || c == '\r');
        if trimmed.is_empty() {
            continue;
        }

        let mut parts = trimmed.splitn(3, ' ');
        let cmd = parts.next().unwrap_or("");
        match cmd.to_ascii_uppercase().as_str() {
            "GET" => {
                if let Some(key) = parts.next() {
                    match cache.get(key.as_bytes()) {
                        Some(val) => {
                            writer.write_all(b"VALUE ").await?;
                            writer.write_all(&val).await?;
                            writer.write_all(b"\n").await?;
                        }
                        None => {
                            writer.write_all(b"NOT_FOUND\n").await?;
                        }
                    }
                } else {
                    writer.write_all(b"ERR missing key\n").await?;
                }
            }
            "SET" => {
                if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
                    cache.set(
                        Bytes::copy_from_slice(key.as_bytes()),
                        Bytes::copy_from_slice(value.as_bytes()),
                    );
                    writer.write_all(b"STORED\n").await?;
                } else {
                    writer.write_all(b"ERR usage: SET key value\n").await?;
                }
            }
            "DEL" | "DELETE" => {
                if let Some(key) = parts.next() {
                    let removed = cache.delete(key.as_bytes());
                    if removed {
                        writer.write_all(b"DELETED\n").await?;
                    } else {
                        writer.write_all(b"NOT_FOUND\n").await?;
                    }
                } else {
                    writer.write_all(b"ERR missing key\n").await?;
                }
            }
            "STATS" => {
                let stats = cache.stats();
                let line = format!(
                    "HITS {}\nMISSES {}\nEVICTIONS {}\n",
                    stats.hits, stats.misses, stats.evictions
                );
                writer.write_all(line.as_bytes()).await?;
            }
            _ => {
                writer.write_all(b"ERR unknown command\n").await?;
            }
        }
    }

    Ok(())
}

