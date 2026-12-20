use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use surrealdb_cnf::ConfigMap;
use surrealdb_kvs::{Key, TransactionType};
use surrealdb_kvs_surrealkv::{Datastore, SurrealKvConfig};

fn max_wal_len(dir: &Path) -> u64 {
    std::fs::read_dir(dir.join("wal"))
        .expect("wal directory exists")
        .filter_map(Result::ok)
        .map(|entry| entry.metadata().expect("wal metadata").len())
        .max()
        .unwrap_or(0)
}

#[tokio::main]
async fn main() -> ExitCode {
    let dir = std::env::temp_dir().join(format!(
        "repro_surrealkv_wal_prealloc_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");

    let config = ConfigMap::from_config_string("wal_preallocation=false")
        .map_keys(|k| format!("surrealkv_{k}"))
        .load::<SurrealKvConfig>();
    let path = dir.to_string_lossy().into_owned();
    let ds = Datastore::new(&path, config)
        .await
        .expect("open datastore");

    let tx = ds
        .transaction(TransactionType::Write)
        .await
        .expect("begin write transaction");
    tx.set(Key::from(b"k".as_slice()), b"v".to_vec())
        .await
        .expect("set key");
    tx.commit().await.expect("commit");

    let wal_bytes = max_wal_len(&dir);
    Datastore::shutdown(&ds).await.expect("shutdown");
    let _ = std::fs::remove_dir_all(&dir);

    println!("Active WAL file size with wal_preallocation=false: {wal_bytes} bytes");
    if wal_bytes >= 1024 * 1024 {
        eprintln!(
            "FAIL: WAL segment was still preallocated ({wal_bytes} bytes >= 1 MiB) despite wal_preallocation=false"
        );
        return ExitCode::FAILURE;
    }

    println!("PASS: WAL preallocation was disabled ({wal_bytes} bytes < 1 MiB)");
    ExitCode::SUCCESS
}
