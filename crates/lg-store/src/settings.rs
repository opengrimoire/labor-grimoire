//! Choices of the user about the app itself.

use lg_core::design::{Design, Look, Paper};
use lg_core::language::Language;
use lg_core::reminder::Interval;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Store, StoreError};

/// The row with the server of a model. It is no [`Setting`], because the interface never writes it.
const SERVER: &str = "server";

/// Colors of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// The theme of the operating system.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Size of the main window, without the pixel density of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSize {
    /// Width of the content.
    pub width: u32,
    /// Height of the content.
    pub height: u32,
    /// The window fills the screen. The size is then the one that it goes back to.
    pub maximized: bool,
}

/// One choice, as it is stored and as the interface sends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "name", content = "value", rename_all = "snake_case")]
pub enum Setting {
    /// Colors of the interface.
    Theme(Theme),
    /// Language of the interface.
    Language(Language),
    /// The letters of the documents.
    Design(Design),
    /// The page of the documents. Without one, it is the usual one of the country of the person.
    Paper(Option<Paper>),
    /// Size of the main window.
    Window(WindowSize),
    /// How long the app waits after a sending before it reminds.
    Interval(Interval),
    /// The app offers help from a model.
    Help(bool),
}

/// All choices. A choice that was never made has no value, or its default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Settings {
    /// Colors of the interface.
    pub theme: Theme,
    /// Language of the interface. Without one, the app follows the system.
    pub language: Option<Language>,
    /// The letters of the documents.
    pub design: Design,
    /// The page of the documents, when the person chose one.
    pub paper: Option<Paper>,
    /// Size of the main window.
    pub window: Option<WindowSize>,
    /// How long the app waits after a sending before it reminds.
    pub interval: Interval,
    /// The app offers help from a model. It does not until the person wants it.
    pub help: bool,
}

impl Settings {
    /// How the documents look.
    #[must_use]
    pub const fn look(&self) -> Look {
        Look {
            design: self.design,
            paper: self.paper,
        }
    }

    fn apply(&mut self, setting: Setting) {
        match setting {
            Setting::Theme(theme) => self.theme = theme,
            Setting::Language(language) => self.language = Some(language),
            Setting::Design(design) => self.design = design,
            Setting::Paper(paper) => self.paper = paper,
            Setting::Window(size) => self.window = Some(size),
            Setting::Interval(interval) => self.interval = interval,
            Setting::Help(is_on) => self.help = is_on,
        }
    }
}

impl Store {
    /// Reads all settings. A setting that this version does not understand is left out.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn settings(&self) -> Result<Settings, StoreError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, value FROM settings")
            .fetch_all(&self.reader)
            .await?;
        let mut settings = Settings::default();
        for (name, value) in rows {
            let stored = serde_json::from_str::<Value>(&value)
                .and_then(|value| serde_json::from_value(json!({ "name": name, "value": value })));
            if let Ok(setting) = stored {
                settings.apply(setting);
            }
        }
        Ok(settings)
    }

    /// Stores one setting.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_setting(&self, setting: Setting) -> Result<(), StoreError> {
        let (name, value) = match setting {
            Setting::Theme(theme) => ("theme", json!(theme)),
            Setting::Language(language) => ("language", json!(language)),
            Setting::Design(design) => ("design", json!(design)),
            Setting::Paper(paper) => ("paper", json!(paper)),
            Setting::Window(size) => ("window", json!(size)),
            Setting::Interval(interval) => ("interval", json!(interval)),
            Setting::Help(is_on) => ("help", json!(is_on)),
        };
        self.put(name, &value).await
    }

    /// Reads the server of a model that the person chose, in the shape that the app gave to it. What this version does
    /// not understand is no choice.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn server<T: DeserializeOwned>(&self) -> Result<Option<T>, StoreError> {
        let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE name = ?1")
            .bind(SERVER)
            .fetch_optional(&self.reader)
            .await?;
        Ok(row.and_then(|(value,)| serde_json::from_str(&value).ok()))
    }

    /// Stores the server of a model, or forgets it. The key is never a part of it.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_server<T: Serialize>(&self, server: Option<&T>) -> Result<(), StoreError> {
        match server {
            Some(server) => self.put(SERVER, &json!(server)).await,
            None => {
                sqlx::query("DELETE FROM settings WHERE name = ?1")
                    .bind(SERVER)
                    .execute(&self.writer)
                    .await?;
                Ok(())
            }
        }
    }

    async fn put(&self, name: &str, value: &Value) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO settings (name, value) VALUES (?1, ?2) \
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        )
        .bind(name)
        .bind(value.to_string())
        .execute(&self.writer)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn settings_are_still_there_after_the_app_opens_again() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("labor.sqlite");
        let store = Store::open(&path).await.expect("a new database");
        assert_eq!(
            store.settings().await.expect("settings"),
            Settings::default()
        );
        store
            .save_setting(Setting::Design(Design::Mixed))
            .await
            .expect("a stored design");
        for theme in [Theme::Light, Theme::Dark] {
            store
                .save_setting(Setting::Theme(theme))
                .await
                .expect("a stored theme");
        }
        store
            .save_setting(Setting::Language(Language::Es))
            .await
            .expect("a stored language");
        store
            .save_setting(Setting::Interval(Interval::try_from(10).expect("days")))
            .await
            .expect("a stored interval");
        store
            .save_setting(Setting::Help(true))
            .await
            .expect("a stored switch");
        for paper in [Some(Paper::Letter), None, Some(Paper::A4)] {
            store
                .save_setting(Setting::Paper(paper))
                .await
                .expect("a stored paper");
        }
        store.close().await;

        let settings = Store::open(&path)
            .await
            .expect("the same database")
            .settings()
            .await
            .expect("settings");
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.language, Some(Language::Es));
        assert_eq!(settings.design, Design::Mixed);
        assert_eq!(settings.paper, Some(Paper::A4));
        assert_eq!(u8::from(settings.interval), 10);
        assert!(settings.help);
    }

    #[tokio::test]
    async fn a_setting_of_another_version_does_not_break_the_others() {
        let store = Store::temporary().await.expect("a database");
        sqlx::query("INSERT INTO settings (name, value) VALUES ('theme', '\"sepia\"'), ('language', '\"en\"')")
            .execute(&store.writer)
            .await
            .expect("two rows");
        let settings = store.settings().await.expect("settings");
        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.language, Some(Language::En));
    }

    #[tokio::test]
    async fn a_server_is_apart_from_the_settings() {
        let store = Store::temporary().await.expect("a store");
        let read = async |store: &Store| store.server::<Vec<String>>().await.expect("a row");
        assert_eq!(read(&store).await, None);
        let server = vec!["https://api.example.com/v1".to_owned()];
        store.save_server(Some(&server)).await.expect("a server");
        assert_eq!(read(&store).await, Some(server));
        assert_eq!(
            store.settings().await.expect("settings"),
            Settings::default()
        );
        let other = store.server::<u8>().await.expect("a row");
        assert_eq!(other, None);
        store.save_server::<u8>(None).await.expect("no server");
        assert_eq!(read(&store).await, None);
    }
}
