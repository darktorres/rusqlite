//! The `photo-gallery-defaults` build has SQLite's snapshot calls: a reader that opens the snapshot another reader took sees the
//! state that one began at, and not a commit made since.

#[cfg(all(feature = "bundled", feature = "photo-gallery-defaults"))]
#[test]
fn a_reader_opens_the_state_another_began_at() -> rusqlite::Result<()> {
    use rusqlite::{Connection, ffi};

    let dir = tempfile::tempdir().expect("a temporary folder");
    let path = dir.path().join("snapshot.db");
    let writer = Connection::open(&path)?;
    writer.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE t(x); INSERT INTO t VALUES (1);")?;
    let first = Connection::open(&path)?;
    let second = Connection::open(&path)?;
    first.execute_batch("BEGIN")?;
    let count = |c: &Connection| c.query_row("SELECT count(*) FROM t", [], |r| r.get::<_, i64>(0));
    assert_eq!(count(&first)?, 1);
    let mut snapshot = std::ptr::null_mut();
    // SAFETY: the handle is the open connection's, in a read transaction, as `sqlite3_snapshot_get` wants; the snapshot is freed
    // below, once no connection opens it any more.
    let got = unsafe { ffi::sqlite3_snapshot_get(first.handle(), c"main".as_ptr(), &mut snapshot) };
    assert_eq!(got, ffi::SQLITE_OK);
    writer.execute_batch("INSERT INTO t VALUES (2);")?;
    // A connection that has read nothing yet does not know the file is in WAL mode, and its snapshot open is refused.
    assert_eq!(count(&second)?, 2);
    second.execute_batch("BEGIN")?;
    // SAFETY: the snapshot is the one taken above, not freed yet; the connection is open and in a transaction that has read
    // nothing.
    let opened = unsafe { ffi::sqlite3_snapshot_open(second.handle(), c"main".as_ptr(), snapshot) };
    assert_eq!(opened, ffi::SQLITE_OK);
    assert_eq!(count(&second)?, 1, "the second reader sees the state the first began at");
    second.execute_batch("COMMIT")?;
    assert_eq!(count(&second)?, 2, "without the snapshot it sees the commit");
    first.execute_batch("COMMIT")?;
    // SAFETY: the snapshot came from `sqlite3_snapshot_get` and is freed once.
    unsafe { ffi::sqlite3_snapshot_free(snapshot) };
    Ok(())
}
