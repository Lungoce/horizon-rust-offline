use super::*;

#[test]
fn play_with_an_offline_account_whose_secrets_went_missing() {
    // The bug: accounts.json kept the offline account, but its secrets were gone from the store.
    // `launch` then refused with NEEDS_OWNER ("Sign in with a Microsoft account that owns
    // Minecraft: Java Edition to play") even though the launcher is in offline mode.
    let store = MemoryStore::default();
    let uuid = offline_uuid(OFFLINE_NAME);
    let mut accounts = Accounts {
        accounts: vec![Account {
            uuid: uuid.clone(),
            name: OFFLINE_NAME.into(),
            skin: None,
            cape: None,
        }],
        selected: Some(uuid.clone()),
        ..Default::default()
    };
    assert!(secrets_in(&store, &uuid).is_none());
    let pass = launch(&Endpoints::live(), None, &store, &mut accounts).expect("offline play");
    let (account, secrets) = pass.session.expect("a session for the offline account");
    assert_eq!(account.name, OFFLINE_NAME);
    assert!(secrets.owns);
    assert_eq!(secrets_in(&store, &uuid).map(|s| s.minecraft_token), Some("offline".into()));
    // The renewed account now passes every owner gate.
    assert!(accounts.has_owner(&store));
}

#[test]
fn an_empty_launcher_still_asks_for_an_account() {
    let store = MemoryStore::default();
    let mut accounts = Accounts::default();
    let refused = launch(&Endpoints::live(), None, &store, &mut accounts)
        .err()
        .expect("nothing to play as");
    assert_eq!(refused.keyring, None);
}
