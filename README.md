# redis-like-cache

High-throughput, in-memory, sharded cache with per-shard LRU eviction, zero-copy reads (`Bytes` + `Arc`), and an async Tokio TCP interface.

## Features

- **Sharded concurrency**: Hash-based sharding reduces lock contention
- **LRU eviction**: Per-shard byte-based capacity with O(1) eviction
- **Zero-copy reads**: Lock-free read paths using `Arc<Bytes>` for shared ownership
- **Async TCP server**: Tokio-based server handles concurrent connections
- **Configurable**: Tune shard count and capacity via environment variables

## Prerequisites

Install Rust and Cargo:
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Or on macOS with Homebrew:
```bash
brew install rust
```

## Building

```bash
cargo build
```

For optimized release build:
```bash
cargo build --release
```

## Running the Server

### Default Configuration

```bash
cargo run --bin server
```

The server will start on `127.0.0.1:6379` by default.

### Custom Configuration

Configure via environment variables:

```bash
# Custom address and port
CACHE_ADDR=0.0.0.0:8080 cargo run --bin server

# Custom shard count (default: CPU count)
CACHE_SHARDS=16 cargo run --bin server

# Custom max bytes (default: 128MB)
CACHE_MAX_BYTES=268435456 cargo run --bin server  # 256MB

# All options together
CACHE_ADDR=0.0.0.0:8080 CACHE_SHARDS=8 CACHE_MAX_BYTES=134217728 cargo run --bin server
```

### Configuration Options

| Variable | Default | Description |
|----------|---------|-------------|
| `CACHE_ADDR` | `127.0.0.1:6379` | Server bind address and port |
| `CACHE_SHARDS` | CPU count | Number of shards for concurrent access |
| `CACHE_MAX_BYTES` | `134217728` (128MB) | Total cache capacity in bytes (split evenly per shard) |

## Usage

### Connecting to the Server

Use `telnet`, `nc` (netcat), or any TCP client:

```bash
# Using telnet
telnet 127.0.0.1 6379

# Using netcat
nc 127.0.0.1 6379
```

### Protocol Commands

The server uses a simple line-based text protocol. Commands are case-insensitive and newline-terminated.

#### SET - Store a key-value pair

```
SET key value
STORED
```

Example:
```
SET user:123 "John Doe"
STORED
```

#### GET - Retrieve a value

```
GET key
VALUE <value>
```

or

```
GET key
NOT_FOUND
```

Example:
```
GET user:123
VALUE John Doe
```

#### DELETE - Remove a key

```
DEL key
DELETED
```

or

```
DEL key
NOT_FOUND
```

You can also use `DELETE` instead of `DEL`:
```
DELETE user:123
DELETED
```

#### STATS - View cache statistics

```
STATS
HITS 42
MISSES 8
EVICTIONS 3
```

### Example Session

```bash
$ nc 127.0.0.1 6379
SET hello world
STORED
GET hello
VALUE world
SET foo bar
STORED
GET foo
VALUE bar
DEL hello
DELETED
GET hello
NOT_FOUND
STATS
HITS 2
MISSES 1
EVICTIONS 0
```

### Error Responses

- `ERR missing key` - Command requires a key but none was provided
- `ERR usage: SET key value` - SET command missing key or value
- `ERR unknown command` - Unrecognized command

## Architecture

### Sharding

Keys are distributed across shards using a hash function (`AHasher`). Each shard maintains:
- A concurrent hash map (`DashMap`) for O(1) lookups
- An LRU state tracker for eviction decisions
- Independent capacity limits

### LRU Eviction

- Per-shard byte-based capacity tracking
- O(1) touch operations on read
- Automatic eviction when capacity is exceeded
- Evicted keys are removed from the map atomically

### Zero-Copy Reads

Values are stored as `Arc<Bytes>`, allowing:
- Lock-free reads via `DashMap`
- Shared ownership without copying
- Efficient memory usage

## Performance Considerations

- **Shard count**: More shards reduce contention but increase memory overhead. Default (CPU count) is usually optimal.
- **Capacity**: Total capacity is divided evenly across shards. Each shard independently enforces its limit.
- **Concurrency**: Each shard can handle operations concurrently without blocking other shards.

## Development

### Running Tests

```bash
cargo test
```

### Code Structure

```
src/
├── lib.rs              # Library entry point
├── cache/
│   ├── mod.rs          # Cache facade and configuration
│   ├── shard.rs        # Per-shard storage and operations
│   └── lru.rs          # LRU state tracking
└── server/
    └── mod.rs          # TCP server and protocol handling
bin/
└── server.rs           # Server binary entry point
```

## License

This project is provided as-is for educational and development purposes.

