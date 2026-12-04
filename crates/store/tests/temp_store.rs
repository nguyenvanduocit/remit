//! The store works on with no file to spare: a full volume under the temp directory (the signal log's trim failed with
//! `unable to open database file` on 2026-12-03 as the disk filled) or no file descriptor left. Its own test binary,
//! as it lowers the process's file limit.
#![expect(
    clippy::disallowed_methods,
    reason = "the test sets its fixture up and drives the program as a person would, outside the code under test"
)]

use std::os::fd::AsRawFd;

use model::Time;
use rusqlite::Connection;
use rustix::process::{Resource, getrlimit, setrlimit};
use store::Store;

#[tokio::test(flavor = "multi_thread")]
async fn the_signal_log_is_trimmed_when_no_new_file_can_be_opened() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("remit.db");
    Store::open(&path).unwrap().close().unwrap();
    // 60,000 readings of a stream, 50 keys, all past the window: enough that the trim needs room beyond the database.
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            r#"WITH RECURSIVE i(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM i WHERE n < 60000)
            INSERT INTO readings(key, rev, at, seq, doc) SELECT 'event:k' || (n % 50), n, 0, n, '{"pad":"' || hex(randomblob(100)) || '"}' FROM i;"#,
        )
        .unwrap();
    let s = Store::open(&path).unwrap();

    // The lowest free descriptor is the probe's: with the limit just above it, no file can be opened, as on a full volume.
    let probe = std::fs::File::open(&path).unwrap();
    let limit = getrlimit(Resource::Nofile);
    let mut none_left = limit;
    none_left.current = Some(u64::try_from(probe.as_raw_fd()).unwrap() + 1);
    setrlimit(Resource::Nofile, none_left).unwrap();
    let forgot = s
        .update(|tx| tx.forget_readings(Time(time::OffsetDateTime::now_utc()), 1000))
        .await;
    setrlimit(Resource::Nofile, limit).unwrap();
    drop(probe);

    assert_eq!(forgot.unwrap(), 60_000 - 50, "all but the newest of each key go");
    s.close().unwrap();
}
