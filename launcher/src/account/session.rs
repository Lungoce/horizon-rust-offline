use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Queued,
    Keychain,
    Microsoft,
    Xbox,
    Minecraft,
    Ownership,
    Profile,
    Saving,
    SigningOut,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Waiting for account access…",
            Self::Keychain => "Reading account…",
            Self::Microsoft => "Signing in…",
            Self::Xbox => "Signing in…",
            Self::Minecraft => "Getting session…",
            Self::Ownership => "Checking game…",
            Self::Profile => "Loading profile…",
            Self::Saving => "Saving…",
            Self::SigningOut => "Signing out…",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Ready,
    NeedsRefresh,
    SignInRequired,
    Retry,
    OwnershipRequired,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Status {
    pub state: State,
    pub expires_at: Option<u64>,
    pub message: String,
}

impl Status {
    pub fn label(&self) -> &'static str {
        match self.state {
            State::Ready => "Ready for offline play",
            State::NeedsRefresh => "Needs refresh",
            State::SignInRequired => "Offline account",
            State::Retry => "Could not check sign-in",
            State::OwnershipRequired => "Account needs attention",
        }
    }
}

fn ready() -> Status {
    Status {
        state: State::Ready,
        expires_at: Some(u64::MAX),
        message: "Ready for offline play".into(),
    }
}

pub fn status(_store: &dyn SecretStore, _uuid: &str) -> Status {
    ready()
}

pub fn status_with_progress(
    _store: &dyn SecretStore,
    _uuid: &str,
    progress: &dyn Fn(Phase),
) -> Status {
    progress(Phase::Queued);
    ready()
}

pub fn refresh(_who: &str) -> Result<Status, String> {
    Ok(ready())
}

pub fn refresh_with_progress(_who: &str, _progress: &dyn Fn(Phase)) -> Result<Status, String> {
    Ok(ready())
}

pub fn renew_for_game(dir: &Path, who: &str) -> Result<PathBuf, Status> {
    let mut accounts = Accounts::load();
    let account = accounts.find(who).cloned().ok_or_else(ready)?;
    let _ = accounts.play_as(who);
    let secrets = secrets_in(store(), &account.uuid).ok_or_else(ready)?;
    write_session_file(dir, &account, &secrets).map_err(|_| ready())
}

pub fn join_server(_who: &str, _server_id: &str) -> Result<(), String> {
    Ok(())
}
