use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
type Pair = (String, String);
macro_rules! tr {($key:expr $(,$arg:expr)* $(,)?)=>{crate::ui::text($key,&[$(($arg).to_string()),*])}}
macro_rules! ensure {($ok:expr,$key:expr $(,$arg:expr)* $(,)?)=>{if !($ok){return Err(tr!($key $(,$arg)*).into())}}}
mod files;
mod inventory;
mod progress;
mod recovery;
mod sources;
use progress::Progress;
mod ui;
use rayon::prelude::*;
const VERSION: &str = env!("CARGO_PKG_VERSION");
#[derive(Default)]
struct Args {
    check: bool,
    recovery: Option<bool>,
    root: Option<PathBuf>,
    backup: Option<PathBuf>,
    sources: Option<PathBuf>,
}
fn args(v: &[String]) -> R<Option<Args>> {
    let mut a = Args::default();
    let mut it = v.iter();
    while let Some(arg) = it.next() {
        let (f, val) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        match f {
            "--version" if val.is_none() => {
                println!("WoW Forever Addon Updater {VERSION}");
                return Ok(None);
            }
            "--help" | "-h" if val.is_none() => {
                ui::help();
                return Ok(None);
            }
            "--check" if val.is_none() => a.check = true,
            "--recovery-status" | "--restore-interrupted" if val.is_none() && a.recovery.is_none() => a.recovery = Some(f == "--restore-interrupted"),
            "--addons-dir" | "--backup-dir" | "--sources" | "--lang" => {
                let v = val
                    .or_else(|| it.next().map(String::as_str))
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| tr!("arg_bad"))?;
                match f {
                    "--addons-dir" => a.root = Some(v.into()),
                    "--backup-dir" => a.backup = Some(v.into()),
                    "--sources" => a.sources = Some(v.into()),
                    _ => ensure!(["auto", "en", "fr", "de", "es"].contains(&v), "arg_bad"),
                }
            }
            _ => return Err(tr!("arg_bad").into()),
        }
    }
    Ok(Some(a))
}
fn associations(p: &Path, explicit: bool) -> R<BTreeMap<String, Pair>> {
    if !p.try_exists()? {
        ensure!(!explicit, "missing_config");
        return Ok(BTreeMap::new());
    }
    let t = fs::read_to_string(p)?;
    let j: serde_json::Value =
        serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|_| tr!("bad_json"))?;
    let obj = j.as_object().ok_or_else(|| tr!("bad_json"))?;
    let mut result = BTreeMap::new();
    for (k, v) in obj {
        ensure!(files::component(k), "bad_association", k);
        let (p, id) = v
            .as_str()
            .and_then(|s| s.split_once(':'))
            .ok_or_else(|| tr!("bad_association", k))?;
        result.insert(k.clone(), inventory::source(p, id)?);
    }
    Ok(result)
}
fn bundled(k: &str, n: &str) -> bool {
    match k {
        "Polestar" => n.strip_prefix("Polestar_").is_some_and(|s| {
            !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        }),
        "DBM-Core" => ["DBM-GUI", "DBM-StatusBarTimers", "DBM-VPVEM"].contains(&n),
        "DBM-Party-Forever" => n == "DBM-Party-Vanilla",
        _ => false,
    }
}
fn apply(
    root: &Path,
    iface: &str,
    out: &Path,
    inv: &inventory::Inventory,
    updates: &BTreeMap<String, sources::Decision>,
    progress: &Progress,
) -> R<()> {
    progress.stage(3, "progress_prepare", Some(updates.len()));
    ui::game_closed(root)?;
    let shared = recovery::dir(root)?;
    if let Err(e) = fs::create_dir(&shared) {
        if e.kind() == io::ErrorKind::AlreadyExists {
            return Err(tr!("lock", shared.display()).into());
        }
        return Err(e.into());
    }
    let guard = recovery::lock(&shared, true)?;
    let stage = shared.join("prets");
    let old = shared.join("anciens");
    let result = (|| -> R<()> {
        fs::create_dir(&stage)?;
        let mut tree = files::Tree::new();
        for (k, d) in updates {
            let known = inventory::profile(k, &inv.rec[k]).as_ref() == Some(&d.source);
            let include = |n: &str| {
                n == k
                    || (known
                        && bundled(k, n)
                        && (inv.group.get(n) == Some(k) || !root.join(n).exists()))
            };
            let arc = d.arc.as_ref().ok_or_else(|| tr!("download_incomplete"))?;
            let pack = files::unpack(arc, k, &stage, iface, &d.v, include)?;
            for (n, m) in pack {
                ensure!(tree.insert(n, m).is_none(), "overlap")
            }
            progress.tick();
        }
        files::dependencies(&stage, root, &tree, iface)?;
        ui::game_closed(root)?;
        for k in updates.keys() {
            let rec = inventory::manifest(&root.join(k), k, iface)?;
            ensure!(rec.v == inv.rec[k].v, "local_detail", k)
        }
        progress.stage(4, "progress_backup", None);
        let backup = files::backup(root, &tree, out)?;
        progress.report(format!("{} {}", tr!("verified_backup"), backup.display()));
        ui::game_closed(root)?;
        fs::create_dir(&old)?;
        progress.stage(5, "progress_install", Some(tree.len()));
        recovery::record(root, &shared, &tree)?;
        files::swap(root, &stage, &old, &tree, || progress.tick())?;
        recovery::complete(&shared)

    })();
    drop(guard);
    if let Err(e) = result {
        if recovery::has_journal(&shared) || (old.is_dir() && fs::read_dir(&old)?.next().is_some()) {
            progress.report(tr!("recovered", shared.display()))
        } else {
            files::cleanup(&shared, root)?
        }
        return Err(e);
    }
    files::cleanup(&shared, root)
}
fn run(a: Args) -> R<bool> {
    if let Some(apply) = a.recovery {
        ensure!(!a.check && a.root.is_some() && a.backup.is_none() && a.sources.is_none(), "arg_bad");
        let root = ui::locate(a.root)?.canonicalize()?;
        ui::game_info(&root)?;
        if apply { ui::game_closed(&root)?; }
        println!("{}", serde_json::to_string_pretty(&recovery::recover(&root, apply)?)?);
        return Ok(true);
    }
    let progress = Progress::new(a.check);
    progress.stage(1, "progress_scan", None);
    let root = ui::locate(a.root)?;
    let (game, iface) = ui::game_info(&root)?;
    let exe = env::current_exe()?;
    let here = exe.parent().unwrap();
    let out = files::projected(&std::path::absolute(
        a.backup
            .unwrap_or_else(|| here.join("Sauvegardes WoW Forever")),
    )?)?;
    ensure!(
        !out.starts_with(root.ancestors().nth(2).unwrap().canonicalize()?),
        "backup_location"
    );
    let explicit = a.sources.is_some();
    let mapping = associations(
        &a.sources.unwrap_or_else(|| here.join("sources.json")),
        explicit,
    )?;
    progress.report(format!("WoW Forever {game} | {}", root.display()));
    let inv = inventory::scan(&root, &iface, &mapping)?;
    let mut err = inv.err.clone();
    let client = sources::Client::new()?;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(5).build()?;
    progress.stage(2, "progress_check", Some(inv.refs.len()));
    let decisions = pool.install(|| {
        inv.refs
            .par_iter()
            .map(|(k, refs)| {
                let result = client.inspect(k, &inv.rec[k], refs, &root, &game, &iface, |start| {
                    progress.download(k, start)
                });
                progress.tick();
                (k.clone(), result)
            })
            .collect::<Vec<_>>()
    });
    let mut updates = BTreeMap::new();
    for (k, res) in decisions {
        match res {
            Err(e) => {
                err.insert(k, e.to_string());
            }
            Ok(d) => {
                let extra = if d.state == "update" {
                    format!(" → {}", d.v)
                } else {
                    String::new()
                };
                progress.report(format!(
                    "  {:26} {}  {}{} [{}]",
                    ui::text(d.state, &[]),
                    k,
                    inv.rec[&k].v,
                    extra,
                    sources::label(&d.source.0)
                ));
                if d.state == "update" {
                    updates.insert(k, d);
                }
            }
        }
    }
    for (a, b) in [("Questie", "QuestieDB"), ("DBM-Core", "DBM-Party-Forever")] {
        for (bad, other) in [(a, b), (b, a)] {
            if err.contains_key(bad) && updates.remove(other).is_some() {
                err.insert(other.into(), tr!("deferred", bad));
            }
        }
    }
    for (k, e) in &err {
        progress.report(format!("  {} {k} - {e}", tr!("unchecked")))
    }
    let mut done = 0;
    if !a.check && !updates.is_empty() {
        apply(&root, &iface, &out, &inv, &updates, &progress)?;
        done = updates.len()
    }
    progress.finish();
    let count = inv.refs.len() + err.keys().filter(|k| !inv.refs.contains_key(*k)).count();
    println!(
        "\n{}",
        tr!("summary", count, inv.group.len(), done, err.len())
    );
    if a.check {
        println!("{}", tr!("check_only", updates.len()))
    } else if done > 0 {
        println!("{}", tr!("done"))
    } else if err.is_empty() {
        println!("{}", tr!("nothing"))
    }
    Ok(err.is_empty())
}
fn main() -> ExitCode {
    let v = env::args().skip(1).collect::<Vec<_>>();
    ui::configure(&v);
    let code = match args(&v) {
        Ok(None) => 0,
        Err(e) => {
            eprintln!("{e}");
            2
        }
        Ok(Some(a)) => match run(a) {
            Ok(true) => 0,
            Ok(false) => 1,
            Err(e) => {
                eprintln!("{} — {e}", tr!("stopped"));
                1
            }
        },
    };
    if v.is_empty() && io::stdin().is_terminal() {
        print!("\n{} ", tr!("pause"));
        let _ = io::stdout().flush();
        let _ = io::stdin().read_line(&mut String::new());
    }
    ExitCode::from(code)
}
#[cfg(test)]
mod tests;
