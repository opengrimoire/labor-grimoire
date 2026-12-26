//! The database of Labor Grimoire. It is one SQLite file on the device of the user.

mod company;
mod copy;
mod dossier;
mod error;
mod job;
mod library;
mod settings;
mod whole;
mod write;

use std::path::Path;

use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};

pub use copy::{CopiedFile, Copy, Sent, SentAnswer};
pub use error::StoreError;
pub use job::{Files, LetterFiles, ListedJob, PreparedJob, SavedJob};
pub use settings::{Setting, Settings, Theme, WindowSize};
pub use whole::Whole;
pub use write::Write;

/// Every change of the shape of the database, in order. A published file never changes.
static MIGRATIONS: Migrator = sqlx::migrate!();

/// Connections that only read, so that the interface can read while something is written.
const READERS: u32 = 3;

/// The open database. SQLite has one writer, so all writes wait for the same connection.
#[derive(Clone, Debug)]
pub struct Store {
    writer: SqlitePool,
    reader: SqlitePool,
}

impl Store {
    /// Opens the database, and creates or updates it when needed.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be opened, is damaged, or belongs to a newer version of the app. The file then stays
    /// as it was.
    pub async fn open(path: &Path) -> Result<Self, StoreError> {
        let options = options()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);
        let writer = one_connection().connect_with(options.clone()).await?;
        MIGRATIONS.run(&writer).await?;
        let reader = SqlitePoolOptions::new()
            .max_connections(READERS)
            .connect_with(options.pragma("query_only", "ON"))
            .await?;
        Ok(Self { writer, reader })
    }

    /// Opens a database in memory, which ends with the app.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory.
    pub async fn temporary() -> Result<Self, StoreError> {
        // Each connection would have its own database, so one does all the work.
        let writer = one_connection()
            // With the flag of SQLite for this, a backup would also go to the memory, and not to its file.
            .connect_with(options().filename(":memory:"))
            .await?;
        MIGRATIONS.run(&writer).await?;
        Ok(Self {
            reader: writer.clone(),
            writer,
        })
    }

    /// Finishes all writes and closes the file.
    pub async fn close(&self) {
        self.reader.close().await;
        self.writer.close().await;
    }
}

/// A pool with one connection that never closes by itself.
fn one_connection() -> SqlitePoolOptions {
    SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
}

fn options() -> SqliteConnectOptions {
    // Text that the person deletes is overwritten in the file, and not only marked as free. A backup is a file from
    // outside, so what its tables say cannot start functions of SQLite.
    SqliteConnectOptions::new()
        .foreign_keys(true)
        .pragma("secure_delete", "ON")
        .pragma("trusted_schema", "OFF")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;
    use std::{env, fs};

    use lg_core::change::Change;
    use lg_core::dossier::{Detail, Dossier};
    use lg_core::life::Life;
    use lg_forms::answer::Library;
    use lg_forms::form::Form;

    use super::*;

    /// Tells a copy of the test program which database it has to leave in the middle of a write.
    const CRASHES: &str = "LG_TEST_CRASHES";

    struct Folder {
        _folder: tempfile::TempDir,
        path: PathBuf,
    }

    fn folder() -> Folder {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("labor.sqlite");
        Folder {
            _folder: folder,
            path,
        }
    }

    fn named(name: &str) -> Dossier {
        Dossier::default()
            .changed(&[Change::WriteDetail {
                detail: Detail::Name,
                text: name.to_owned(),
            }])
            .expect("a name")
    }

    async fn check(store: &Store) -> String {
        sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&store.reader)
            .await
            .expect("a check")
    }

    /// Writes more than the memory of the connection holds, so a part is already in the files, and ends at once.
    async fn crash(path: &Path) -> ! {
        let store = Store::open(path).await.expect("the database");
        sqlx::query("PRAGMA cache_size = 1")
            .execute(&store.writer)
            .await
            .expect("a small memory");
        let mut write = store
            .writer
            .begin_with("BEGIN IMMEDIATE")
            .await
            .expect("a transaction");
        sqlx::query("UPDATE dossier SET value = '{}'")
            .execute(&mut *write)
            .await
            .expect("a change");
        for number in 0..200 {
            sqlx::query("INSERT INTO settings (name, value) VALUES (?1, json_quote(?2))")
                .bind(format!("setting {number}"))
                .bind("a".repeat(10_000))
                .execute(&mut *write)
                .await
                .expect("a row");
        }
        std::process::abort();
    }

    #[tokio::test]
    async fn a_crash_in_the_middle_of_a_write_keeps_the_last_state() {
        if let Some(path) = env::var_os(CRASHES) {
            crash(Path::new(&path)).await;
        }
        let place = folder();
        let store = Store::open(&place.path).await.expect("a new database");
        store
            .write(&[Write::Dossier(&named("Lucía"))])
            .await
            .expect("a save");
        store.close().await;

        let status = Command::new(env::current_exe().expect("this program"))
            .args([
                "--exact",
                "tests::a_crash_in_the_middle_of_a_write_keeps_the_last_state",
            ])
            .env(CRASHES, &place.path)
            .output()
            .expect("a copy of this program")
            .status;
        assert!(!status.success());
        let log = fs::metadata(place.path.with_extension("sqlite-wal")).expect("the log");
        assert!(log.len() > 100_000, "the crash left half a write");

        let store = Store::open(&place.path).await.expect("the same database");
        assert_eq!(store.dossier().await.expect("a dossier"), named("Lucía"));
        assert_eq!(
            store.settings().await.expect("settings"),
            Settings::default()
        );
        assert_eq!(check(&store).await, "ok");
    }

    #[tokio::test]
    async fn a_database_of_a_newer_version_is_refused_and_not_touched() {
        let place = folder();
        let store = Store::open(&place.path).await.expect("a new database");
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
             VALUES (9999, 'later', TRUE, x'00', 0)",
        )
        .execute(&store.writer)
        .await
        .expect("a migration of the future");
        store.close().await;
        let before = fs::read(&place.path).expect("the file");

        let error = Store::open(&place.path).await.expect_err("a refusal");
        assert!(matches!(error, StoreError::Newer), "{error}");
        assert!(before == fs::read(&place.path).expect("the file"));
    }

    #[tokio::test]
    async fn a_database_from_before_the_jobs_gets_their_table_and_keeps_its_profile() {
        let place = folder();
        let store = Store::open(&place.path).await.expect("a new database");
        store
            .write(&[Write::Dossier(&named("Lucía"))])
            .await
            .expect("a save");
        for old in [
            "DROP TABLE openings",
            "DROP TABLE companies",
            "DROP TABLE library",
            "DROP TABLE applications",
            "DROP TABLE copy_files",
            "DROP TABLE copies",
            "DROP TABLE jobs",
            "DELETE FROM _sqlx_migrations WHERE version > 2",
        ] {
            sqlx::query(old)
                .execute(&store.writer)
                .await
                .expect("an older database");
        }
        store.close().await;

        let store = Store::open(&place.path).await.expect("the same database");
        assert_eq!(store.dossier().await.expect("a dossier"), named("Lucía"));
        assert!(store.jobs().await.expect("the jobs").is_empty());
    }

    #[tokio::test]
    async fn a_job_from_before_the_plan_of_its_cv_stays_and_gets_an_empty_one() {
        let place = folder();
        let store = Store::open(&place.path).await.expect("a new database");
        for old in [
            "DROP TABLE openings",
            "DROP TABLE companies",
            "DROP TABLE library",
            "DROP TABLE applications",
            "DROP TABLE copy_files",
            "DROP TABLE copies",
            "ALTER TABLE jobs DROP COLUMN plan",
            "DELETE FROM _sqlx_migrations WHERE version > 3",
            "INSERT INTO jobs (id, added, opening, about, requirements, posting) VALUES ('j1', 1, 'Cook', \
             '{\"title\":\"Cook\",\"company\":\"\",\"place\":\"\",\"salary\":\"\",\"contract\":\"\",\"posted\":null,\
             \"language\":\"en\"}', '[]', 'Cook wanted')",
        ] {
            sqlx::query(old)
                .execute(&store.writer)
                .await
                .expect("an older database");
        }
        store.close().await;

        let store = Store::open(&place.path).await.expect("the same database");
        let saved = store.job("j1").await.expect("a read").expect("the job");
        assert_eq!(saved.job.about.title, "Cook");
        assert_eq!(saved.job.plan, lg_jobs::plan::Plan::default());
        assert_eq!(saved.life, Life::default());
        assert_eq!(saved.files, None);
        assert_eq!(store.jobs().await.expect("the jobs").len(), 1);
    }

    #[tokio::test]
    async fn an_application_from_before_the_answers_keeps_everything() {
        let place = folder();
        let store = Store::open(&place.path).await.expect("a new database");
        for old in [
            "DROP TABLE openings",
            "DROP TABLE companies",
            "DROP TABLE library",
            "ALTER TABLE applications DROP COLUMN form",
            "ALTER TABLE applications DROP COLUMN letter",
            "ALTER TABLE applications DROP COLUMN reminder",
            "ALTER TABLE applications DROP COLUMN journal",
            "DELETE FROM _sqlx_migrations WHERE version > 5",
            "INSERT INTO jobs (id, added, opening, about, requirements, posting) VALUES ('j1', 1, 'Cook', \
             '{\"title\":\"Cook\",\"company\":\"\",\"place\":\"\",\"salary\":\"\",\"contract\":\"\",\"posted\":null,\
             \"language\":\"en\"}', '[]', 'Cook wanted')",
            "INSERT INTO copies (id, content) VALUES ('c1', '{\"about\":{\"title\":\"Cook\",\"company\":\"\",\"place\":\"\",\
             \"salary\":\"\",\"contract\":\"\",\"posted\":null,\"language\":\"en\"},\"posting\":\"Cook wanted\"}')",
            "INSERT INTO copy_files (copy, name, bytes) VALUES ('c1', 'CV.pdf', x'00ff')",
            "INSERT INTO applications (job, life, files) VALUES ('j1', \
             '{\"stage\":{\"stage\":\"sent\",\"on\":\"2026-03-10\",\"copy\":\"c1\"}}', NULL)",
        ] {
            sqlx::query(old)
                .execute(&store.writer)
                .await
                .expect("an older database");
        }
        store.close().await;

        let store = Store::open(&place.path).await.expect("the same database");
        let saved = store.job("j1").await.expect("a read").expect("the job");
        assert_eq!(saved.form, Form::default());
        assert_eq!(saved.letter, lg_core::letter::Letter::default());
        assert_eq!(saved.reminder, lg_core::reminder::Reminder::default());
        assert_eq!(saved.journal, lg_core::journal::Journal::default());
        assert_eq!(saved.life.sending().expect("it was sent").copy, "c1");
        let copy = store.copy("c1").await.expect("a read").expect("the copy");
        assert_eq!(copy.content.posting, "Cook wanted");
        assert!(copy.content.answers.is_empty());
        assert_eq!(copy.content.letter, None);
        assert_eq!(copy.files[0].bytes, [0, 255]);
        assert_eq!(
            store.library().await.expect("a library"),
            Library::default()
        );
    }

    #[tokio::test]
    async fn a_file_that_is_not_a_database_is_refused_and_not_touched() {
        let place = folder();
        let text = "This is not a database. ".repeat(500);
        fs::write(&place.path, &text).expect("a file");
        let error = Store::open(&place.path).await.expect_err("a refusal");
        assert!(matches!(error, StoreError::Damaged(_)), "{error}");
        assert_eq!(fs::read_to_string(&place.path).expect("the file"), text);
    }

    #[tokio::test]
    async fn a_full_disk_keeps_the_last_state_and_says_so() {
        let place = folder();
        let store = Store::open(&place.path).await.expect("a new database");
        store
            .write(&[Write::Dossier(&named("Lucía"))])
            .await
            .expect("a save");
        sqlx::query("PRAGMA max_page_count = 1")
            .execute(&store.writer)
            .await
            .expect("a limit");
        let long = named(&"a".repeat(4_000));
        let mut large = long.clone();
        large.profile.person.links = vec![
            lg_core::profile::Link {
                label: "a".repeat(4_000),
                url: "https://example.com".to_owned(),
            };
            30
        ];
        let error = store
            .write(&[Write::Dossier(&large)])
            .await
            .expect_err("no space");
        assert!(matches!(error, StoreError::Full), "{error}");
        assert_eq!(store.dossier().await.expect("a dossier"), named("Lucía"));
        assert_eq!(check(&store).await, "ok");
    }

    #[tokio::test]
    async fn a_connection_that_reads_cannot_write() {
        let place = folder();
        let store = Store::open(&place.path).await.expect("a new database");
        let write = sqlx::query("DELETE FROM settings").execute(&store.reader);
        assert!(write.await.is_err());
    }
}
