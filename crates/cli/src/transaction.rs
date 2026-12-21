// SPDX-License-Identifier: MIT OR Apache-2.0
//! Phase 27 local CLI transactions (Bryan Maynard's direction; original ChatGPT implementation).
//! See PROVENANCE.md, Phase 27. Hosts reserve `.legion-transaction` exclusively
//! and authorize recovery of the four fixed slots. Requires a trusted, stable
//! local Unix directory, cooperating writers, atomic rename and directory fsync.
//! This is crash recovery, not authentication against a hostile filesystem.
#![deny(warnings, missing_docs)]

use std::collections::BTreeMap;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path};

type Files = BTreeMap<String, String>;
type Outcome<T> = Result<T, &'static str>;
const NAMES: [&str; 4] = ["Game.legion", "scene.legion", "Game.lock", "Decisions.lap"];
const JOURNAL: &str = ".legion-transaction";
const LIMIT: usize = 4 * 1024 * 1024;
const INVALID: &str = "invalid transaction journal";
const PENDING: &str = "explicit transaction recovery required";
const STALE: &str = "stale transaction input";
const IO: &str = "transaction filesystem error";

fn io<T>(result: std::io::Result<T>) -> Outcome<T> {
  result.map_err(|_| IO)
}

fn inspect(path: &Path) -> Outcome<Option<Metadata>> {
  match fs::symlink_metadata(path) {
    Ok(meta) if meta.is_symlink() => Err("symlink blocked"),
    Ok(meta) => Ok(Some(meta)),
    Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
    Err(_) => Err(IO),
  }
}

fn lock(root: &Path) -> Outcome<File> {
  let mut prefix = std::path::PathBuf::new();
  for part in root.components() {
    if part == Component::ParentDir { return Err("invalid project directory"); }
    prefix.push(part);
    if !inspect(&prefix)?.is_some_and(|m| m.is_dir()) {
      return Err("invalid project directory");
    }
  }
  let dir = io(File::open(root))?;
  dir.try_lock().map_err(|_| "project busy or locking unavailable")?;
  Ok(dir)
}

fn clean(root: &Path) -> Outcome<()> {
  if inspect(&root.join(JOURNAL))?.is_some() { return Err(PENDING); }
  Ok(())
}

fn regular(path: &Path) -> Outcome<Metadata> {
  inspect(path)?.filter(|m| m.is_file() && m.nlink() == 1)
    .ok_or("expected existing unaliased regular file")
}

fn load(path: &Path, limit: usize) -> Outcome<(String, Metadata)> {
  let expected = regular(path)?;
  let file = io(File::open(path))?;
  let meta = io(file.metadata())?;
  if (meta.dev(), meta.ino()) != (expected.dev(), expected.ino()) { return Err(STALE); }
  if meta.len() > limit as u64 { return Err("file byte limit"); }
  let mut text = String::new();
  file.take(limit as u64 + 1).read_to_string(&mut text).map_err(|_| "cannot read UTF-8 file")?;
  if text.len() > limit { return Err("file byte limit"); }
  Ok((text, meta))
}

/// Hold the cooperating writer lock across all slots, including the absence of history.
pub(crate) fn snapshot(root: &Path) -> Outcome<Files> {
  let _guard = lock(root)?;
  clean(root)?;
  let mut files = Files::new();
  for name in NAMES {
    let path = root.join(name);
    if name == "Decisions.lap" && inspect(&path)?.is_none() { continue; }
    files.insert(name.into(), load(&path, LIMIT)?.0);
  }
  Ok(files)
}

#[cfg(test)]
fn read(root: &Path, name: &str) -> Outcome<String> {
  if !NAMES.contains(&name) { return Err("unauthorized file"); }
  snapshot(root)?.remove(name).ok_or("missing file")
}

fn create(path: &Path, text: &str, mode: u32) -> Outcome<Metadata> {
  let mut f = io(OpenOptions::new().write(true).create_new(true).mode(0o600).open(path))?;
  io(f.write_all(text.as_bytes()))?;
  io(f.set_permissions(fs::Permissions::from_mode(mode)))?;
  io(f.sync_all())?;
  io(f.metadata())
}

// Accidental corruption check only. The host must protect the journal from forgery.
fn checksum(text: &str) -> u64 {
  text.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}

fn stamp(meta: &Metadata, text: &str) -> String {
  format!("{}:{}:{}:{}:{}", meta.dev(), meta.ino(), meta.mode(), text.len(), checksum(text))
}

fn matches(path: &Path, expected: &str) -> Outcome<bool> {
  let (text, meta) = load(path, LIMIT)?;
  Ok(stamp(&meta, &text) == expected)
}

fn header(dir: &File) -> Outcome<String> {
  let meta = io(dir.metadata())?;
  Ok(format!("LAP1 {} {}\n", meta.dev(), meta.ino()))
}

fn sync_pair(dir: &File, staging: &File) -> Outcome<()> {
  io(dir.sync_all())?;
  io(staging.sync_all())
}

// The synced rename itself records progress: the staged inode is either
// still in the journal or at its destination. No second counter can lag it.
fn finish(root: &Path, dir: &File, staging: &File) -> Outcome<()> {
  let journal = root.join(JOURNAL);
  io(fs::remove_file(journal.join("active")))?;
  io(staging.sync_all())?;
  checkpoint("retired")?;
  cleanup(root, dir)
}

const SCRATCH: [&str; 9] = ["pending", "old0", "new0", "old1", "new1", "old2", "new2", "old3", "new3"];

fn validate_entries(journal: &Path) -> Outcome<()> {
  for entry in io(fs::read_dir(journal))? {
    let name = io(entry)?.file_name();
    let name = name.to_str().ok_or(INVALID)?;
    if name != "active" && !SCRATCH.contains(&name) { return Err(INVALID); }
    regular(&journal.join(name))?;
  }
  Ok(())
}

fn cleanup(root: &Path, dir: &File) -> Outcome<()> {
  let journal = root.join(JOURNAL);
  for name in SCRATCH {
    let path = journal.join(name);
    if inspect(&path)?.is_some() {
      regular(&path)?;
      io(fs::remove_file(path))?;
    }
  }
  io(fs::remove_dir(journal))?;
  io(dir.sync_all())
}

fn check(root: &Path, expected: &Files) -> Outcome<()> {
  if !expected.contains_key("Decisions.lap") && inspect(&root.join("Decisions.lap"))?.is_some() { return Err(STALE); }
  for (name, text) in expected {
    if load(&root.join(name), LIMIT)?.0 != *text { return Err(STALE); }
  }
  Ok(())
}

/// Replace changed members of a complete approved snapshot. On interruption
/// leave the journal for explicit recovery; never retry a stale approval.
pub(crate) fn apply(root: &Path, before: &Files, after: &Files) -> Outcome<()> {
  use std::os::unix::fs::DirBuilderExt;
  if !(3..=4).contains(&before.len()) || before.keys().ne(after.keys())
    || !NAMES[..before.len()].iter().all(|name| before.contains_key(*name)) {
    return Err("invalid authorized file set");
  }
  if before.values().chain(after.values()).any(|s| s.len() > LIMIT) {
    return Err("file byte limit");
  }
  let dir = lock(root)?;
  clean(root)?;
  check(root, before)?;
  if before == after { return Ok(()); }
  let journal = root.join(JOURNAL);
  io(fs::DirBuilder::new().mode(0o700).create(&journal))?;
  io(dir.sync_all())?;
  let staging = io(File::open(&journal))?;
  let mut manifest = header(&dir)?;
  let mut changes = Vec::new();
  for (i, &name) in NAMES[..before.len()].iter().enumerate() {
    if before[name] == after[name] { continue; }
    let target = root.join(name);
    let (text, meta) = load(&target, LIMIT)?;
    if text != before[name] { return Err(STALE); }
    let mode = meta.mode() & 0o777;
    let old = create(&journal.join(format!("old{i}")), &text, mode)?;
    checkpoint("backup")?;
    let source = journal.join(format!("new{i}"));
    let new = create(&source, &after[name], mode)?;
    let original = stamp(&meta, &text);
    let replacement = stamp(&new, &after[name]);
    manifest.push_str(&format!("{i} {} {replacement}\n", stamp(&old, &text)));
    changes.push((name, source, target, original, replacement));
  }
  manifest.push_str(&checksum(&manifest).to_string());
  create(&journal.join("pending"), &manifest, 0o600)?;
  io(staging.sync_all())?;
  checkpoint("prepared")?;
  check(root, before)?;
  io(fs::rename(journal.join("pending"), journal.join("active")))?;
  io(staging.sync_all())?;
  checkpoint("active")?;
  let mut expected = before.clone();
  for (name, source, target, original, replacement) in changes {
    check(root, &expected)?;
    if !matches(&target, &original)? || !matches(&source, &replacement)? { return Err(STALE); }
    io(fs::rename(source, target))?;
    checkpoint("renamed")?;
    sync_pair(&dir, &staging)?;
    expected.insert(name.to_owned(), after[name].clone());
    checkpoint("synced")?;
  }
  check(root, after)?;
  finish(root, &dir, &staging)
}

/// Explicitly undo an interrupted publication or discard inactive staging.
/// Refuse unrelated changes and malformed records before restoring any file.
pub(crate) fn recover(root: &Path) -> Outcome<()> {
  let dir = lock(root)?;
  let journal = root.join(JOURNAL);
  let Some(meta) = inspect(&journal)? else { return Ok(()); };
  if !meta.is_dir() || meta.mode() & 0o077 != 0 { return Err(INVALID); }
  let staging = io(File::open(&journal))?;
  validate_entries(&journal)?;
  let active = journal.join("active");
  if inspect(&active)?.is_none() {
    io(staging.sync_all())?;
    return cleanup(root, &dir);
  }
  let (record, _) = load(&active, 4096)?;
  let (body, digest) = record.rsplit_once('\n').ok_or(INVALID)?;
  if checksum(&format!("{body}\n")).to_string() != digest { return Err(INVALID); }
  let rows = body.strip_prefix(&header(&dir)?).ok_or(INVALID)?;
  let mut restore = Vec::new();
  let mut next = 0;
  for row in rows.split('\n') {
    let mut fields = row.split(' ');
    let [Some(slot), Some(old), Some(new), None] = std::array::from_fn(|_| fields.next())
      else { return Err(INVALID); };
    let i = (next..NAMES.len()).find(|i| i.to_string() == slot).ok_or(INVALID)?;
    next = i + 1;
    let target = root.join(NAMES[i]);
    let backup = journal.join(format!("old{i}"));
    let source = journal.join(format!("new{i}"));
    let has_old = inspect(&backup)?.is_some();
    if has_old && !matches(&backup, old)? { return Err(INVALID); }
    if inspect(&source)?.is_some() {
      if !has_old || !matches(&source, new)? { return Err(INVALID); }
      // No publication for this slot. Leave even a concurrent manual edit alone.
      regular(&target)?;
    } else if has_old && matches(&target, new)? {
      restore.push((backup, target, new));
    } else if has_old || !matches(&target, old)? {
      return Err("recovery conflict");
    }

  }
  for (backup, target, new) in restore.into_iter().rev() {
    if !matches(&target, new)? { return Err("recovery conflict"); }
    io(fs::rename(backup, target))?;
    checkpoint("restored")?;
    sync_pair(&dir, &staging)?;
  }
  sync_pair(&dir, &staging)?;
  finish(root, &dir, &staging)
}

fn checkpoint(_phase: &str) -> Outcome<()> {
  #[cfg(test)]
  tests::fault(_phase)?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::cell::RefCell;
  use std::os::unix::fs::symlink;
  use std::path::PathBuf;
  use std::sync::atomic::{AtomicUsize, Ordering};

  type Hook = Box<dyn FnMut(&str) -> Outcome<()>>;
  thread_local! { static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) }; }

  pub(super) fn fault(phase: &str) -> Outcome<()> {
    HOOK.with_borrow_mut(|hook| match hook {
      Some(callback) => callback(phase),
      None => Ok(()),
    })
  }

  fn interrupt(at: &'static str, mut count: usize) {
    HOOK.set(Some(Box::new(move |phase| {
      if phase == at && count > 0 {
        count -= 1;
        if count == 0 { return Err("interrupted"); }
      }
      Ok(())
    })));
  }

  struct Project(PathBuf, Files, Files);

  impl Project {
    fn new(size: usize) -> Self {
      static ID: AtomicUsize = AtomicUsize::new(0);
      let base = std::env::current_exe().unwrap().canonicalize().unwrap();
      let path = base.parent().unwrap().join(format!("lap-test-{}-{}", std::process::id(), ID.fetch_add(1, Ordering::Relaxed)));
      fs::create_dir(&path).unwrap();
      let mut before = Files::new();
      let mut after = Files::new();
      for &name in &NAMES[..size] {
        let text = format!("# {name}\r\nλ\n");
        fs::write(path.join(name), &text).unwrap();
        before.insert(name.into(), text);
        after.insert(name.into(), format!("new {name}\n"));
      }
      Self(path, before, after)
    }
  }

  impl Drop for Project {
    fn drop(&mut self) {
      HOOK.set(None);
      fs::remove_dir_all(&self.0).unwrap();
    }
  }

  #[test]
  fn restart_at_each_boundary() {
    for (phase, count) in [("backup", 4), ("prepared", 1), ("active", 1), ("renamed", 4), ("synced", 4), ("retired", 1)] {
      for step in 1..=count {
        let Project(root, before, after) = &Project::new(4);
        interrupt(phase, step);
        assert_eq!(apply(root, before, after), Err("interrupted"));
        assert_eq!(read(root, NAMES[0]), Err(PENDING));
        assert_eq!(apply(root, before, after), Err(PENDING));
        recover(root).unwrap();
        recover(root).unwrap();
        check(root, if phase == "retired" { after } else { before }).unwrap();
        clean(root).unwrap();
      }
    }
  }

  #[test]
  fn rollback_can_itself_be_interrupted() {
    let Project(root, before, after) = &Project::new(3);
    interrupt("synced", 3);
    assert_eq!(apply(root, before, after), Err("interrupted"));
    for _ in 0..3 {
      interrupt("restored", 1);
      assert_eq!(recover(root), Err("interrupted"));
      assert_eq!(read(root, NAMES[1]), Err(PENDING));
    }
    recover(root).unwrap();
    check(root, before).unwrap();
    apply(root, before, after).unwrap();
    check(root, after).unwrap();
  }

  #[test]
  fn unchanged_dependency_edited_mid_publication() {
    let mut project = Project::new(4);
    project.2.insert(NAMES[2].into(), project.1[NAMES[2]].clone());
    let Project(root, before, after) = &project;
    let lockfile = root.join(NAMES[2]);
    HOOK.set(Some(Box::new(move |phase| {
      if phase == "synced" { fs::write(&lockfile, "manual").unwrap(); }
      Ok(())
    })));
    assert_eq!(apply(root, before, after), Err(STALE));
    recover(root).unwrap();
    assert_eq!(read(root, NAMES[2]).unwrap(), "manual");
    assert_eq!(read(root, NAMES[0]).unwrap(), before[NAMES[0]]);
    assert_eq!(apply(root, before, before), Err(STALE));
  }

  #[test]
  fn no_implicit_authority_or_aliases() {
    let Project(root, before, after) = &Project::new(3);
    for name in ["", "..", "../Game.lock", "./scene.legion", "/Game.lock", "GAME.LOCK", "foreign"] {
      assert_eq!(read(root, name), Err("unauthorized file"));
      let mut bad = before.clone();
      bad.insert(name.into(), String::new());
      assert_eq!(apply(root, &bad, &bad), Err("invalid authorized file set"));
      assert_eq!(apply(root, before, &bad), Err("invalid authorized file set"));
    }
    assert!(read(&root.join(".."), NAMES[0]).is_err());
    symlink(root, root.join("alias")).unwrap();
    assert_eq!(recover(&root.join("alias/")), Err("symlink blocked"));
    let target = root.join(NAMES[0]);
    fs::remove_file(&target).unwrap();
    assert!(apply(root, before, after).is_err());
    assert!(!target.exists());
    symlink(NAMES[1], &target).unwrap();
    assert_eq!(apply(root, before, after), Err("symlink blocked"));
    fs::remove_file(&target).unwrap();
    fs::hard_link(root.join(NAMES[1]), &target).unwrap();
    assert!(read(root, NAMES[0]).is_err());
    symlink(root, root.join(JOURNAL)).unwrap();
    assert_eq!(recover(root), Err("symlink blocked"));
  }

  #[test]
  fn fail_closed_before_any_rollback() {
    let Project(root, before, after) = &Project::new(3);
    interrupt("synced", 3);
    assert_eq!(apply(root, before, after), Err("interrupted"));
    let active = root.join(JOURNAL).join("active");
    let record = fs::read(&active).unwrap();
    let body = format!("{}../outside x y\n", header(&File::open(root).unwrap()).unwrap());
    fs::write(&active, format!("{body}{}", checksum(&body))).unwrap();
    assert_eq!(recover(root), Err(INVALID));
    fs::write(&active, &record[..record.len() - 1]).unwrap();
    assert_eq!(recover(root), Err(INVALID));
    fs::write(&active, record).unwrap();
    fs::write(root.join(NAMES[0]), "manual").unwrap();
    assert_eq!(recover(root), Err("recovery conflict"));
    assert_eq!(fs::read_to_string(root.join(NAMES[2])).unwrap(), after[NAMES[2]]);
    fs::write(root.join(NAMES[0]), &after[NAMES[0]]).unwrap();
    let backup = root.join(JOURNAL).join("old2");
    fs::write(&backup, "damaged").unwrap();
    assert_eq!(recover(root), Err(INVALID));
    fs::remove_file(&backup).unwrap();
    symlink(root.join(NAMES[0]), backup).unwrap();
    assert_eq!(recover(root), Err("symlink blocked"));
    check(root, after).unwrap();
  }

  #[test]
  fn exclusion_churn_and_unchanged_inodes() {
    let Project(root, before, _) = &Project::new(3);
    let guard = lock(root).unwrap();
    for _ in 0..128 {
      assert!(apply(root, before, before).is_err());
      assert!(read(root, NAMES[0]).is_err());
      assert!(recover(root).is_err());
    }
    drop(guard);
    let unchanged = root.join(NAMES[1]);
    let inode = regular(&unchanged).unwrap().ino();
    let mut current = before.clone();
    for i in 0..32 {
      let mut next = current.clone();
      next.insert(NAMES[0].into(), i.to_string());
      apply(root, &current, &next).unwrap();
      assert_eq!(snapshot(root).unwrap(), next);
      current = next;
    }
    assert_eq!(regular(&unchanged).unwrap().ino(), inode);
    assert_eq!(fs::read_dir(root).unwrap().count(), 3);
    check(root, &current).unwrap();
  }

  #[test]
  fn unknown_journal_content_blocks_cleanup() {
    let Project(root, before, after) = &Project::new(3);
    interrupt("prepared", 1);
    assert_eq!(apply(root, before, after), Err("interrupted"));
    let journal = root.join(JOURNAL);
    let unrelated = journal.join("notes");
    fs::write(&unrelated, "keep").unwrap();
    assert_eq!(recover(root), Err(INVALID));
    assert!(journal.join("pending").exists());
    assert_eq!(fs::read_to_string(&unrelated).unwrap(), "keep");
    fs::remove_file(unrelated).unwrap();
    recover(root).unwrap();
    check(root, before).unwrap();
  }

  #[test]
  fn bounded_utf8_and_proposals() {
    let Project(root, before, after) = &Project::new(3);
    let path = root.join(NAMES[0]);
    let mut large = after.clone();
    large.insert(NAMES[0].into(), "x".repeat(LIMIT + 1));
    assert_eq!(apply(root, before, &large), Err("file byte limit"));
    fs::write(&path, "x".repeat(LIMIT)).unwrap();
    assert_eq!(read(root, NAMES[0]).unwrap().len(), LIMIT);
    fs::write(&path, &large[NAMES[0]]).unwrap();
    assert_eq!(read(root, NAMES[0]), Err("file byte limit"));
    fs::write(&path, [255]).unwrap();
    assert_eq!(read(root, NAMES[0]), Err("cannot read UTF-8 file"));
  }
}
