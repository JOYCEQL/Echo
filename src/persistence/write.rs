//! Prepare durable temporary files, then publish in journal order. No target
//! changes until all the writes succeed. Old paths outlive their replacements.
use super::{Change, Transaction, check_version, hash, json, safe_path};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    thread,
};

pub(super) const JOURNAL: &str = ".echo/transaction.json";

struct Staged {
    path: PathBuf,
    published: bool,
}

impl Staged {
    fn write(target: &Path, bytes: &[u8]) -> Result<(fs::File, Self), String> {
        let parent = target.parent().ok_or("Missing parent directory")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let tmp = parent.join(format!(".echo-write-{}", crate::identity::uid()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| format!("{}: {e}", target.display()))?;
        let pending = Self {
            path: tmp,
            published: false,
        };
        if let Err(error) = file.write_all(bytes) {
            drop(file);
            return Err(format!("{}: {error}", target.display()));
        }
        Ok((file, pending))
    }

    fn publish(
        mut self,
        target: &Path,
        before: Option<u64>,
        replace: fn(&Path, &Path) -> std::io::Result<()>,
    ) -> Result<(), String> {
        // Preparing a batch can outlast an edit in another app.
        check_version(target, before)?;
        replace(&self.path, target).map_err(|e| e.to_string())?;
        self.published = true;
        Ok(())
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.published {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) fn atomic(path: &Path, bytes: &[u8], before: Option<u64>) -> Result<(), String> {
    let (file, staged) = Staged::write(path, bytes)?;
    let result = file.sync_all();
    drop(file);
    result.map_err(|e| e.to_string())?;
    staged.publish(path, before, crate::platform::replace_file)
}

struct FileWrite<'a> {
    path: &'a str,
    before: Option<u64>,
    bytes: &'a [u8],
}

// Only flushes run concurrently. Keep paths, content and every rename on the
// calling thread. Each writer owns at most four open files and three helpers.
const BATCH: usize = 4;
fn sync_files(files: &[fs::File]) -> Result<(), String> {
    debug_assert!(files.len() <= BATCH);
    let Some((first, rest)) = files.split_first() else {
        return Ok(());
    };
    thread::scope(|scope| {
        let mut jobs = Vec::with_capacity(rest.len());
        for file in rest {
            jobs.push(
                thread::Builder::new()
                    .spawn_scoped(scope, || file.sync_all())
                    .map_err(|e| e.to_string())?,
            );
        }
        first.sync_all().map_err(|e| e.to_string())?;
        for job in jobs {
            job.join()
                .map_err(|_| "File writer stopped")?
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

fn stage(root: &Path, writes: &[FileWrite<'_>]) -> Result<Vec<Staged>, String> {
    let mut staged = Vec::with_capacity(writes.len());
    let mut files = Vec::with_capacity(BATCH);
    for group in writes.chunks(BATCH) {
        for w in group {
            let (file, pending) = Staged::write(&safe_path(root, w.path)?, w.bytes)?;
            files.push(file);
            staged.push(pending);
        }
        sync_files(&files)?;
        files.clear();
    }
    Ok(staged)
}

// During a batch macOS directory syncs happen at the phase boundaries.
// Windows commits each replacement with MOVEFILE_WRITE_THROUGH.
#[cfg(target_os = "macos")]
fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to)
}
#[cfg(target_os = "windows")]
use crate::platform::replace_file as replace;

/// Only the two bundled images. An existing file always belongs to the user.
pub(super) fn install_builtin_images(root: &Path) -> Result<(), String> {
    let mut writes = Vec::new();
    for (path, bytes) in [
        (
            "images/echo-architecture.png",
            include_bytes!("../../assets/architecture.png").as_slice(),
        ),
        (
            "images/echo-handwritten.png",
            include_bytes!("../../assets/handwritten.png").as_slice(),
        ),
    ] {
        if !safe_path(root, path)?
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            writes.push(FileWrite {
                path,
                before: None,
                bytes,
            });
        }
    }
    if writes.is_empty() {
        return Ok(());
    }
    for (file, write) in stage(root, &writes)?.into_iter().zip(writes) {
        file.publish(&safe_path(root, write.path)?, None, replace)?;
    }
    #[cfg(target_os = "macos")]
    sync_directory(&safe_path(root, "images")?)?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn sync_directory(dir: &Path) -> Result<(), String> {
    fs::File::open(dir)
        .and_then(|f| f.sync_all())
        .map_err(|e| format!("{}: {e}", dir.display()))
}

impl Transaction {
    pub(super) fn persist(&self, root: &Path) -> Result<(), String> {
        let journal = json(self)?;
        let log = FileWrite {
            path: JOURNAL,
            before: None,
            bytes: journal.as_bytes(),
        };
        self.install(
            root,
            &self.changes.iter().collect::<Vec<_>>(),
            Some(log),
            hash(journal.as_bytes()),
        )
    }

    pub(super) fn replay(
        &self,
        root: &Path,
        remaining: &[&Change],
        journal: &[u8],
    ) -> Result<(), String> {
        self.install(root, remaining, None, hash(journal))
    }

    fn install(
        &self,
        root: &Path,
        changes: &[&Change],
        log: Option<FileWrite<'_>>,
        journal_version: u64,
    ) -> Result<(), String> {
        let fresh = log.is_some();
        let writes: Vec<_> = log
            .into_iter()
            .chain(changes.iter().filter_map(|c| {
                c.content.as_ref().map(|body| FileWrite {
                    path: &c.path,
                    before: c.before,
                    bytes: body.as_bytes(),
                })
            }))
            .collect();
        // The journal's temporary file may be flushed alongside page data.
        // Only its final rename commits the transaction to replay on reopen.
        let staged = stage(root, &writes)?;
        // Recheck the entire batch before publishing the journal or replacing
        // any target. A failed preparation leaves the old library usable.
        for change in changes {
            check_version(&safe_path(root, &change.path)?, change.before)?;
        }
        let journal = safe_path(root, JOURNAL)?;
        let mut prepared = staged.into_iter().zip(writes);
        if fresh {
            let (file, _) = prepared.next().expect("journal staged first");
            file.publish(&journal, None, crate::platform::replace_file)?;
        }
        check_version(&journal, Some(journal_version))?;

        // The journal and its directory are durable before the first rename.
        for (file, write) in prepared {
            file.publish(&safe_path(root, write.path)?, write.before, replace)?;
        }
        #[cfg(target_os = "macos")]
        self.sync_directories(root, true)?;
        // A move must not retire its source if its newly published destination
        // was removed or overwritten while the other targets were syncing.
        if changes.iter().any(|c| c.content.is_none()) {
            for change in &self.changes {
                if let Some(body) = &change.content {
                    check_version(&safe_path(root, &change.path)?, Some(hash(body.as_bytes())))?;
                }
            }
        }
        for change in changes.iter().filter(|c| c.content.is_none()) {
            let path = safe_path(root, &change.path)?;
            check_version(&path, change.before)?;
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "macos")]
        self.sync_directories(root, false)?;
        check_version(&journal, Some(journal_version))?;
        fs::remove_file(journal).map_err(|e| e.to_string())?;
        #[cfg(target_os = "macos")]
        sync_directory(&safe_path(root, ".echo")?)?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn sync_directories(&self, root: &Path, writes: bool) -> Result<(), String> {
        // Include already-applied changes: replay may have been interrupted
        // between a successful rename/unlink and the directory sync.
        let mut directories = std::collections::BTreeSet::new();
        for change in self
            .changes
            .iter()
            .filter(|c| c.content.is_some() == writes)
        {
            let mut parent = safe_path(root, &change.path)?;
            parent.pop();
            directories.insert(parent);
        }
        let mut files = Vec::with_capacity(BATCH);
        for dir in directories {
            // An already-applied deletion may have removed the last file
            // in a folder that was itself removed before recovery.
            if writes || dir.try_exists().map_err(|e| e.to_string())? {
                files.push(fs::File::open(&dir).map_err(|e| format!("{}: {e}", dir.display()))?);
            }
            if files.len() == BATCH {
                sync_files(&files)?;
                files.clear();
            }
        }
        sync_files(&files)
    }
}
