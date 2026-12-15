//! SQLite persistence for the ordered mission list and the next unique ID.
use crate::{parse, Command, Entry, Operand};
use rusqlite::{params, Connection};
use std::{error::Error, fs, io, path::Path};

pub type StorageResult<T> = Result<T, Box<dyn Error>>;

pub(crate) struct MissionStorage {
    connection: Connection,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl MissionStorage {
    pub(crate) fn open(path: &Path) -> StorageResult<Self> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        connection.busy_timeout(std::time::Duration::from_secs(3))?;
        connection.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS mission_entries (
                 id INTEGER PRIMARY KEY CHECK(id > 0),
                 position INTEGER NOT NULL UNIQUE CHECK(position >= 0),
                 step TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS mission_metadata (
                 singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
                 next_id INTEGER NOT NULL CHECK(next_id > 0)
             );
             INSERT OR IGNORE INTO mission_metadata(singleton, next_id) VALUES (1, 1);
             COMMIT;",
        )?;
        Ok(Self { connection })
    }

    pub(crate) fn load(&self) -> StorageResult<(Vec<Entry>, u64)> {
        let mut stmt = self.connection.prepare(
            "SELECT id, step FROM mission_entries ORDER BY position",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        let mut entries = Vec::new();
        for row in rows {
            let (id, text) = row?;
            let id = u64::try_from(id)?;
            let step = match parse(&format!("ADD {text}")) {
                Ok(Command::Change(t)) => match t.operand1 {
                    Operand::Step(step) => step,
                    _ => return Err(invalid("Datubāzē ir nederīgs misijas ieraksts").into()),
                },
                _ => return Err(invalid("Datubāzē ir nederīga misijas komanda").into()),
            };
            entries.push(Entry { id, step });
        }
        let next: i64 = self.connection.query_row(
            "SELECT next_id FROM mission_metadata WHERE singleton = 1", [], |row| row.get(0),
        )?;
        let next_id = u64::try_from(next)?;
        if next_id == 0 || entries.iter().any(|e| e.id == 0 || e.id >= next_id) {
            return Err(invalid("Datubāzē ir nederīga ierakstu numerācija").into());
        }
        Ok((entries, next_id))
    }

    /// Save a small mission snapshot atomically. Both its order and ID counter
    /// commit together; any SQL failure rolls the entire transaction back.
    pub(crate) fn save(&mut self, entries: &[Entry], next_id: u64) -> StorageResult<()> {
        let tx = self.connection.transaction()?;
        tx.execute("DELETE FROM mission_entries", [])?;
        {
            let mut stmt = tx.prepare("INSERT INTO mission_entries(id, position, step) VALUES (?1, ?2, ?3)")?;
            for (position, entry) in entries.iter().enumerate() {
                stmt.execute(params![i64::try_from(entry.id)?, i64::try_from(position)?, entry.step.to_string()])?;
            }
        }
        tx.execute("UPDATE mission_metadata SET next_id = ?1 WHERE singleton = 1", [i64::try_from(next_id)?])?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MissionModel;

    struct TestDb(std::path::PathBuf);
    impl TestDb {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            Self(std::env::temp_dir().join(format!("natrix-test-{}-{stamp}-{}.sqlite3", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed))))
        }
    }
    impl Drop for TestDb {
        fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
    }

    #[test]
    fn reopens_order_and_ids_after_delete_and_undo() {
        let db = TestDb::new();
        {
            let mut model = MissionModel::open(&db.0).unwrap();
            model.execute_text("ADD GO_TO WP1").unwrap();
            model.execute_text("ADD WAIT 10").unwrap();
            model.execute_text("ADD RETURN_HOME").unwrap();
            model.execute_text("DELETE 2").unwrap();
            model.undo().unwrap().unwrap();
            model.execute_text("DELETE 3").unwrap();
        }
        let mut model = MissionModel::open(&db.0).unwrap();
        assert_eq!(model.list_text(), "#1  GO_TO WP1\n#2  WAIT 10");
        assert!(!model.can_undo());
        assert_eq!(model.execute_text("ADD WAIT 7").unwrap(), "Pievienots #4: WAIT 7");
    }

    #[test]
    fn persists_each_successful_macro_step_before_failure() {
        let db = TestDb::new();
        {
            let mut model = MissionModel::open(&db.0).unwrap();
            model.execute_text("ADD WAIT 1").unwrap();
            model.start_recording();
            model.execute_text("ADD WAIT 2").unwrap();
            model.execute_text("DELETE 1").unwrap();
            model.stop_recording();
            let report = model.play_macro().unwrap();
            assert_eq!(report.completed, 1);
            assert!(report.error.is_some());
        }
        let model = MissionModel::open(&db.0).unwrap();
        assert_eq!(model.list_text(), "#2  WAIT 2\n#3  WAIT 2");
        assert!(model.macro_steps().is_empty());
    }

    #[test]
    fn failed_database_write_leaves_memory_and_history_unchanged() {
        let db = TestDb::new();
        let mut model = MissionModel::open(&db.0).unwrap();
        model.execute_text("ADD WAIT 1").unwrap();
        let external = Connection::open(&db.0).unwrap();
        external.execute_batch("CREATE TRIGGER reject_insert BEFORE INSERT ON mission_entries BEGIN SELECT RAISE(ABORT, 'test failure'); END;").unwrap();
        assert!(model.execute_text("ADD WAIT 2").is_err());
        assert_eq!(model.list_text(), "#1  WAIT 1");
        assert_eq!(model.history_len(), 1);
        assert!(model.execute_text("ADD WAIT 3").is_err());
        drop(external);
        drop(model);
        let model = MissionModel::open(&db.0).unwrap();
        assert_eq!(model.list_text(), "#1  WAIT 1");
    }
}
