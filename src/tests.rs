use super::*;
use std::io::Read;
fn fixture(root: &Path, k: &str, v: &str, fields: &str) {
    let dir = root.join(k);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(format!("{k}.toc")),
        format!("## Interface: 16001\n## Version: {v}\n## Author: Test\n{fields}"),
    )
    .unwrap();
    fs::write(dir.join("main.lua"), v).unwrap();
}
fn archive(p: &Path, entries: &[(&str, &str)]) {
    let mut z = zip::ZipWriter::new(fs::File::create(p).unwrap());
    for (n, s) in entries {
        z.start_file(*n, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(s.as_bytes()).unwrap();
    }
    z.finish().unwrap();
}
#[test]
fn detect_four_sources_and_ignore_blizzard() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(),"!New Project","1","## X-Curse-Project-ID: 321\n## X-Wago-ID: abcD1234\n## X-WoWI-ID: 99\n## X-GitHub: Team/Addon\n");
    fixture(t.path(), "Blizzard_Test", "1", "");
    let inv = inventory::scan(t.path(), "16001", &BTreeMap::new()).unwrap();
    assert_eq!(inv.rec.len(), 1);
    assert_eq!(inv.refs["!New Project"].len(), 4);
    assert_eq!(
        inv.refs["!New Project"][0],
        ("github".into(), "team/addon".into())
    );
}
#[test]
fn prefer_forever_toc() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(), "Demo", "1", "");
    fs::write(
        t.path().join("Demo/Demo_Forever.toc"),
        "## Interface-Forever: 16001\n## Version: 2",
    )
    .unwrap();
    let rec = inventory::manifest(&t.path().join("Demo"), "Demo", "16001").unwrap();
    assert!(rec.ok);
    assert_eq!(rec.v, "2")
}
#[test]
fn manual_mapping_wins() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(), "New", "1", "## X-Curse-Project-ID: 12");
    let p = t.path().join("sources.json");
    fs::write(&p, r#"{"New":"github:Team/Fork"}"#).unwrap();
    let v = inventory::scan(t.path(), "16001", &associations(&p, true).unwrap()).unwrap();
    assert_eq!(v.refs["New"], [("github".into(), "team/fork".into())]);
}
#[test]
fn ambiguous_source_left_unmodified() {
    let t = tempfile::tempdir().unwrap();
    fixture(
        t.path(),
        "Demo",
        "1",
        "## X-GitHub: org/a\n## X-Source: https://github.com/org/b",
    );
    let v = inventory::scan(t.path(), "16001", &BTreeMap::new()).unwrap();
    assert!(v.err.contains_key("Demo"));
    assert!(!v.refs.contains_key("Demo"));
}
#[test]
fn proof_detects_modified_code() {
    let t = tempfile::tempdir().unwrap();
    fixture(t.path(), "Demo", "1", "");
    let p = t.path().join("release.zip");
    archive(
        &p,
        &[
            (
                "Demo/Demo.toc",
                "## Interface: 16001\n## Version: 1\n## Author: Test\n",
            ),
            ("Demo/main.lua", "1"),
        ],
    );
    let d = t.path().join("Demo");
    assert!(files::identical(&p, &d).unwrap());
    fs::write(d.join("main.lua"), "2").unwrap();
    assert!(!files::identical(&p, &d).unwrap());
}
#[test]
fn archive_skips_unrelated_modules() {
    let t = tempfile::tempdir().unwrap();
    let arc = t.path().join("mod.zip");
    archive(
        &arc,
        &[
            ("Demo/Demo.toc", "## Interface: 16001\n## Version: 2"),
            ("Unrelated/main.lua", "do not install"),
        ],
    );
    let stage = t.path().join("stage");
    let m = files::unpack(&arc, "Demo", &stage, "16001", "2", |n| n == "Demo").unwrap();
    assert_eq!(m.len(), 1);
    assert!(!stage.join("Unrelated").exists());
}
#[test]
fn reject_wrong_interface_and_unwanted_file() {
    let t = tempfile::tempdir().unwrap();
    for (i, entries) in [
        vec![("Demo/Demo.toc", "## Interface: 120200\n## Version: 2")],
        vec![
            ("Demo/Demo.toc", "## Interface: 16001\n## Version: 2"),
            ("Demo/run.exe", "no"),
        ],
    ]
    .iter()
    .enumerate()
    {
        let arc = t.path().join(format!("{i}.zip"));
        archive(&arc, entries);
        assert!(files::unpack(
            &arc,
            "Demo",
            &t.path().join(format!("stage{i}")),
            "16001",
            "2",
            |n| n == "Demo"
        )
        .is_err())
    }
}
#[test]
fn reject_unsafe_names() {
    for s in [
        "..",
        "COM1",
        "NUL.txt",
        "dir/sub",
        "demo:other",
        "bad.",
        "LPT¹",
    ] {
        assert!(!files::component(s))
    }
    assert!(files::component("!My Addon"))
}
#[test]
fn missing_dependency_aborts_preflight() {
    let t = tempfile::tempdir().unwrap();
    let stage = t.path().join("stage");
    let root = t.path().join("AddOns");
    fixture(&stage, "Demo", "2", "## RequiredDeps: Other");
    let tree = files::Tree::from([("Demo".into(), BTreeMap::new())]);
    assert!(files::dependencies(&stage, &root, &tree, "16001").is_err());
    fixture(&root, "Other", "1", "");
    assert!(files::dependencies(&stage, &root, &tree, "16001").is_ok());
}
#[test]
fn rollback_restores_old_files_removes_new_module_and_preserves_backup() {
    let t = tempfile::tempdir().unwrap();
    let (root, stage, old) = (
        t.path().join("AddOns"),
        t.path().join("stage"),
        t.path().join("old"),
    );
    fs::create_dir(&old).unwrap();
    fixture(&root, "Demo", "old", "");
    fixture(&stage, "Demo", "new", "");
    fixture(&stage, "Added", "new", "");
    let tree = files::Tree::from([
        (
            "Demo".into(),
            BTreeMap::from([(PathBuf::from("main.lua"), "not the expected hash".into())]),
        ),
        ("Added".into(), BTreeMap::new()),
    ]);
    let backup = files::backup(&root, &tree, &t.path().join("copies")).unwrap();
    assert!(files::swap(&root, &stage, &old, &tree, || {}).is_err());
    assert_eq!(fs::read(root.join("Demo/main.lua")).unwrap(), b"old");
    assert!(!root.join("Added").exists());
    let mut z = zip::ZipArchive::new(fs::File::open(backup).unwrap()).unwrap();
    let mut b = String::new();
    z.by_name("AddOns/Demo/main.lua")
        .unwrap()
        .read_to_string(&mut b)
        .unwrap();
    assert_eq!(b, "old");
}
#[test]
fn game_info_uses_active_forever_row() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("_forever_/Interface/AddOns");
    fs::create_dir_all(&root).unwrap();
    fs::write(
        t.path().join(".build.info"),
        "Product!STRING:0|Active!DEC:1|Version!STRING:0\nwow|1|12.1.1.50\nwowf|1|1.60.1.25\n",
    )
    .unwrap();
    assert_eq!(
        ui::game_info(&root).unwrap(),
        ("1.60.1".into(), "16001".into())
    );
}
#[test]
fn all_translations_have_identical_fields() {
    let maps = [
        include_str!("../locales/en.json"),
        include_str!("../locales/fr.json"),
        include_str!("../locales/de.json"),
        include_str!("../locales/es.json"),
    ]
    .map(|s| serde_json::from_str::<BTreeMap<String, String>>(s).unwrap());
    let placeholders = regex::Regex::new(r"\{[0-9]+\}").unwrap();
    for m in &maps {
        assert_eq!(
            m.keys().collect::<Vec<_>>(),
            maps[0].keys().collect::<Vec<_>>()
        );
        for (k, v) in m {
            assert!(!v.is_empty());
            let shape = |s: &str| {
                let mut p = placeholders
                    .find_iter(s)
                    .map(|x| x.as_str().to_string())
                    .collect::<Vec<_>>();
                p.sort();
                p
            };
            assert_eq!(shape(v), shape(&maps[0][k]), "{k}");
        }
    }
}

#[test]
fn game_guard_targets_only_the_running_installation() {
    // The test child is a copy of this test binary in an isolated game folder.
    if let Some(marker) = env::var_os("WOW_UPDATER_TEST_GAME") {
        let marker = PathBuf::from(marker);
        fs::write(&marker, b"ready").unwrap();
        for _ in 0..200 {
            if !marker.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("A/_forever_/Interface/AddOns");
    let b = tmp.path().join("B/_forever_/Interface/AddOns");
    fs::create_dir_all(&a).unwrap();
    fs::create_dir_all(&b).unwrap();
    let exe = a.ancestors().nth(2).unwrap().join("Wow.exe");
    fs::copy(env::current_exe().unwrap(), &exe).unwrap();
    let marker = tmp.path().join("ready");
    let mut child = std::process::Command::new(&exe)
        .args([
            "--exact",
            "tests::game_guard_targets_only_the_running_installation",
        ])
        .env("WOW_UPDATER_TEST_GAME", &marker)
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if marker.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let running = marker.is_file();
    let block = ui::game_closed(&a).is_err();
    let other = ui::game_closed(&b).is_ok();
    if running {
        fs::remove_file(marker).unwrap()
    }
    assert!(child.wait().unwrap().success() && running && block && other);
}

#[test]
fn old_polestar_manifest_and_new_profile_keep_the_same_bundle_owner() {
    let tmp = tempfile::tempdir().unwrap();
    for name in ["Polestar", "Polestar_Nav"] {
        let dir = tmp.path().join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(format!("{name}.toc")),"## Author: Polestar\n## Interface: 16001\n## Version: 0.4.5\n## X-Website: https://github.com/fitzforge/polestar").unwrap();
    }
    let inv = inventory::scan(tmp.path(), "16001", &BTreeMap::new()).unwrap();
    assert_eq!(
        inventory::profile("Polestar", &inv.rec["Polestar"]).as_ref(),
        inv.refs["Polestar"].first()
    );
    assert_eq!(inv.group["Polestar_Nav"], "Polestar");
}

fn recovery_fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("_forever_").join("Interface").join("AddOns");
    fixture(&root, "Example", "old", "");
    let shared = recovery::dir(&root).unwrap();
    let guard_root = t.path().join("_forever_").join("WTF");
    fs::create_dir(&guard_root).unwrap();
    fs::write(guard_root.join("save"), "untouched").unwrap();
    fixture(&shared.join("prets"), "Example", "new", "");
    fs::create_dir(shared.join("anciens")).unwrap();
    drop(recovery::lock(&shared, true).unwrap());
    let entries = ["main.lua", "Example.toc"].into_iter().map(|file| {
        (PathBuf::from(file), files::hash(&shared.join("prets/Example").join(file)).unwrap())
    }).collect();
    recovery::record(&root, &shared, &BTreeMap::from([("Example".into(), entries)])).unwrap();
    (t, root, shared)
}

#[test]
fn recovery_accepts_each_interrupted_rename_boundary() {
    for interrupted_after in 0..3 {
        let (_temp, root, shared) = recovery_fixture();
        let live = root.join("Example");
        if interrupted_after > 0 { fs::rename(&live, shared.join("anciens/Example")).unwrap(); }
        if interrupted_after > 1 { fs::rename(shared.join("prets/Example"), &live).unwrap(); }
        let before = fs::read(shared.join("transaction.json")).unwrap();
        let preview = recovery::recover(&root, false).unwrap();
        assert_eq!(preview["status"], "recovery_available");
        assert_eq!(preview["addons"][0]["restore_old"], interrupted_after > 0);
        assert_eq!(preview["addons"][0]["preserve_new"], interrupted_after > 1);
        assert_eq!(fs::read(shared.join("transaction.json")).unwrap(), before);
        let restored = recovery::recover(&root, true).unwrap();
        assert_eq!(restored["status"], "recovered");
        assert_eq!(fs::read_to_string(live.join("main.lua")).unwrap(), "old");
        assert!(!shared.exists());
        assert_eq!(fs::read_to_string(root.ancestors().nth(2).unwrap().join("WTF/save")).unwrap(), "untouched");
        let preserved = PathBuf::from(restored["preserved_in"].as_str().unwrap());
        assert_eq!(fs::read_to_string(preserved.join("transaction/prets/Example/main.lua")).unwrap(), "new");
        assert_eq!(recovery::recover(&root, false).unwrap()["status"], "clean");
    }
}

#[test]
fn recovery_refuses_modified_installed_addon_and_active_lock() {
    let (_temp, root, shared) = recovery_fixture();
    let live = root.join("Example");
    let held = recovery::lock(&shared, false).unwrap();
    assert!(recovery::recover(&root, false).is_err());
    drop(held);
    fs::rename(&live, shared.join("anciens/Example")).unwrap();
    fs::rename(shared.join("prets/Example"), &live).unwrap();
    fs::write(live.join("extra.txt"), "personal edit").unwrap();
    assert!(recovery::recover(&root, true).is_err());
    assert_eq!(fs::read_to_string(live.join("extra.txt")).unwrap(), "personal edit");
    assert_eq!(fs::read_to_string(shared.join("anciens/Example/main.lua")).unwrap(), "old");
}

#[test]
fn recovery_preserves_a_fully_completed_update_if_cleanup_was_interrupted() {
    let (_temp, root, shared) = recovery_fixture();
    let live = root.join("Example");
    fs::rename(&live, shared.join("anciens/Example")).unwrap();
    fs::rename(shared.join("prets/Example"), &live).unwrap();
    recovery::complete(&shared).unwrap();
    assert_eq!(recovery::recover(&root, false).unwrap()["status"], "completed_cleanup_pending");
    recovery::recover(&root, true).unwrap();
    assert_eq!(fs::read_to_string(live.join("main.lua")).unwrap(), "new");
}

#[test]
fn recovery_preserves_unjournaled_legacy_directory() {
    let (_temp, root, shared) = recovery_fixture();
    fs::remove_file(shared.join("transaction.json")).unwrap();
    assert!(recovery::recover(&root, true).is_err());
    assert_eq!(fs::read_to_string(root.join("Example/main.lua")).unwrap(), "old");
    assert!(shared.is_dir());
}
