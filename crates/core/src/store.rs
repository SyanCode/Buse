//! Everything Buse remembers, in one SQLite file.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use serde::de::DeserializeOwned;

const JOURNAL_LINES: u32 = 500;

pub struct Store(Mutex<Connection>);

#[derive(Clone, Copy)]
pub enum Table {
    Spools,
    Prints,
}

impl Table {
    fn name(self) -> &'static str {
        match self {
            Self::Spools => "spools",
            Self::Prints => "prints",
        }
    }
}

/// One call received from the browser or from an assistant.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Call {
    pub at: i64,
    pub source: String,
    pub tool: String,
    pub result: String,
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let connection = Connection::open(path)?;
        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS facts (name TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS spools (id INTEGER PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS prints (id INTEGER PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS calls (id INTEGER PRIMARY KEY, at INTEGER NOT NULL,
                 source TEXT NOT NULL, tool TEXT NOT NULL, result TEXT NOT NULL);",
        )?;
        Ok(Self(Mutex::new(connection)))
    }

    pub fn fact<T: DeserializeOwned>(&self, name: &str) -> rusqlite::Result<Option<T>> {
        let connection = self.0.lock().unwrap();
        let value: Option<String> = connection
            .query_row("SELECT value FROM facts WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .optional()?;
        // A value written by another version and no longer understood counts as absent.
        Ok(value.and_then(|value| serde_json::from_str(&value).ok()))
    }

    pub fn set_fact(&self, name: &str, value: &impl Serialize) -> rusqlite::Result<()> {
        let value = serde_json::to_string(value).expect("plain data can be written");
        self.0.lock().unwrap().execute(
            "INSERT INTO facts VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET value = ?2",
            params![name, value],
        )?;
        Ok(())
    }

    /// Every record with its number, oldest first.
    pub fn all<T: DeserializeOwned>(&self, table: Table) -> rusqlite::Result<Vec<(i64, T)>> {
        let connection = self.0.lock().unwrap();
        let sql = format!("SELECT id, value FROM {} ORDER BY id", table.name());
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))?;
        let mut records = Vec::new();
        for row in rows {
            let (id, value) = row?;
            if let Ok(value) = serde_json::from_str(&value) {
                records.push((id, value));
            }
        }
        Ok(records)
    }

    /// Adds a record, or replaces the one with this number. Returns its number.
    pub fn put(
        &self,
        table: Table,
        id: Option<i64>,
        value: &impl Serialize,
    ) -> rusqlite::Result<i64> {
        let value = serde_json::to_string(value).expect("plain data can be written");
        let connection = self.0.lock().unwrap();
        let sql = format!(
            "INSERT INTO {} VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET value = ?2",
            table.name()
        );
        connection.execute(&sql, params![id, value])?;
        Ok(id.unwrap_or_else(|| connection.last_insert_rowid()))
    }

    pub fn remove(&self, table: Table, id: i64) -> rusqlite::Result<()> {
        let sql = format!("DELETE FROM {} WHERE id = ?1", table.name());
        self.0.lock().unwrap().execute(&sql, [id])?;
        Ok(())
    }

    pub fn log(&self, call: &Call) -> rusqlite::Result<()> {
        let connection = self.0.lock().unwrap();
        connection.execute(
            "INSERT INTO calls (at, source, tool, result) VALUES (?1, ?2, ?3, ?4)",
            params![call.at, call.source, call.tool, call.result],
        )?;
        connection.execute(
            "DELETE FROM calls WHERE id <= (SELECT MAX(id) FROM calls) - ?1",
            [JOURNAL_LINES],
        )?;
        Ok(())
    }

    /// The latest calls, newest first.
    pub fn calls(&self) -> rusqlite::Result<Vec<Call>> {
        let connection = self.0.lock().unwrap();
        let mut statement =
            connection.prepare("SELECT at, source, tool, result FROM calls ORDER BY id DESC")?;
        let rows = statement.query_map([], |row| {
            Ok(Call {
                at: row.get(0)?,
                source: row.get(1)?,
                tool: row.get(2)?,
                result: row.get(3)?,
            })
        })?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_survive_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("buse.db");
        let store = Store::open(&path).unwrap();
        let first = store.put(Table::Spools, None, &"petg").unwrap();
        let second = store.put(Table::Spools, None, &"pla").unwrap();
        store.put(Table::Spools, Some(first), &"petg hf").unwrap();
        store.remove(Table::Spools, second).unwrap();
        store.set_fact("mounted", &first).unwrap();
        drop(store);

        let store = Store::open(&path).unwrap();
        let spools: Vec<(i64, String)> = store.all(Table::Spools).unwrap();
        assert_eq!(spools, [(first, "petg hf".to_owned())]);
        assert_eq!(store.fact("mounted").unwrap(), Some(first));
        assert_eq!(store.fact::<Vec<u8>>("mounted").unwrap(), None);
    }

    #[test]
    fn the_journal_keeps_the_latest_calls() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(&folder.path().join("buse.db")).unwrap();
        for at in 0..600 {
            let call = Call {
                at,
                source: "claude".into(),
                tool: "printer_status".into(),
                result: "ok".into(),
            };
            store.log(&call).unwrap();
        }
        let calls = store.calls().unwrap();
        assert_eq!(calls.len(), 500);
        assert_eq!(calls[0].at, 599);
    }
}
