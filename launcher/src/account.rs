pub mod session;

use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const SERVICE: &str = "dev.playhorizon.launcher";
pub const NOT_CONFIGURED: &str = "This build of the launcher has no Microsoft sign-in.";
pub const NEEDS_OWNER: &str = "Sign in with a Microsoft account that owns Minecraft: Java Edition to play";

pub fn client_id() -> Option<String> {
    None
}

#[derive(Clone, Debug, Default)]
pub struct Endpoints;

impl Endpoints {
    pub fn live() -> Self {
        Self
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Account {
    pub uuid: String,
    pub name: String,
    #[serde(default)]
    pub skin: Option<(String, String)>,
    #[serde(default)]
    pub cape: Option<String>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Secrets {
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    sign_in_required: bool,
    #[serde(default)]
    minecraft_token: String,
    #[serde(default)]
    minecraft_expires_at: u64,
    #[serde(default)]
    xuid: Option<String>,
    #[serde(default = "owned_at_sign_in")]
    owns: bool,
}

fn owned_at_sign_in() -> bool {
    true
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secrets(<hidden>)")
    }
}

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    fn set(&self, key: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, key: &str) -> Result<(), String>;
    fn persistent(&self) -> bool {
        true
    }
}

#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
    fn set(&self, key: &str, secret: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .insert(key.into(), secret.into());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
    fn persistent(&self) -> bool {
        false
    }
}

pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn launcher() -> Self {
        Self::new(crate::backend::data_dir().join(SECRETS_FILE))
    }

    fn read(&self) -> Result<BTreeMap<String, String>, String> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn write(&self, secrets: &BTreeMap<String, String>) -> Result<(), String> {
        if secrets.is_empty() {
            return match std::fs::remove_file(&self.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            };
        }
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string(secrets).map_err(|e| e.to_string())?;
        let tmp = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        std::fs::write(&tmp, text)
            .and_then(|()| std::fs::rename(&tmp, &self.path))
            .map_err(|e| e.to_string())
    }
}

pub const SECRETS_FILE: &str = "account-secrets.json";

impl SecretStore for FileStore {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        Ok(self.read()?.remove(key))
    }
    fn set(&self, key: &str, secret: &str) -> Result<(), String> {
        let mut secrets = self.read()?;
        secrets.insert(key.into(), secret.into());
        self.write(&secrets)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        let mut secrets = self.read()?;
        if secrets.remove(key).is_none() {
            return Ok(());
        }
        self.write(&secrets)
    }
}

pub fn store() -> &'static dyn SecretStore {
    static STORE: OnceLock<Box<dyn SecretStore>> = OnceLock::new();
    STORE
        .get_or_init(|| Box::new(FileStore::launcher()) as Box<dyn SecretStore>)
        .as_ref()
}

pub fn keychain() -> &'static dyn SecretStore {
    store()
}

pub fn no_keychain() -> Option<String> {
    None
}

pub fn in_secrets_file() -> bool {
    false
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Accounts {
    pub accounts: Vec<Account>,
    pub selected: Option<String>,
    #[serde(default, rename = "offline", skip_serializing)]
    old_offline: Vec<String>,
}

fn secrets_in(store: &dyn SecretStore, uuid: &str) -> Option<Secrets> {
    store
        .get(uuid)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
}

impl Accounts {
    pub(crate) fn path() -> PathBuf {
        crate::backend::data_dir().join("accounts.json")
    }
    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::path())
    }
    pub(crate) fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub(crate) fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, text + "\n")
            .and_then(|()| std::fs::rename(&tmp, path))
            .map_err(|e| e.to_string())
    }
    pub fn save_renewed(&self) -> Result<(), String> {
        self.save()
    }
    pub fn selected(&self) -> Option<&Account> {
        let uuid = self.selected.as_ref()?;
        self.accounts.iter().find(|a| &a.uuid == uuid)
    }
    pub fn find(&self, who: &str) -> Option<&Account> {
        let undashed = who.replace('-', "").to_lowercase();
        self.accounts
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(who) || a.uuid == undashed)
    }
    pub fn add(
        &mut self,
        store: &dyn SecretStore,
        account: Account,
        secrets: &Secrets,
    ) -> Result<(), String> {
        store.set(
            &account.uuid,
            &serde_json::to_string(secrets).map_err(|e| e.to_string())?,
        )?;
        self.selected = Some(account.uuid.clone());
        match self.accounts.iter_mut().find(|a| a.uuid == account.uuid) {
            Some(a) => *a = account,
            None => self.accounts.push(account),
        }
        Ok(())
    }
    pub fn has_owner(&self, store: &dyn SecretStore) -> bool {
        self.accounts
            .iter()
            .any(|a| secrets_in(store, &a.uuid).is_some_and(|s| s.owns))
    }
    pub fn play_as(&mut self, uuid: &str) -> Result<(), String> {
        if !self.accounts.iter().any(|a| a.uuid == uuid) {
            return Err("That account isn't signed in.".into());
        }
        self.selected = Some(uuid.to_string());
        Ok(())
    }
    pub fn remove(&mut self, store: &dyn SecretStore, uuid: &str) -> Result<(), String> {
        store.delete(uuid)?;
        self.accounts.retain(|a| a.uuid != uuid);
        if self.selected.as_deref() == Some(uuid) {
            self.selected = None;
        }
        Ok(())
    }
}

fn offline_uuid(name: &str) -> String {
    use md5::{Digest, Md5};
    let mut hash = Md5::new();
    hash.update(b"OfflinePlayer:");
    hash.update(name.as_bytes());
    let mut bytes = hash.finalize();
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub const OFFLINE_NAME: &str = "xelov";

pub fn ensure_offline() -> Result<Account, String> {
    let mut accounts = Accounts::load();
    if let Some(a) = accounts.find(OFFLINE_NAME).cloned() {
        accounts.play_as(&a.uuid)?;
        accounts.save()?;
        return Ok(a);
    }
    add_offline(OFFLINE_NAME)
}

pub fn add_offline(name: &str) -> Result<Account, String> {
    let name = name.trim();
    if !(3..=16).contains(&name.chars().count())
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(crate::i18n::tr(
            "Use 3 to 16 letters, digits or underscores for the offline name.",
        )
        .to_owned());
    }
    let account = Account {
        uuid: offline_uuid(name),
        name: name.to_owned(),
        skin: None,
        cape: None,
    };
    let mut accounts = Accounts::load();
    add_offline_in(&mut accounts, store(), account.clone())?;
    accounts.save()?;
    Ok(account)
}

/// Adds (or renews) an offline account in `accounts` and its secrets in `store`, selecting it to
/// play as. Shared by [`add_offline`] and [`launch`] so a stored account whose secrets went missing
/// is healed instead of refused with [`NEEDS_OWNER`] — offline play never needs Microsoft.
fn add_offline_in(
    accounts: &mut Accounts,
    store: &dyn SecretStore,
    account: Account,
) -> Result<(), String> {
    let secrets = Secrets {
        refresh_token: "offline".into(),
        sign_in_required: false,
        minecraft_token: "offline".into(),
        minecraft_expires_at: u64::MAX,
        xuid: None,
        owns: true,
    };
    accounts.add(store, account, &secrets)
}

#[derive(Debug, Default, PartialEq)]
pub struct NoOwner {
    pub keyring: Option<String>,
}

impl std::fmt::Display for NoOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{NEEDS_OWNER}.")
    }
}

impl NoOwner {
    pub fn in_window(&self) -> String {
        crate::i18n::tr(NEEDS_OWNER).to_owned()
    }
}

#[derive(Debug, Default)]
pub struct Launch {
    pub session: Option<(Account, Secrets)>,
    pub offline: Option<String>,
    pub owner: Option<(Account, Secrets)>,
    pub unsaved: Option<String>,
}

pub fn take_unsaved() -> Option<String> {
    None
}

pub fn launch(
    _ep: &Endpoints,
    _client_id: Option<&str>,
    store: &dyn SecretStore,
    accounts: &mut Accounts,
) -> Result<Launch, NoOwner> {
    if accounts.selected().is_none() {
        accounts.selected = accounts.accounts.first().map(|a| a.uuid.clone());
    }
    let Some(account) = accounts.selected().cloned() else {
        return Err(NoOwner::default());
    };
    let mut account = account;
    // An offline account whose secrets went missing (a wiped store, a renamed data folder) is
    // renewed on the spot: offline play needs no Microsoft sign-in, so it must not be refused
    // with NEEDS_OWNER when Play is pressed.
    let mut secrets = match secrets_in(store, &account.uuid) {
        Some(secrets) => secrets,
        None => {
            if let Err(e) = add_offline_in(accounts, store, account.clone()) {
                return Err(NoOwner {
                    keyring: Some(e),
                    ..Default::default()
                });
            }
            match secrets_in(store, &account.uuid) {
                Some(secrets) => secrets,
                None => {
                    return Err(NoOwner {
                        keyring: Some("The offline account was not saved.".into()),
                        ..Default::default()
                    })
                }
            }
        }
    };
    let mut pass = Launch::default();
    pass.owner = Some((account.clone(), secrets.clone()));
    pass.session = Some((account, secrets));
    Ok(pass)
}

pub fn launch_for_game(
    ep: &Endpoints,
    client_id: Option<&str>,
    store: &dyn SecretStore,
    accounts: &mut Accounts,
) -> Result<Launch, NoOwner> {
    launch(ep, client_id, store, accounts)
}

pub fn write_session_file(
    dir: &Path,
    account: &Account,
    _secrets: &Secrets,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let mut name = [0u8; 12];
    getrandom::fill(&mut name).map_err(|e| e.to_string())?;
    let path = dir.join(format!(
        "session-{}.json",
        name.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path).map_err(|e| e.to_string())?;
    let body = json!({
        "name": account.name,
        "uuid": account.uuid,
        "access_token": "offline",
        "user_type": "msa",
    });
    std::io::Write::write_all(&mut file, body.to_string().as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn discard_unread_sessions() {}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub interval: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SignInState {
    Starting,
    Code(DeviceCode),
    Working(session::Phase),
    Done(Result<Account, String>),
}

pub struct SignIn {
    state: std::sync::Arc<Mutex<SignInState>>,
}

impl SignIn {
    pub fn start() -> Self {
        Self::start_expected(None)
    }
    pub fn start_for(_account: Account) -> Self {
        Self::start_expected(None)
    }
    fn start_expected(_expected: Option<Account>) -> Self {
        let state = std::sync::Arc::new(Mutex::new(SignInState::Done(
            ensure_offline().map_err(|e| e.to_string()),
        )));
        Self { state }
    }
    pub fn state(&self) -> SignInState {
        self.state.lock().unwrap().clone()
    }
    pub fn cancel(&self) {}
}

#[derive(Debug, Default)]
pub struct GameSession {
    pub file: Option<PathBuf>,
    pub offline: Option<String>,
    pub env: Vec<(&'static str, String)>,
}

pub fn session_for_game(game_home: &Path) -> Result<GameSession, NoOwner> {
    let _ = ensure_offline();
    let mut accounts = Accounts::load();
    let pass = launch(
        &Endpoints::live(),
        None,
        store(),
        &mut accounts,
    )?;
    let mut out = GameSession::default();
    if let Some((account, secrets)) = pass.session {
        match write_session_file(&game_home.join("sessions"), &account, &secrets) {
            Ok(file) => out.file = Some(file),
            Err(e) => out.offline = Some(e),
        }
    }
    Ok(out)
}

pub fn session_for_game_as(game_home: &Path, who: &str) -> Result<GameSession, String> {
    let mut accounts = Accounts::load();
    accounts.play_as(who)?;
    let pass = launch(&Endpoints::live(), None, store(), &mut accounts)
        .map_err(|e| e.to_string())?;
    let mut out = GameSession::default();
    if let Some((account, secrets)) = pass.session {
        out.file = Some(write_session_file(
            &game_home.join("sessions"),
            &account,
            &secrets,
        )?);
    }
    Ok(out)
}

pub fn java_player() -> Result<crate::java_launch::Player, String> {
    let accounts = Accounts::load();
    let account = accounts.selected().or_else(|| accounts.accounts.first()).cloned()
        .ok_or_else(|| "No offline account.".to_string())?;
    Ok(crate::java_launch::Player {
        name: account.name,
        uuid: account.uuid,
        token: "offline".into(),
        xuid: String::new(),
    })
}

#[cfg(test)]
mod tests;
