use crate::{backend, i18n::tr};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::PathBuf;

fn bundle_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("Horizon-Offline-Windows-x64.zip"),
        ("windows", "aarch64") => Some("Horizon-Offline-Windows-ARM64.zip"),
        ("macos", "aarch64") => Some("Horizon-Offline-macOS-AppleSilicon.zip"),
        ("macos", "x86_64") => Some("Horizon-Offline-macOS-Intel.zip"),
        ("linux", "x86_64") => Some("Horizon-Offline-Linux-x64.tar.gz"),
        _ => None,
    }
}

fn bundle() -> &'static str {
    bundle_for(std::env::consts::OS, std::env::consts::ARCH).unwrap_or("")
}

pub fn releases_json() -> serde_json::Value {
    let assets = backend::PLATFORMS
        .iter()
        .filter_map(|(os, arch, game, _)| {
            let file = bundle_for(os, arch)?;
            Some(serde_json::json!({
                "name": game,
                "browser_download_url": format!("{}/{file}", horizon_addresses::MIRROR),
                "size": 0,
            }))
        })
        .collect::<Vec<_>>();
    serde_json::json!([{
        "tag_name": "v0.2.108",
        "name": "Horizon 0.2.108",
        "published_at": "2026-11-22T00:00:00Z",
        "prerelease": false,
        "draft": false,
        "body": "",
        "assets": assets,
    }])
}

pub fn digest_for(url: &str) -> Result<String, String> {
    let name = url.rsplit('/').next().unwrap_or(url);
    let sums = String::from_utf8(backend::get_bytes(horizon_addresses::MIRROR_SHA256SUMS)?)
        .map_err(|e| e.to_string())?;
    sums.lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, file)| file.trim() == name)
        .map(|(hash, _)| hash.trim().to_ascii_lowercase())
        .ok_or_else(|| tr("The mirror has no checksum for this bundle.").to_owned())
}

pub fn game_asset(
    asset: &str,
    tag: &str,
    keys: &[horizon_release_sign::PublicKey],
) -> Result<(Vec<u8>, String), String> {
    let file = bundle();
    if file.is_empty() {
        return Err(tr("There is no mirror bundle for this computer.").to_owned());
    }
    let url = format!("{}/{file}", horizon_addresses::MIRROR);
    let bytes = backend::get_bytes(&url)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("The mirror's bundle is not a zip: {e}"))?;
    let mut read = |suffix: &str| -> Result<Vec<u8>, String> {
        let wanted = format!("assets/{suffix}");
        let index = (0..zip.len()).find(|i| {
            zip.by_index(*i)
                .ok()
                .is_some_and(|entry| entry.name().ok().is_some_and(|n| n.ends_with(&wanted)))
        });
        let mut entry = zip
            .by_index(index.ok_or_else(|| format!("The bundle has no {wanted}"))?)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        entry.read_to_end(&mut out).map_err(|e| e.to_string())?;
        Ok(out)
    };
    let game = read(asset)?;
    let sums = read("game-SHA256SUMS")?;
    let signature = String::from_utf8_lossy(&read("game-SHA256SUMS.sig")?).into_owned();
    if let Ok(list) = horizon_release_sign::verify(
        horizon_release_sign::NIGHTLY,
        &sums,
        &signature,
        keys,
    ) {
        if let Some((_, hex)) = list.iter().find(|(name, _)| name == asset) {
            return Ok((game, hex.clone()));
        }
    }
    let mut first = None;
    let mut candidates = vec![tag.to_owned()];
    for version in [
        "nightly-2026-11-22-f1bb66f",
        "nightly-2026-11-22",
        "nightly",
    ] {
        candidates.push(version.to_owned());
    }
    for candidate in candidates {
        let checked = if candidate == tag {
            horizon_release_sign::signed_digest(
                &candidate,
                asset,
                Some(&sums),
                Some(&signature),
                keys,
            )
        } else {
            horizon_release_sign::build_digest(
                horizon_release_sign::Channel::Nightly,
                &candidate,
                asset,
                Some(&sums),
                Some(&signature),
                keys,
            )
        };
        match checked {
            Ok(sha256) => return Ok((game, sha256)),
            Err(e) => first.get_or_insert(e),
        };
    }
    Err(first.unwrap_or_else(|| tr("The mirror's bundle is not signed by Horizon's release key.").to_owned()))
}

pub fn download_game(out: Option<PathBuf>) -> Result<PathBuf, String> {
    let name = bundle();
    if name.is_empty() {
        return Err(tr("There is no mirror bundle for this computer.").to_owned());
    }
    let expected = digest_for(&format!("{}/{name}", horizon_addresses::MIRROR))?;
    let dir = out.unwrap_or_else(backend::data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    let tmp = dir.join(format!("{name}.download"));
    let url = format!("{}/{name}", horizon_addresses::MIRROR);
    let mut reader = backend::get(&url)?.into_reader();
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    drop(file);
    let actual = format!("{:x}", hash.finalize());
    if actual != expected {
        let _ = std::fs::remove_file(&tmp);
        return Err(tr("The downloaded bundle did not match its checksum.").to_owned());
    }
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn mods_page() -> &'static str {
    horizon_addresses::MIRROR_MODS_PAGE
}

pub fn source_page() -> &'static str {
    horizon_addresses::MIRROR_SOURCE
}
