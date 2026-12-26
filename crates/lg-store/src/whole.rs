//! The whole database at once: one file with everything, the way back from such a file, and an empty start.

use std::path::{Path, PathBuf};

use sqlx::sqlite::SqliteConnection;
use sqlx::{AssertSqlSafe, Connection};

use crate::{MIGRATIONS, Store, StoreError, options};

/// All tables with data of the person but the settings. A table comes after the ones that it names.
const TABLES: [&str; 8] = [
    "dossier",
    "library",
    "jobs",
    "applications",
    "copies",
    "copy_files",
    "companies",
    "openings",
];

/// Settings that belong to one computer. The key of a model is there too, so a backup never changes its server.
const OF_THE_COMPUTER: &str = "('server', 'window')";

/// The shape of a database, without the notes that the migrations keep.
const SHAPE: &str = "SELECT type, name, tbl_name, sql FROM sqlite_schema \
     WHERE tbl_name <> '_sqlx_migrations' ORDER BY type, name";

/// The most letters in the name of a job. The app gives shorter ones.
const LONGEST_ID: usize = 40;

/// A backup that the app read from start to end, so it can take the place of the database.
#[derive(Debug)]
pub struct Whole {
    path: PathBuf,
    /// The name of the person. It is empty when the profile has none.
    pub name: String,
    /// How many jobs it has.
    pub jobs: usize,
}

impl Whole {
    /// Reads a backup and brings it to the shape of this version. The file changes, so it has to be one that only the
    /// app uses, and never the file of the person.
    ///
    /// # Errors
    ///
    /// Fails if the file is no backup, is damaged, has something that no version of the app writes, or belongs to a newer
    /// version.
    pub async fn read(path: &Path) -> Result<Self, StoreError> {
        let options = options().filename(path);
        let mut connection = SqliteConnection::connect_with(&options).await?;
        let checked = check(&mut connection).await;
        connection.close().await?;
        checked?;
        let store = Store::open(path).await?;
        let read = store.read_all().await;
        store.close().await;
        let (name, jobs) = read?;
        Ok(Self {
            path: path.to_owned(),
            name,
            jobs,
        })
    }
}

impl Store {
    /// Writes everything into one file, which must not exist or must be empty.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read or the file cannot be written.
    pub async fn save_whole(&self, path: &Path) -> Result<(), StoreError> {
        sqlx::query("VACUUM INTO ?1")
            .bind(text_of(path)?)
            .execute(&self.writer)
            .await?;
        Ok(())
    }

    /// Puts a backup in the place of everything but the settings of this computer. When something fails, all stays as it
    /// was. The caller has to wait for the end, because a stop in the middle leaves the connection with two databases.
    ///
    /// # Errors
    ///
    /// Fails if the backup cannot be read or the database cannot be written.
    pub async fn replace_all(&self, whole: &Whole) -> Result<(), StoreError> {
        let mut connection = self.writer.acquire().await?;
        sqlx::query("ATTACH ?1 AS whole")
            .bind(text_of(&whole.path)?)
            .execute(&mut *connection)
            .await?;
        let taken = take(&mut connection).await;
        let detached = sqlx::query("DETACH whole").execute(&mut *connection).await;
        taken?;
        detached?;
        Ok(())
    }

    /// Deletes everything, also the traces of old text in the files of the database. Returns whether no trace is left.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written. Everything is then as before. When only the cleaning fails, the data is
    /// gone and traces can stay.
    pub async fn clear(&self) -> Result<bool, StoreError> {
        let mut connection = self.writer.acquire().await?;
        let mut transaction = connection.begin().await?;
        empty(&mut transaction).await?;
        sqlx::query("DELETE FROM settings")
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        let vacuum = sqlx::query("VACUUM").execute(&mut *connection).await;
        // A reader in the middle of its work is no error for SQLite. Only the first number tells it.
        let checkpoint: Result<(i64, i64, i64), _> =
            sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)")
                .fetch_one(&mut *connection)
                .await;
        Ok(vacuum.is_ok() && checkpoint.is_ok_and(|(busy, _, _)| busy == 0))
    }

    /// Reads each row as the app does, so that a file with something else is found before it replaces anything. Gives the
    /// name of the person and the number of jobs.
    async fn read_all(&self) -> Result<(String, usize), StoreError> {
        let expected = Self::temporary().await?;
        if self.shape().await? != expected.shape().await? {
            return Err(StoreError::Damaged("another shape".to_owned()));
        }
        let alone: Option<String> =
            sqlx::query_scalar("SELECT \"table\" FROM pragma_foreign_key_check LIMIT 1")
                .fetch_optional(&self.reader)
                .await?;
        if let Some(table) = alone {
            return Err(StoreError::Damaged(format!("a row of {table} is alone")));
        }
        let dossier = self.dossier().await?;
        self.library().await?;
        self.followed().await?;
        self.settings().await?;
        let jobs: Vec<String> = sqlx::query_scalar("SELECT id FROM jobs")
            .fetch_all(&self.reader)
            .await?;
        for id in &jobs {
            // The name of a job is also the name of its folder.
            let is_name = (1..=LONGEST_ID).contains(&id.len())
                && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
            if !is_name || self.job(id).await?.is_none() {
                return Err(StoreError::Damaged("a job is not whole".to_owned()));
            }
        }
        self.jobs().await?;
        let copies: Vec<String> = sqlx::query_scalar("SELECT id FROM copies")
            .fetch_all(&self.reader)
            .await?;
        for copy in &copies {
            self.copy(copy).await?;
        }
        Ok((dossier.profile.person.name, jobs.len()))
    }

    async fn shape(&self) -> Result<Vec<(String, String, String, Option<String>)>, StoreError> {
        Ok(sqlx::query_as(SHAPE).fetch_all(&self.reader).await?)
    }
}

/// Refuses a file before its own statements can run: one that is damaged, that the app did not write, or that has a
/// trigger or a view. The app has none.
async fn check(connection: &mut SqliteConnection) -> Result<(), StoreError> {
    let has_versions: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema \
         WHERE type = 'table' AND name = '_sqlx_migrations' AND sql LIKE 'CREATE TABLE %')",
    )
    .fetch_one(&mut *connection)
    .await?;
    if !has_versions {
        return Err(StoreError::Damaged("not a file of the app".to_owned()));
    }
    // A newer version can have things that this one does not know, so this comes first.
    let version: Option<i64> = sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations")
        .fetch_one(&mut *connection)
        .await?;
    if version > MIGRATIONS.iter().map(|one| one.version).max() {
        return Err(StoreError::Newer);
    }
    let has_more: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema \
         WHERE type NOT IN ('table', 'index') OR (type = 'table' AND sql NOT LIKE 'CREATE TABLE %'))",
    )
    .fetch_one(&mut *connection)
    .await?;
    if has_more {
        return Err(StoreError::Damaged("more than tables".to_owned()));
    }
    let state: String = sqlx::query_scalar("PRAGMA integrity_check(1)")
        .fetch_one(&mut *connection)
        .await?;
    if state != "ok" {
        return Err(StoreError::Damaged(state));
    }
    Ok(())
}

async fn take(connection: &mut SqliteConnection) -> Result<(), StoreError> {
    let mut transaction = connection.begin().await?;
    empty(&mut transaction).await?;
    // Both databases have the same shape, so the columns have the same order.
    for table in TABLES {
        let copy = format!("INSERT INTO main.{table} SELECT * FROM whole.{table}");
        sqlx::query(AssertSqlSafe(copy))
            .execute(&mut *transaction)
            .await?;
    }
    for statement in [
        // The backup has no files of the documents. An application that had them waits until the app makes them again.
        "UPDATE main.applications SET files = NULL".to_owned(),
        "UPDATE main.applications SET life = json_set(life, '$.stage', json('{\"stage\":\"preparing\"}')) \
         WHERE life ->> '$.stage.stage' = 'prepared' AND life ->> '$.stage.failed' IS NULL \
         AND life ->> '$.closed' IS NULL"
            .to_owned(),
        format!("DELETE FROM main.settings WHERE name NOT IN {OF_THE_COMPUTER}"),
        format!(
            "INSERT INTO main.settings SELECT * FROM whole.settings WHERE name NOT IN {OF_THE_COMPUTER}"
        ),
    ] {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// Empties all tables but the settings.
async fn empty(connection: &mut SqliteConnection) -> Result<(), StoreError> {
    for table in TABLES.iter().rev() {
        sqlx::query(AssertSqlSafe(format!("DELETE FROM main.{table}")))
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

/// SQLite takes the name of a file as text.
fn text_of(path: &Path) -> Result<&str, StoreError> {
    path.to_str().ok_or_else(|| {
        StoreError::Database(sqlx::Error::Configuration(
            "the name of the folder is not text".into(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use jiff::Timestamp;
    use jiff::civil::date;
    use lg_core::change::Change;
    use lg_core::dossier::{Detail, Dossier};
    use lg_core::journal::Journal;
    use lg_core::letter::Letter;
    use lg_core::life::{Event, Failed, Life, Sending};
    use lg_core::reminder::Reminder;
    use lg_forms::form::Form;
    use lg_jobs::job::Job;
    use tempfile::TempDir;

    use super::*;
    use crate::{
        CopiedFile, Copy, Files, SavedJob, Sent, Setting, Settings, Theme, WindowSize, Write,
    };

    /// A word that is nowhere but in the invented data.
    const CANARY: &str = "Quetzalcanario";

    fn named(name: &str) -> Dossier {
        Dossier::default()
            .changed(&[Change::WriteDetail {
                detail: Detail::Name,
                text: name.to_owned(),
            }])
            .expect("a name")
    }

    fn saved(id: &str, posting: &str) -> SavedJob {
        SavedJob {
            id: id.to_owned(),
            added: Timestamp::from_millisecond(1).expect("a time"),
            opening: posting.into(),
            posting: posting.into(),
            job: Job::read(posting, date(2026, 3, 10)),
            life: Life::default(),
            reminder: Reminder::default(),
            journal: Journal::default(),
            files: Some(Files {
                source: "a1".to_owned(),
                names: vec![format!("{CANARY} CV.pdf")],
                letter: None,
            }),
            form: Form::default(),
            letter: Letter::default(),
        }
    }

    /// A database with a row in each place that has text of the person.
    async fn full(folder: &TempDir, name: &str) -> Store {
        let store = Store::open(&folder.path().join("labor.sqlite")).await;
        let store = store.expect("a database");
        let saved = saved("j1", &format!("Cocinera en {CANARY}\nPuebla"));
        let copy = Copy {
            id: "c1".to_owned(),
            content: Sent {
                about: saved.job.about.clone(),
                posting: saved.posting.to_string(),
                letter: None,
                answers: Vec::new(),
                has_old_files: false,
            },
            files: vec![CopiedFile {
                name: "CV.pdf".to_owned(),
                bytes: CANARY.as_bytes().to_vec(),
            }],
        };
        let life = Life::default()
            .next(Event::Send(Sending {
                on: date(2026, 3, 10),
                copy: "c1".to_owned(),
            }))
            .expect("a sending");
        store
            .write(&[
                Write::Dossier(&named(name)),
                Write::Job(&saved),
                Write::Files(&saved.id, saved.files.as_ref().expect("files")),
                Write::Copy(&copy),
                Write::Life(&saved.id, &life),
            ])
            .await
            .expect("a save");
        store
    }

    /// Everything that the database has, as text.
    async fn content(store: &Store) -> String {
        let mut all = String::new();
        for table in TABLES.iter().chain(&["settings"]) {
            let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info(?1)")
                .bind(table)
                .fetch_all(&store.writer)
                .await
                .expect("the columns");
            let quoted: Vec<String> = columns
                .iter()
                .map(|name| format!("quote({name})"))
                .collect();
            let rows: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
                "SELECT concat_ws(' ', {}) FROM {table}",
                quoted.join(", ")
            )))
            .fetch_all(&store.writer)
            .await
            .expect("the rows");
            all.push_str(&format!("{table}\n{}\n", rows.join("\n")));
        }
        all
    }

    /// Whether a file of a folder has a word. Windows lets nobody read the index of an open log, and it has only numbers
    /// of pages.
    fn has(folder: &Path, word: &str) -> bool {
        fs::read_dir(folder).expect("a folder").any(|entry| {
            let path = entry.expect("an entry").path();
            if path.to_string_lossy().ends_with("-shm") {
                return false;
            }
            let bytes = fs::read(path).expect("a file");
            bytes
                .windows(word.len())
                .any(|part| part == word.as_bytes())
        })
    }

    #[tokio::test]
    async fn the_lists_of_tables_have_every_table() {
        let store = Store::temporary().await.expect("a database");
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND name <> '_sqlx_migrations' ORDER BY name",
        )
        .fetch_all(&store.writer)
        .await
        .expect("the tables");
        let mut known: Vec<&str> = TABLES.iter().copied().chain(["settings"]).collect();
        known.sort_unstable();
        assert_eq!(tables, known);
    }

    #[tokio::test]
    async fn an_application_that_had_files_is_prepared_again_after_a_restore() {
        let (one, other) = (tempfile::tempdir(), tempfile::tempdir());
        let (one, other) = (one.expect("a folder"), other.expect("another folder"));
        let old = Store::open(&one.path().join("labor.sqlite")).await;
        let old = old.expect("a database");
        let next = |life: &Life, event| life.next(event).expect("a step");
        let preparing = next(&Life::default(), Event::Prepare);
        let ready = next(&preparing, Event::Finish(None));
        let failed = next(&preparing, Event::Finish(Some(Failed::File)));
        for (id, life) in [("a", &Life::default()), ("b", &ready), ("c", &failed)] {
            let mut job = saved(id, "Mesero\nPuebla");
            job.life = life.clone();
            old.write(&[Write::Job(&job)]).await.expect("a save");
        }
        let path = one.path().join("copy.sqlite");
        old.save_whole(&path).await.expect("a backup");

        let new = Store::open(&other.path().join("labor.sqlite")).await;
        let new = new.expect("another database");
        let whole = Whole::read(&path).await.expect("a whole backup");
        new.replace_all(&whole).await.expect("a restore");
        for (id, life) in [("a", &Life::default()), ("b", &preparing), ("c", &failed)] {
            let job = new.job(id).await.expect("a read").expect("a job");
            assert_eq!((&job.life, job.files.is_none()), (life, true), "{id}");
        }
        let waiting = new.jobs_to_prepare().await.expect("a read");
        assert_eq!(waiting.len(), 1);
    }

    #[tokio::test]
    async fn a_backup_takes_the_place_of_everything_but_what_belongs_to_the_computer() {
        let (one, other, copies) = (
            tempfile::tempdir(),
            tempfile::tempdir(),
            tempfile::tempdir(),
        );
        let (one, other, copies) = (one.expect("a"), other.expect("b"), copies.expect("c"));
        let old = full(&one, "Lucía Ferrer").await;
        old.save_setting(Setting::Theme(Theme::Dark))
            .await
            .expect("a theme");
        old.save_server(Some(&"old server"))
            .await
            .expect("a server");
        let path = copies.path().join("copy.sqlite");
        old.save_whole(&path).await.expect("a backup");

        let new = Store::open(&other.path().join("labor.sqlite")).await;
        let new = new.expect("another database");
        let size = WindowSize {
            width: 900,
            height: 700,
            maximized: false,
        };
        new.write(&[
            Write::Dossier(&named("Otra Persona")),
            Write::Job(&saved("j9", "Mesero\nPuebla")),
        ])
        .await
        .expect("a save");
        new.save_setting(Setting::Window(size))
            .await
            .expect("a size");
        new.save_server(Some(&"new server"))
            .await
            .expect("a server");

        let whole = Whole::read(&path).await.expect("a whole backup");
        assert_eq!((whole.name.as_str(), whole.jobs), ("Lucía Ferrer", 1));
        new.replace_all(&whole).await.expect("a restore");
        assert_eq!(
            new.dossier().await.expect("a profile"),
            named("Lucía Ferrer")
        );
        let settings = new.settings().await.expect("settings");
        assert_eq!((settings.theme, settings.window), (Theme::Dark, Some(size)));
        assert_eq!(
            new.server::<String>().await.expect("a server").as_deref(),
            Some("new server")
        );
        assert!(new.job("j9").await.expect("a read").is_none());
        let job = new.job("j1").await.expect("a read").expect("the job");
        assert_eq!(job.files, None, "the app makes the files again");
        assert_eq!(
            new.copy("c1").await.expect("a read"),
            old.copy("c1").await.expect("a read")
        );
        // The connection works as before, also a second time.
        new.replace_all(&whole).await.expect("the same again");
        new.write(&[Write::NoJob(&"j1".to_owned())])
            .await
            .expect("a removal");
    }

    #[tokio::test]
    async fn an_app_without_a_file_can_save_and_restore_too() {
        let folder = tempfile::tempdir().expect("a folder");
        let old = full(&folder, "Lucía Ferrer").await;
        let first = folder.path().join("first.sqlite");
        old.save_whole(&first).await.expect("a backup");
        let whole = Whole::read(&first).await.expect("a whole backup");

        let store = Store::temporary().await.expect("a database");
        store.replace_all(&whole).await.expect("a restored backup");
        let second = folder.path().join("second.sqlite");
        store.save_whole(&second).await.expect("a second backup");
        let again = Whole::read(&second).await.expect("a whole backup");
        assert_eq!((again.name, again.jobs), (whole.name, whole.jobs));
    }

    #[tokio::test]
    async fn a_file_that_is_no_good_backup_changes_nothing() {
        let (folder, copies) = (tempfile::tempdir(), tempfile::tempdir());
        let (folder, copies) = (folder.expect("a"), copies.expect("b"));
        let store = full(&folder, "Lucía Ferrer").await;
        let good = copies.path().join("good.sqlite");
        store.save_whole(&good).await.expect("a backup");
        let bytes = fs::read(&good).expect("the backup");

        let damaged = |name: &str, bytes: &[u8]| {
            let path = copies.path().join(name);
            fs::write(&path, bytes).expect("a file");
            path
        };
        let mut holes = bytes.clone();
        for byte in &mut holes[8_192..12_288] {
            *byte = 0xff;
        }
        for (name, bytes) in [
            ("empty", &[][..]),
            ("text", b"This is only a text, and a long one."),
            ("cut", &bytes[..bytes.len() / 2]),
            ("holes", &holes),
        ] {
            let read = Whole::read(&damaged(name, bytes)).await;
            assert!(
                matches!(read, Err(StoreError::Damaged(_))),
                "{name}: {read:?}"
            );
        }

        for (number, (statement, is_newer)) in [
            ("UPDATE _sqlx_migrations SET version = 9999 WHERE version = 1", true),
            ("CREATE TRIGGER t AFTER INSERT ON jobs BEGIN DELETE FROM dossier; END", false),
            ("CREATE VIEW v AS SELECT 1", false),
            ("CREATE TABLE more (a TEXT) STRICT", false),
            ("CREATE INDEX i ON jobs (added)", false),
            ("ALTER TABLE jobs ADD COLUMN more TEXT", false),
            ("UPDATE jobs SET about = '{}'", false),
            ("UPDATE dossier SET value = '3'", false),
            ("UPDATE copies SET content = '1'", false),
            ("INSERT INTO copy_files SELECT 'c9', name, bytes FROM copy_files", false),
            ("INSERT INTO jobs SELECT '../x', added, opening, about, requirements, posting, plan FROM jobs", false),
        ]
        .into_iter()
        .enumerate()
        {
            let path = damaged(&format!("changed {number}"), &bytes);
            let options = options().filename(&path).foreign_keys(false);
            let mut connection = SqliteConnection::connect_with(&options).await.expect("a file");
            sqlx::query(statement).execute(&mut connection).await.expect(statement);
            connection.close().await.expect("an end");
            match Whole::read(&path).await {
                Err(StoreError::Newer) if is_newer => {}
                Err(StoreError::Damaged(_)) if !is_newer => {}
                read => panic!("{statement}: {read:?}"),
            }
        }

        // One that breaks between the reading and the restore.
        let whole = Whole::read(&good).await.expect("a whole backup");
        let before = content(&store).await;
        let options = options().filename(&good);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .expect("a file");
        sqlx::query("DROP TABLE openings")
            .execute(&mut connection)
            .await
            .expect("a removal");
        connection.close().await.expect("an end");
        assert!(store.replace_all(&whole).await.is_err());
        assert_eq!(content(&store).await, before);
        store
            .write(&[Write::Dossier(&named("Otra"))])
            .await
            .expect("a later save");
    }

    #[tokio::test]
    async fn nothing_of_the_person_stays_in_the_files_after_everything_is_deleted() {
        let folder = tempfile::tempdir().expect("a folder");
        let store = full(&folder, CANARY).await;
        store
            .save_setting(Setting::Theme(Theme::Dark))
            .await
            .expect("a theme");
        assert!(has(folder.path(), CANARY));
        assert!(store.clear().await.expect("an empty database"));
        assert!(!has(folder.path(), CANARY));
        assert_eq!(
            store.settings().await.expect("settings"),
            Settings::default()
        );
        assert_eq!(
            store.dossier().await.expect("a profile"),
            Dossier::default()
        );
        assert!(store.jobs().await.expect("no jobs").is_empty());
        store
            .write(&[Write::Dossier(&named("Ana"))])
            .await
            .expect("a new start");
        store.close().await;
        assert!(!has(folder.path(), CANARY));
    }
}
