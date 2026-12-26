//! Puts the browser extension on this computer. The app writes its folder and names the program that connects both to each
//! browser that the person has. The person loads the folder once, because no program can do that for them.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use jiff::civil::Date;
use lg_host::{EXTENSION, browser_folder, clear_browser_folder};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};

use crate::cv::spawn;
use crate::folder::create_private;
use crate::open::Target;
use crate::prepare::Finished;
use crate::{App, AppError};

/// The folder that the person loads, in the folder of the data. It has its own parent, so nobody sees the other files of
/// the app when they look for it.
const FOLDER: [&str; 2] = ["extension", "labor-grimoire"];
/// The file that makes a folder an extension.
const MANIFEST: &str = "manifest.json";
/// When the extension of each browser said something for the last time, in the part of the data for the browser.
const SEEN: &str = "seen.json";
/// The program that a browser starts. Its name on this computer has a digest before it.
const PROGRAM: &str = if cfg!(windows) {
    "labor-host.exe"
} else {
    "labor-host"
};
/// A browser writes this file in its folder at its first start. Other programs can make the folder alone.
const STARTED: &str = "Local State";

/// A browser that can have the extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Browser {
    /// Google Chrome.
    Chrome,
    /// Chromium.
    Chromium,
    /// Brave.
    Brave,
    /// Microsoft Edge.
    Edge,
}

/// Where a browser has its things.
struct Place {
    browser: Browser,
    /// Its folder, inside of the one where programs keep their settings.
    folder: &'static str,
    /// Its folders when the system keeps it apart from other programs, inside of the home of the person.
    #[cfg(not(windows))]
    apart: &'static [&'static str],
    /// Where it looks for programs, in the part of the registry of the person. Nothing says for sure which one Brave
    /// reads, so it gets both.
    #[cfg(windows)]
    keys: &'static [&'static str],
}

#[cfg(not(windows))]
const PLACES: [Place; 4] = [
    Place {
        browser: Browser::Chrome,
        folder: "google-chrome",
        apart: &[".var/app/com.google.Chrome/config/google-chrome"],
    },
    Place {
        browser: Browser::Chromium,
        folder: "chromium",
        apart: &[
            "snap/chromium/common/chromium",
            ".var/app/org.chromium.Chromium/config/chromium",
        ],
    },
    Place {
        browser: Browser::Brave,
        folder: "BraveSoftware/Brave-Browser",
        apart: &[
            "snap/brave/current/.config/BraveSoftware/Brave-Browser",
            ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser",
        ],
    },
    Place {
        browser: Browser::Edge,
        folder: "microsoft-edge",
        apart: &[".var/app/com.microsoft.Edge/config/microsoft-edge"],
    },
];

#[cfg(windows)]
const PLACES: [Place; 4] = [
    Place {
        browser: Browser::Chrome,
        folder: r"Google\Chrome\User Data",
        keys: &[r"Google\Chrome"],
    },
    Place {
        browser: Browser::Chromium,
        folder: r"Chromium\User Data",
        keys: &["Chromium"],
    },
    Place {
        browser: Browser::Brave,
        folder: r"BraveSoftware\Brave-Browser\User Data",
        keys: &[r"BraveSoftware\Brave-Browser", r"Google\Chrome"],
    },
    Place {
        browser: Browser::Edge,
        folder: r"Microsoft\Edge\User Data",
        keys: &[r"Microsoft\Edge"],
    },
];

/// What is left to do in a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum BrowserState {
    /// The system keeps this browser apart from other programs, so it cannot start the one of the app.
    Apart,
    /// The browser does not know the program of the app.
    Found,
    /// The browser could not be told about the program.
    Failed,
    /// The person has to load the folder. Nothing says it when they did, until the extension speaks.
    Ready,
    /// The extension spoke with the app.
    Seen {
        /// The last day.
        on: Date,
    },
}

/// One browser of this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BrowserView {
    /// Which one.
    pub browser: Browser,
    /// What is left to do.
    pub state: BrowserState,
}

/// The extension on this computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExtensionView {
    /// The folder to load, when the app wrote it.
    pub folder: Option<PathBuf>,
    /// The browsers that the person used at least once.
    pub browsers: Vec<BrowserView>,
}

/// Where the browsers of the person are.
#[derive(Clone, Debug)]
pub struct Computer {
    settings: PathBuf,
    #[cfg(not(windows))]
    home: PathBuf,
    /// The part of the registry with the programs, below the one of the person.
    #[cfg(windows)]
    registry: String,
}

impl Computer {
    /// The computer of the person. `settings` is the folder where programs keep their settings: the local one on Windows.
    #[must_use]
    #[cfg_attr(
        windows,
        expect(unused_variables, reason = "no browser is apart on Windows")
    )]
    pub fn new(settings: PathBuf, home: PathBuf) -> Self {
        Self {
            settings,
            #[cfg(not(windows))]
            home,
            #[cfg(windows)]
            registry: "Software".to_owned(),
        }
    }

    /// An invented computer inside of a folder, for tests. It has the browsers that somebody starts there.
    #[must_use]
    pub fn invented(folder: &Path) -> Self {
        Self {
            settings: folder.join("settings"),
            #[cfg(not(windows))]
            home: folder.to_owned(),
            #[cfg(windows)]
            registry: format!(
                r"Software\org.opengrimoire.labor.test\{}",
                digest(&[folder.as_os_str().as_encoded_bytes()])
            ),
        }
    }

    /// Makes a browser that was used once, for tests.
    ///
    /// # Errors
    ///
    /// Fails if its folder cannot be written.
    pub fn invent(&self, browser: Browser) -> io::Result<PathBuf> {
        let place = PLACES.iter().find(|place| place.browser == browser);
        let folder = self
            .settings
            .join(place.ok_or(io::ErrorKind::NotFound)?.folder);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(STARTED), "{}")?;
        Ok(folder)
    }

    fn has(&self, place: &Place) -> bool {
        self.settings.join(place.folder).join(STARTED).is_file()
    }

    #[cfg(not(windows))]
    fn has_apart(&self, place: &Place) -> bool {
        let mut folders = place.apart.iter();
        folders.any(|folder| self.home.join(folder).join(STARTED).is_file())
    }

    #[cfg(windows)]
    #[expect(
        clippy::unused_self,
        reason = "the other systems look in their folders"
    )]
    const fn has_apart(&self, _place: &Place) -> bool {
        false
    }

    /// Where the browser reads which program it can start.
    #[cfg(not(windows))]
    fn note(&self, place: &Place) -> PathBuf {
        self.settings
            .join(place.folder)
            .join("NativeMessagingHosts")
            .join(format!("{}.json", EXTENSION.host))
    }

    /// Tells a browser which program it can start.
    #[cfg(not(windows))]
    fn register(&self, place: &Place, note: &[u8], _data: &Path) -> io::Result<()> {
        write_changed(&self.note(place), note)
    }

    /// What the browser knows about the program.
    #[cfg(not(windows))]
    fn registered(&self, place: &Place) -> Option<Vec<u8>> {
        fs::read(self.note(place)).ok()
    }

    /// Makes a browser forget the program.
    #[cfg(not(windows))]
    fn forget(&self, place: &Place) -> io::Result<()> {
        gone(fs::remove_file(self.note(place)))
    }

    #[cfg(windows)]
    fn key(&self, key: &str) -> String {
        format!(
            r"{}\{key}\NativeMessagingHosts\{}",
            self.registry, EXTENSION.host
        )
    }

    /// Tells a browser which program it can start. On Windows it reads that in a file that the registry names.
    #[cfg(windows)]
    fn register(&self, place: &Place, note: &[u8], data: &Path) -> io::Result<()> {
        let file = browser_folder(data).join(format!("{}.json", EXTENSION.host));
        write_changed(&file, note)?;
        let file = text_of(&file)?;
        for key in place.keys {
            windows_registry::CURRENT_USER
                .create(self.key(key))
                .and_then(|key| key.set_string("", file))
                .map_err(io::Error::from)?;
        }
        Ok(())
    }

    /// What the browser knows about the program.
    #[cfg(windows)]
    fn registered(&self, place: &Place) -> Option<Vec<u8>> {
        let mut note = None;
        for key in place.keys {
            let key = windows_registry::CURRENT_USER.open(self.key(key)).ok()?;
            note = Some(fs::read(key.get_string("").ok()?).ok()?);
        }
        note
    }

    /// Makes a browser forget the program.
    #[cfg(windows)]
    fn forget(&self, place: &Place) -> io::Result<()> {
        for key in place.keys {
            let key = self.key(key);
            // Only a key that is there can stay.
            if windows_registry::CURRENT_USER.open(&key).is_ok() {
                windows_registry::CURRENT_USER
                    .remove_tree(&key)
                    .map_err(io::Error::from)?;
            }
        }
        Ok(())
    }
}

/// What the app needs to connect the browsers. Only the desktop app has it.
#[derive(Debug)]
pub struct Connector {
    /// The files of the extension, with their paths in its folder.
    files: &'static [(&'static str, &'static [u8])],
    /// The program that came with the app.
    program: PathBuf,
    /// The folder of the data.
    data: PathBuf,
    computer: Computer,
    /// One writes at a time.
    writing: Mutex<()>,
}

impl Connector {
    /// Connects the browsers of a computer with the app that has its data in a folder. The program has to be there only when
    /// the person asks for the extension.
    #[must_use]
    pub const fn new(
        files: &'static [(&'static str, &'static [u8])],
        program: PathBuf,
        data: PathBuf,
        computer: Computer,
    ) -> Self {
        Self {
            files,
            program,
            data,
            computer,
            writing: Mutex::new(()),
        }
    }

    /// The program for the browsers, next to the one of the app.
    ///
    /// # Errors
    ///
    /// Fails if the system does not say where the app is.
    pub fn program_of_this_app() -> io::Result<PathBuf> {
        Ok(std::env::current_exe()?.with_file_name(PROGRAM))
    }

    fn folder(&self) -> PathBuf {
        self.data.join(FOLDER[0]).join(FOLDER[1])
    }

    fn is_installed(&self) -> bool {
        self.folder().join(MANIFEST).is_file()
    }

    fn view(&self) -> ExtensionView {
        let seen = self.seen();
        let browsers = PLACES.iter().filter_map(|place| {
            let state = if self.computer.has(place) {
                let is_ready = self.is_installed() && self.is_registered(place);
                match seen.get(&place.browser) {
                    _ if !is_ready => BrowserState::Found,
                    Some(&on) => BrowserState::Seen { on },
                    None => BrowserState::Ready,
                }
            } else if self.computer.has_apart(place) {
                BrowserState::Apart
            } else {
                return None;
            };
            Some(BrowserView {
                browser: place.browser,
                state,
            })
        });
        ExtensionView {
            folder: self.is_installed().then(|| self.folder()),
            browsers: browsers.collect(),
        }
    }

    /// Whether the browser knows a program that is there.
    fn is_registered(&self, place: &Place) -> bool {
        let note = self.computer.registered(place);
        let note = note.and_then(|note| serde_json::from_slice::<Json>(&note).ok());
        note.is_some_and(|note| {
            note["path"]
                .as_str()
                .is_some_and(|program| Path::new(program).is_file())
                && note["allowed_origins"] == json!([EXTENSION.origin()])
        })
    }

    /// Writes everything that the app can do alone. The same again changes nothing.
    fn connect(&self) -> io::Result<ExtensionView> {
        let _turn = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let ours = browser_folder(&self.data);
        create_private(&ours)?;
        self.write_files()?;
        let program = self.copy_program(&ours)?;
        let note = json!({
            "name": EXTENSION.host,
            "description": "Labor Grimoire",
            "path": text_of(&program)?,
            "type": "stdio",
            "allowed_origins": [EXTENSION.origin()],
        });
        let note = pretty(&note)?;
        let mut failed = Vec::new();
        for place in PLACES.iter().filter(|place| self.computer.has(place)) {
            if let Err(error) = self.computer.register(place, &note, &self.data) {
                eprintln!("{:?} cannot start the program: {error}", place.browser);
                failed.push(place.browser);
            }
        }
        if failed.is_empty() {
            // Now no browser knows an older program.
            remove_old_programs(&ours, &program)?;
        }
        let mut view = self.view();
        for one in &mut view.browsers {
            if failed.contains(&one.browser) {
                one.state = BrowserState::Failed;
            }
        }
        Ok(view)
    }

    /// The files as the browser needs them, with the manifest at the end. Its version changes with every change of a file, so
    /// the extension can see that the browser still runs the files from before.
    fn files(&self) -> io::Result<Vec<(&'static str, Vec<u8>)>> {
        let mut files = Vec::new();
        let mut manifest = None;
        for &(name, content) in self.files {
            if name == MANIFEST {
                manifest = Some(content);
            } else {
                files.push((name, content.to_vec()));
            }
        }
        let manifest = manifest.ok_or(io::ErrorKind::NotFound)?;
        let parts: Vec<&[u8]> = self
            .files
            .iter()
            .flat_map(|(name, content)| [name.as_bytes(), *content])
            .collect();
        let version = env!("CARGO_PKG_VERSION");
        let mut manifest: Json = serde_json::from_slice(manifest)?;
        manifest["key"] = json!(EXTENSION.key);
        manifest["version"] = json!(version);
        manifest["version_name"] = json!(format!("{version} ({})", digest(&parts)));
        if cfg!(debug_assertions) {
            manifest["name"] = json!("Labor Grimoire (development)");
        }
        files.push((MANIFEST, pretty(&manifest)?));
        Ok(files)
    }

    fn write_files(&self) -> io::Result<()> {
        let folder = self.folder();
        fs::create_dir_all(&folder)?;
        let files = self.files()?;
        for (name, content) in &files {
            write_changed(&folder.join(name), content)?;
        }
        let kept: Vec<PathBuf> = files.iter().map(|(name, _)| folder.join(name)).collect();
        remove_others(&folder, &kept)
    }

    /// Copies the program to a place that stays when the app closes or changes. Its name has a digest, because a system can
    /// refuse to replace a program that runs.
    fn copy_program(&self, ours: &Path) -> io::Result<PathBuf> {
        let content = fs::read(&self.program)?;
        let copy = ours.join(format!("{}-{PROGRAM}", digest(&[&content])));
        write_changed(&copy, &content)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&copy, fs::Permissions::from_mode(0o700))?;
        }
        Ok(copy)
    }

    fn seen(&self) -> BTreeMap<Browser, Date> {
        let file = fs::read(browser_folder(&self.data).join(SEEN));
        file.ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Notes that the extension of a browser spoke, and says whether that is news.
    fn see(&self, browser: Browser, today: Date) -> io::Result<bool> {
        let _turn = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.is_installed() {
            // The person deleted everything, and the browser still runs the extension that it read before.
            return Ok(false);
        }
        let mut seen = self.seen();
        if seen.insert(browser, today) == Some(today) {
            return Ok(false);
        }
        let bytes = serde_json::to_vec(&seen)?;
        write_changed(&browser_folder(&self.data).join(SEEN), &bytes)?;
        Ok(true)
    }

    /// Removes the extension, its program, the jobs that wait and what the browsers know about the app. It tries each
    /// part, also when another one fails. The door stays, because the app is still open.
    pub(crate) fn remove(&self) -> io::Result<()> {
        let _turn = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut done = Ok(());
        for place in PLACES {
            done = done.and(self.computer.forget(&place));
        }
        done.and(gone(fs::remove_dir_all(self.data.join(FOLDER[0]))))
            .and(clear_browser_folder(&self.data))
    }
}

/// Something that was not there is gone too.
fn gone(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// Some bytes as a short name.
fn digest(parts: &[&[u8]]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part.len().to_le_bytes());
        hash.update(part);
    }
    let mut name = String::new();
    for byte in &hash.finalize()[..8] {
        // A text takes everything.
        let _ = write!(name, "{byte:02x}");
    }
    name
}

fn pretty(value: &Json) -> io::Result<Vec<u8>> {
    Ok(serde_json::to_vec_pretty(value)?)
}

/// A path for a file that has only text. A browser cannot find another one.
fn text_of(path: &Path) -> io::Result<&str> {
    path.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidFilename,
            "the folder of the data has a name that is not text",
        )
    })
}

/// Replaces a file at once, and only when it is another one, because a browser can read it now.
fn write_changed(path: &Path, content: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|now| now == content) {
        return Ok(());
    }
    let folder = path.parent().ok_or(io::ErrorKind::InvalidFilename)?;
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(content)?;
    file.persist(path)?;
    Ok(())
}

/// Removes what an older version of the extension left.
fn remove_others(folder: &Path, kept: &[PathBuf]) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        // A link is not a folder here, so nothing outside is removed.
        if entry.file_type()?.is_dir() {
            if kept.iter().any(|file| file.starts_with(&path)) {
                remove_others(&path, kept)?;
            } else {
                fs::remove_dir_all(&path)?;
            }
        } else if !kept.contains(&path) {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn remove_old_programs(folder: &Path, current: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path.file_name().and_then(|name| name.to_str());
        let is_program = name.is_some_and(|name| name.ends_with(&format!("-{PROGRAM}")));
        if is_program
            && path != current
            && let Err(error) = fs::remove_file(&path)
        {
            // Windows keeps a program that runs. The next start tries it again.
            eprintln!("An old program stays: {error}");
        }
    }
    Ok(())
}

impl App {
    /// The same app, which can connect the browsers of the person.
    #[must_use]
    pub fn connecting_with(self, connector: Connector) -> Self {
        Self {
            connector: Some(std::sync::Arc::new(connector)),
            ..self
        }
    }

    /// The extension on this computer. There is none when nothing is kept, because the browser would find no app.
    ///
    /// # Errors
    ///
    /// Fails only if the system gives no thread.
    pub async fn extension(&self) -> Result<Option<ExtensionView>, AppError> {
        let Some(connector) = self.connector.clone() else {
            return Ok(None);
        };
        spawn(move || Ok::<_, AppError>(Some(connector.view()))).await
    }

    /// Writes the folder of the extension, and tells the browsers about the program of the app.
    ///
    /// # Errors
    ///
    /// Fails if the files cannot be written. A browser that cannot be told is only [`BrowserState::Failed`].
    pub async fn connect_browsers(&self) -> Result<Option<ExtensionView>, AppError> {
        let Some(connector) = self.connector.clone() else {
            return Ok(None);
        };
        spawn(move || connector.connect().map(Some).map_err(AppError::Save)).await
    }

    /// Brings an extension that is already there to the version of this app.
    ///
    /// # Errors
    ///
    /// Fails if the files cannot be written.
    pub async fn refresh_extension(&self) -> Result<(), AppError> {
        let is_there = self
            .extension()
            .await?
            .is_some_and(|view| view.folder.is_some());
        if is_there {
            self.connect_browsers().await?;
        }
        Ok(())
    }

    /// Shows the folder of the extension, so the person can drag it into the browser.
    ///
    /// # Errors
    ///
    /// Fails if there is no folder or the system cannot show it.
    pub async fn show_extension(&self) -> Result<(), AppError> {
        let view = self.extension().await?;
        let folder = view.and_then(|view| view.folder);
        let folder = folder.ok_or_else(|| AppError::Open(io::ErrorKind::NotFound.into()))?;
        self.opener.open(&Target::File(folder)).await
    }

    /// The extension of a browser spoke with the app.
    pub(crate) async fn see_extension(&self, browser: Browser) -> Result<(), AppError> {
        let Some(connector) = self.connector.clone() else {
            return Ok(());
        };
        let today = self.now().date();
        let is_news = spawn(move || connector.see(browser, today).map_err(AppError::Save)).await?;
        if is_news {
            self.tell(Finished::Browser(None));
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const FILES: &[(&str, &[u8])] = &[
        (
            "manifest.json",
            br#"{"name": "Labor Grimoire", "version": "0"}"#,
        ),
        ("popup.js", b"one"),
        ("icons/32.png", b"picture"),
    ];
    const NEW_FILES: &[(&str, &[u8])] = &[
        (
            "manifest.json",
            br#"{"name": "Labor Grimoire", "version": "0"}"#,
        ),
        ("popup.js", b"two"),
    ];

    pub(crate) struct Home {
        folder: tempfile::TempDir,
        computer: Computer,
    }

    #[cfg(windows)]
    impl Drop for Home {
        fn drop(&mut self) {
            let _ = windows_registry::CURRENT_USER.remove_tree(&self.computer.registry);
        }
    }

    impl Home {
        pub(crate) fn new(browsers: &[Browser]) -> Self {
            let folder = tempfile::tempdir().expect("a folder");
            let computer = Computer::invented(folder.path());
            for &browser in browsers {
                computer.invent(browser).expect("a browser");
            }
            fs::write(folder.path().join("program"), "one").expect("a program");
            Self { folder, computer }
        }

        pub(crate) fn data(&self) -> PathBuf {
            self.folder.path().join("data")
        }

        pub(crate) fn connector(
            &self,
            files: &'static [(&'static str, &'static [u8])],
        ) -> Connector {
            let program = self.folder.path().join("program");
            Connector::new(files, program, self.data(), self.computer.clone())
        }

        fn programs(&self) -> usize {
            let all = fs::read_dir(browser_folder(&self.data())).expect("the folder");
            all.flatten()
                .filter(|one| one.file_name().to_string_lossy().ends_with(PROGRAM))
                .count()
        }
    }

    fn states(view: &ExtensionView) -> Vec<(Browser, BrowserState)> {
        let all = view.browsers.iter();
        all.map(|one| (one.browser, one.state)).collect()
    }

    #[test]
    fn nothing_is_written_before_the_person_asks() {
        let home = Home::new(&[Browser::Chrome]);
        let view = home.connector(FILES).view();
        assert_eq!(view.folder, None);
        assert_eq!(states(&view), [(Browser::Chrome, BrowserState::Found)]);
        assert!(!home.data().exists());
    }

    #[test]
    fn each_browser_that_was_used_learns_which_program_it_can_start() {
        let home = Home::new(&[Browser::Chrome, Browser::Brave]);
        let connector = home.connector(FILES);
        let view = connector.connect().expect("a connection");
        assert_eq!(
            states(&view),
            [
                (Browser::Chrome, BrowserState::Ready),
                (Browser::Brave, BrowserState::Ready),
            ]
        );
        let brave = PLACES
            .iter()
            .find(|place| place.browser == Browser::Brave)
            .expect("Brave");
        let note = home.computer.registered(brave).expect("a note");
        let note: Json = serde_json::from_slice(&note).expect("the note");
        assert_eq!(note["name"], EXTENSION.host);
        assert_eq!(note["allowed_origins"], json!([EXTENSION.origin()]));
        let program = PathBuf::from(note["path"].as_str().expect("a path"));
        assert_eq!(
            program.parent(),
            Some(browser_folder(&home.data()).as_path())
        );
        assert_eq!(fs::read(&program).expect("the program"), b"one");

        fs::remove_file(program).expect("the program goes away");
        assert_eq!(states(&connector.view())[0].1, BrowserState::Found);
    }

    #[test]
    fn the_folder_has_the_files_of_this_version_and_no_others() {
        let home = Home::new(&[Browser::Chrome]);
        let folder = home
            .connector(FILES)
            .connect()
            .expect("a connection")
            .folder;
        let folder = folder.expect("a folder");
        let manifest = || -> Json {
            let bytes = fs::read(folder.join(MANIFEST)).expect("the manifest");
            serde_json::from_slice(&bytes).expect("a manifest")
        };
        let first = manifest();
        assert_eq!(first["key"], EXTENSION.key);
        assert_eq!(first["version"], env!("CARGO_PKG_VERSION"));
        assert!(folder.join("icons/32.png").is_file());

        fs::write(home.folder.path().join("program"), "two").expect("a new program");
        home.connector(NEW_FILES).connect().expect("a connection");
        assert_eq!(fs::read(folder.join("popup.js")).expect("a file"), b"two");
        assert!(!folder.join("icons").exists());
        assert_eq!(home.programs(), 1);
        let second = manifest();
        assert_ne!(first["version_name"], second["version_name"]);

        home.connector(NEW_FILES).connect().expect("a connection");
        assert_eq!(manifest(), second);
    }

    #[test]
    fn an_extension_that_spoke_stays_known() {
        let home = Home::new(&[Browser::Edge]);
        let connector = home.connector(FILES);
        connector.connect().expect("a connection");
        let on = jiff::civil::date(2026, 3, 4);
        assert!(connector.see(Browser::Edge, on).expect("a note"));
        assert!(!connector.see(Browser::Edge, on).expect("the same note"));
        let view = home.connector(FILES).view();
        assert_eq!(states(&view), [(Browser::Edge, BrowserState::Seen { on })]);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_browser_apart_from_the_system_is_named_and_left_alone() {
        let home = Home::new(&[]);
        let apart = home.folder.path().join("snap/chromium/common/chromium");
        fs::create_dir_all(&apart).expect("a folder");
        fs::write(apart.join(STARTED), "{}").expect("a browser");
        let view = home.connector(FILES).connect().expect("a connection");
        assert_eq!(states(&view), [(Browser::Chromium, BrowserState::Apart)]);
        assert_eq!(fs::read_dir(apart).expect("the folder").count(), 1);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_browser_that_cannot_be_told_does_not_stop_the_others() {
        let home = Home::new(&[Browser::Chrome, Browser::Edge]);
        let chrome = home.computer.invent(Browser::Chrome).expect("a browser");
        fs::write(chrome.join("NativeMessagingHosts"), "").expect("a file in the way");
        let view = home.connector(FILES).connect().expect("a connection");
        assert_eq!(
            states(&view),
            [
                (Browser::Chrome, BrowserState::Failed),
                (Browser::Edge, BrowserState::Ready),
            ]
        );
    }

    #[test]
    fn without_the_program_the_person_hears_about_it() {
        let home = Home::new(&[Browser::Chrome]);
        fs::remove_file(home.folder.path().join("program")).expect("no program");
        assert!(home.connector(FILES).connect().is_err());
    }
}
