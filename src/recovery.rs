use crate::{files, R};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

const JOURNAL: &str = "transaction.json";
const DONE: &str = "complete";
const MAX_JOURNAL: u64 = 16 * 1024 * 1024;

pub fn dir(root: &Path) -> R<PathBuf> {
    Ok(root
        .ancestors()
        .nth(2)
        .ok_or("Invalid AddOns location")?
        .join(".mise-a-jour-addons"))
}

pub fn lock(shared: &Path, create: bool) -> R<File> {
    if !shared.is_dir() || files::reparse(shared)? {
        return Err("Invalid recovery directory".into());
    }
    let p = shared.join("active.lock");
    if p.try_exists()? && (files::reparse(&p)? || !p.is_file()) {
        return Err("Invalid recovery lock".into());
    }
    Ok(OpenOptions::new()
        .create(create)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(0)
        .open(p)?)
}

pub fn record(root: &Path, shared: &Path, tree: &files::Tree) -> R<()> {
    let mut plan = BTreeMap::new();
    for (name, entries) in tree {
        let mut rows = Vec::new();
        for (rel, hash) in entries {
            let components: Vec<_> = rel.iter().map(|x| x.to_str().unwrap_or("")).collect();
            if components.is_empty() || !components.iter().all(|x| files::component(x)) {
                return Err("Bad staged relative path".into());
            }
            rows.push(json!([components.join("/"), hash]));
        }
        plan.insert(
            name,
            json!({"had_old": root.join(name).try_exists()?, "files": rows}),
        );
    }
    let mut tmp = tempfile::NamedTempFile::new_in(shared)?;
    serde_json::to_writer(&mut tmp, &json!({"schema": 1, "plan": plan}))?;
    tmp.flush()?;
    if tmp.as_file().metadata()?.len() > MAX_JOURNAL {
        return Err("Recovery journal exceeds limit".into());
    }
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(shared.join(JOURNAL))?.sync_all()?;
    Ok(())
}

pub fn has_journal(shared: &Path) -> bool {
    shared.join(JOURNAL).is_file()
}

pub fn complete(shared: &Path) -> R<()> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(shared.join(DONE))?
        .sync_all()?;
    Ok(())
}

struct Action {
    name: String,
    keep_new: bool,
    put_old_back: bool,
}

fn checked_dir(p: &Path) -> R<bool> {
    let metadata = match fs::symlink_metadata(p) {
        Ok(value) => value,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err.into()),
    };
    if !metadata.is_dir() || files::reparse(p)? {
        return Err("Recovery encountered an unexpected entry or link".into());
    }
    Ok(true)
}

fn match_new(target: &Path, hashes: &BTreeMap<PathBuf, String>) -> R<bool> {
    let mut count = 0usize;
    for entry in WalkDir::new(target).follow_links(false) {
        let entry = entry?;
        if files::reparse(entry.path())? {
            return Ok(false);
        }
        if entry.file_type().is_dir() {
            continue;
        }
        if !entry.file_type().is_file() {
            return Ok(false);
        }
        let rel = entry.path().strip_prefix(target)?;
        let Some(hash) = hashes.get(rel) else {
            return Ok(false);
        };
        if &files::hash(entry.path())? != hash {
            return Ok(false);
        }
        count += 1;
    }
    Ok(count == hashes.len())
}

fn actions(root: &Path, shared: &Path) -> R<Vec<Action>> {
    let journal = shared.join(JOURNAL);
    if !journal.is_file() || files::reparse(&journal)? {
        return Err("No readable transaction journal; preserve the recovery directory".into());
    }
    let mut raw = Vec::new();
    File::open(journal)?
        .take(MAX_JOURNAL + 1)
        .read_to_end(&mut raw)?;
    if raw.len() as u64 > MAX_JOURNAL {
        return Err("Recovery journal exceeds limit".into());
    }
    let v: Value = serde_json::from_slice(&raw)?;
    if v["schema"] != 1 {
        return Err("Unsupported recovery journal".into());
    }
    let staged = shared.join("prets");
    let saved = shared.join("anciens");
    if !checked_dir(&staged)? || !checked_dir(&saved)? {
        return Err("Recovery directories incomplete; preserve the existing backup".into());
    }
    let plan = v["plan"].as_object().ok_or("Unknown recovery plan")?;
    let mut actions = Vec::new();
    for (name, module) in plan {
        if !files::component(name) {
            return Err("Invalid recovery module".into());
        }
        let had_old = module["had_old"]
            .as_bool()
            .ok_or("Invalid prior module state")?;
        let mut hashes = BTreeMap::new();
        for row in module["files"]
            .as_array()
            .ok_or("Invalid module contents")?
        {
            let p = row[0].as_str().ok_or("Invalid journal path")?;
            let h = row[1].as_str().ok_or("Invalid journal digest")?;
            if p.split('/').count() > 31
                || !p.split('/').all(files::component)
                || h.len() != 64
                || !h.bytes().all(|x| x.is_ascii_hexdigit())
                || hashes.insert(PathBuf::from(p), h.to_string()).is_some()
            {
                return Err("Invalid or duplicate journal entry".into());
            }
        }
        if hashes.is_empty() {
            return Err("Empty module journal".into());
        }
        let dst = root.join(name);
        let local = checked_dir(&dst)?;
        let old = checked_dir(&saved.join(name))?;
        let ready = checked_dir(&staged.join(name))?;
        // Existing original with no staged copy and no saved copy is ambiguous.
        // If the original is now in an archive, the only removable live data is an exact new module.
        let keep_new = local && !ready && (old || !had_old);
        if old && !had_old
            || (!local && !old && had_old)
            || (local && ready && (old || !had_old))
            || (local && !ready && !old && had_old)
            || (keep_new && !match_new(&dst, &hashes)?)
        {
            return Err(format!("Ambiguous or changed addon: {name}. Nothing restored.").into());
        }
        actions.push(Action {
            name: name.clone(),
            keep_new,
            put_old_back: old,
        });
    }
    Ok(actions)
}

pub fn recover(root: &Path, apply: bool) -> R<Value> {
    let shared = dir(root)?;
    if !shared.try_exists()? {
        return Ok(json!({"status":"clean","addons":[]}));
    }
    let guard = lock(&shared, false)?;
    let committed = shared.join(DONE).try_exists()?;
    let plan = if committed {
        Vec::new()
    } else {
        actions(root, &shared)?
    };
    let addons: Vec<_> = plan.iter()
        .map(|a| json!({"module": a.name, "preserve_new": a.keep_new, "restore_old": a.put_old_back}))
        .collect();
    if !apply {
        return Ok(
            json!({"status": if committed {"completed_cleanup_pending"} else {"recovery_available"}, "addons":addons}),
        );
    }
    if !committed {
        for a in &plan {
            if a.keep_new {
                fs::rename(root.join(&a.name), shared.join("prets").join(&a.name))?;
            }
            if a.put_old_back {
                fs::rename(shared.join("anciens").join(&a.name), root.join(&a.name))?;
            }
        }
        complete(&shared)?;
    }
    drop(guard);
    // Move rather than delete the recovered working files. Existing backup ZIPs are untouched.
    let archive = tempfile::Builder::new()
        .prefix("Addons-Recovery-")
        .tempdir_in(shared.parent().unwrap())?;
    fs::rename(&shared, archive.path().join("transaction"))?;
    let saved_work = archive.keep();
    Ok(json!({"status":"recovered","addons":addons,"preserved_in":saved_work}))
}
