use std::{
    env,
    fs::{DirBuilder, File, Metadata},
    io::{self, Read as _, Write as _},
    os::unix::fs::{DirBuilderExt as _, MetadataExt as _},
    path::{Path, PathBuf},
};

use rustix::fs::{self, AtFlags, FlockOperation, Mode, OFlags};

use crate::path_binding::FileIdentity;

// Bump the version when the format or the EPUB text projection changes.
const VERSION: &[u8; 4] = b"TUP\x01";
const NAME: &str = "positions";
const HEADER: usize = 8;
const RECORD: usize = 11 * 8;
const LIMIT: usize = HEADER + 128 * RECORD;
const READ: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

pub(super) struct Positions {
    directory: File,
    key: [u64; 10],
}

impl Positions {
    pub(super) fn open(key: [u64; 10], log_path: Option<&Path>) -> io::Result<Self> {
        Self::in_directory(&state_directory()?, key, log_path)
    }

    fn in_directory(path: &Path, key: [u64; 10], log_path: Option<&Path>) -> io::Result<Self> {
        DirBuilder::new().recursive(true).mode(0o700).create(path)?;
        let directory = File::from(fs::open(path, READ | OFlags::DIRECTORY, Mode::empty())?);
        let metadata = directory.metadata()?;
        require_private(&metadata)?;
        if let Some(log) = log_path {
            check_log_path(log, Some(metadata))?;
        }
        Ok(Self { directory, key })
    }

    pub(super) fn load(&self) -> io::Result<Option<u64>> {
        let entry = self.record(0);
        Ok(self.read()?[HEADER..]
            .chunks_exact(RECORD)
            .find(|row| row[..80] == entry[..80])
            .map(|row| word(row, 10)))
    }

    pub(super) fn save(&self, offset: u64) -> io::Result<()> {
        if !(self.key[8]..=self.key[9]).contains(&offset) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "reading position outside the document",
            ));
        }
        // Lock the directory, since replacement changes the file's inode. Closing this
        // independent descriptor releases the lock on every return path.
        let lock = fs::openat(
            &self.directory,
            ".",
            READ | OFlags::DIRECTORY,
            Mode::empty(),
        )?;
        fs::flock(&lock, FlockOperation::NonBlockingLockExclusive)?;
        let mut data = self.read()?;
        let entry = self.record(offset);
        if let Some(index) = data[HEADER..]
            .chunks_exact(RECORD)
            .position(|row| row[..16] == entry[..16])
        {
            let at = HEADER + index * RECORD;
            if data[at..at + RECORD] == entry {
                return Ok(());
            }
            data.drain(at..at + RECORD);
        } else if data.len() == LIMIT {
            data.drain(HEADER..HEADER + RECORD);
        }
        data.extend_from_slice(&entry);
        let sum = checksum(&data[HEADER..]);
        data[4..HEADER].copy_from_slice(&sum);
        self.replace(&data)
    }

    fn record(&self, offset: u64) -> [u8; RECORD] {
        let mut entry = [0; RECORD];
        for (field, value) in entry
            .chunks_exact_mut(8)
            .zip(self.key.into_iter().chain([offset]))
        {
            field.copy_from_slice(&value.to_le_bytes());
        }
        entry
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        require_private(&self.directory.metadata()?)?;
        let mut data = Vec::new();
        data.try_reserve_exact(LIMIT).map_err(io::Error::other)?;
        let mut file = match fs::openat(&self.directory, NAME, READ, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(rustix::io::Errno::NOENT) => {
                data.extend_from_slice(VERSION);
                data.resize(HEADER, 0);
                return Ok(data);
            }
            Err(error) => return Err(error.into()),
        };
        let metadata = file.metadata()?;
        require_private(&metadata)?;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || FileIdentity::from_metadata(&metadata) == FileIdentity::new(self.key[0], self.key[1])
        {
            return Err(io::Error::other(
                "reading positions must use a separate regular file with one link",
            ));
        }
        let size = metadata.len();
        if size > LIMIT as u64
            || size < (HEADER + RECORD) as u64
            || !(size as usize - HEADER).is_multiple_of(RECORD)
        {
            return Err(invalid_data());
        }
        data.resize(size as usize, 0);
        file.read_exact(&mut data)?;
        if &data[..4] != VERSION
            || data[4..HEADER] != checksum(&data[HEADER..])
            || data[HEADER..].chunks_exact(RECORD).any(|row| {
                word(row, 7) > 1 || !(word(row, 8)..=word(row, 9)).contains(&word(row, 10))
            })
        {
            return Err(invalid_data());
        }
        Ok(data)
    }

    fn replace(&self, data: &[u8]) -> io::Result<()> {
        let dir = &self.directory;
        let name = format!(".positions.{}", std::process::id());
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let mut file = File::from(fs::openat(
            dir,
            name.as_str(),
            flags,
            Mode::RUSR | Mode::WUSR,
        )?);
        let result = file
            .metadata()
            .and_then(|m| require_private(&m))
            .and_then(|()| file.write_all(data))
            .and_then(|()| file.sync_all())
            .and_then(|()| fs::renameat(dir, name.as_str(), dir, NAME).map_err(io::Error::from));
        if result.is_err() {
            fs::unlinkat(dir, name.as_str(), AtFlags::empty())?;
        }
        result
    }
}

fn state_directory() -> io::Result<PathBuf> {
    state_base(
        env::var_os("XDG_STATE_HOME").map(PathBuf::from),
        env::var_os("HOME").map(PathBuf::from),
    )
    .map(|base| base.join("tut"))
}

fn has_positions_name(log: &Path) -> bool {
    log.file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(NAME))
}

pub(super) fn check_log_path(log: &Path, directory: Option<Metadata>) -> io::Result<()> {
    if !has_positions_name(log) {
        return Ok(());
    }
    let directory = match directory {
        Some(directory) => directory,
        None => match state_directory().and_then(|path| path.metadata()) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        },
    };
    let parent = log
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    require_distinct(&parent.metadata()?, &directory)
}

pub(super) fn check_open_log(path: &Path, log: &Metadata) -> io::Result<()> {
    if log.nlink() <= 1 && !has_positions_name(path) {
        return Ok(());
    }
    match state_directory().and_then(|path| path.join(NAME).symlink_metadata()) {
        Ok(state) => require_distinct(log, &state),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn require_distinct(log: &Metadata, state: &Metadata) -> io::Result<()> {
    if FileIdentity::from_metadata(log) == FileIdentity::from_metadata(state) {
        return Err(io::Error::other(
            "session log conflicts with the reading positions file",
        ));
    }
    Ok(())
}

fn state_base(xdg: Option<PathBuf>, home: Option<PathBuf>) -> io::Result<PathBuf> {
    xdg.filter(|p| p.is_absolute())
        .or_else(|| {
            home.filter(|p| p.is_absolute())
                .map(|p| p.join(".local/state"))
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "set an absolute XDG_STATE_HOME or HOME to resume reading",
            )
        })
}

fn require_private(metadata: &Metadata) -> io::Result<()> {
    let expected = if metadata.is_dir() { 0o700 } else { 0o600 };
    if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o777 != expected
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "reading positions require a private directory (0700) and file (0600) owned by you",
        ));
    }
    Ok(())
}

fn invalid_data() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "unsupported or damaged reading positions file. Open the document without --resume",
    )
}

fn word(row: &[u8], index: usize) -> u64 {
    u64::from_le_bytes(
        row[index * 8..][..8]
            .try_into()
            .expect("complete position field"),
    )
}

fn checksum(data: &[u8]) -> [u8; 4] {
    data.iter()
        .fold(0x811c9dc5_u32, |hash, &byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x01000193)
        })
        .to_le_bytes()
}

#[cfg(test)]
mod tests {
    use std::{
        fs::{self as stdfs, Permissions},
        os::unix::fs::{PermissionsExt as _, symlink},
    };

    use tempfile::tempdir;

    use super::*;

    const KEY: [u64; 10] = [12, 34, 56, 78, 90, 11, 22, 0, 3, 56];

    fn store(path: &Path, inode: u64) -> Positions {
        let mut key = KEY;
        key[1] = inode;
        Positions::in_directory(path, key, None).unwrap()
    }

    #[test]
    fn resolves_only_absolute_state_paths() {
        let home = PathBuf::from("/home/reader");
        let xdg = PathBuf::from("/state");
        assert_eq!(
            state_base(Some(xdg.clone()), Some(home.clone())).unwrap(),
            xdg
        );
        assert_eq!(
            state_base(Some("relative".into()), Some(home.clone())).unwrap(),
            home.join(".local/state")
        );
        assert!(state_base(None, Some(".".into())).is_err());
    }

    #[test]
    fn saves_only_changed_positions_and_matches_the_full_fingerprint() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let path = dir.join(NAME);
        let saved = store(&dir, 34);
        assert_eq!(saved.load().unwrap(), None);
        assert!(!path.exists());
        saved.save(56).unwrap();
        let initial = path.metadata().unwrap();
        assert_eq!(initial.len(), 96);
        assert_eq!(initial.mode() & 0o777, 0o600);
        assert_eq!(dir.metadata().unwrap().mode() & 0o777, 0o700);
        let reopened = store(&dir, 34);
        assert_eq!(reopened.load().unwrap(), Some(56));
        reopened.save(56).unwrap();
        assert_eq!(path.metadata().unwrap().ino(), initial.ino());
        let mut changed = KEY;
        changed[6] += 1;
        let updated = Positions::in_directory(&dir, changed, None).unwrap();
        assert_eq!(updated.load().unwrap(), None);
        updated.save(3).unwrap();
        assert_eq!(saved.load().unwrap(), None);
        assert_eq!(updated.load().unwrap(), Some(3));
        assert_eq!(path.metadata().unwrap().len(), 96);
        assert!(updated.save(2).is_err());
        assert!(updated.save(57).is_err());
        assert_eq!(updated.load().unwrap(), Some(3));
    }

    #[test]
    fn saves_merge_other_sessions_and_respect_a_busy_writer() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let a = store(&dir, 1);
        let b = store(&dir, 2);
        a.save(12).unwrap();
        b.save(35).unwrap();
        assert_eq!(a.load().unwrap(), Some(12));
        fs::flock(&a.directory, FlockOperation::NonBlockingLockExclusive).unwrap();
        assert_eq!(b.save(21).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        drop(a);
        assert_eq!(b.load().unwrap(), Some(35));
        b.save(21).unwrap();
        assert_eq!(store(&dir, 1).load().unwrap(), Some(12));
    }

    #[test]
    fn evicts_the_oldest_position_at_the_exact_file_bound() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let first = store(&dir, 1);
        let mut data = Vec::from(*VERSION);
        data.resize(HEADER, 0);
        let mut fixture = store(&dir, 1);
        data.extend((1..=128).flat_map(|inode| {
            fixture.key[1] = inode;
            fixture.record(12)
        }));
        let sum = checksum(&data[HEADER..]);
        data[4..HEADER].copy_from_slice(&sum);
        first.replace(&data).unwrap();
        assert_eq!(first.load().unwrap(), Some(12));
        let last = store(&dir, 129);
        last.save(19).unwrap();
        assert_eq!(first.load().unwrap(), None);
        assert_eq!(store(&dir, 2).load().unwrap(), Some(12));
        assert_eq!(last.load().unwrap(), Some(19));
        assert_eq!(dir.join(NAME).metadata().unwrap().len(), 11_272);
    }

    #[test]
    fn damaged_oversized_or_unknown_files_are_never_overwritten() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let path = dir.join(NAME);
        let store = store(&dir, 34);
        store.save(8).unwrap();
        let mut bytes = stdfs::read(&path).unwrap();
        bytes[HEADER] ^= 1;
        stdfs::write(&path, &bytes).unwrap();
        assert_eq!(store.load().unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(store.save(13).is_err());
        assert_eq!(stdfs::read(&path).unwrap(), bytes);
        bytes[HEADER] ^= 1;
        bytes[3] = 0;
        stdfs::write(&path, &bytes).unwrap();
        assert!(store.save(13).is_err());
        assert_eq!(stdfs::read(&path).unwrap(), bytes);
        bytes.resize(LIMIT + RECORD, 0);
        stdfs::write(&path, &bytes).unwrap();
        assert!(store.save(13).is_err());
        assert_eq!(stdfs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn rejects_unprotected_directory_and_file_permissions() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let store = store(&dir, 34);
        store.save(8).unwrap();
        stdfs::set_permissions(dir.join(NAME), Permissions::from_mode(0o400)).unwrap();
        assert_eq!(
            store.save(42).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        stdfs::set_permissions(dir.join(NAME), Permissions::from_mode(0o640)).unwrap();
        assert_eq!(
            store.load().unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        stdfs::set_permissions(&dir, Permissions::from_mode(0o755)).unwrap();
        assert!(Positions::in_directory(&dir, KEY, None).is_err());
        assert_eq!(
            store.save(42).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn keeps_reading_and_writing_the_opened_directory_if_renamed() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let moved = temp.path().join("moved");
        let original = store(&dir, 34);
        original.save(7).unwrap();
        stdfs::rename(&dir, &moved).unwrap();
        let other = store(&dir, 34);
        other.save(12).unwrap();
        original.save(44).unwrap();
        assert_eq!(store(&moved, 34).load().unwrap(), Some(44));
        assert_eq!(other.load().unwrap(), Some(12));
    }

    #[test]
    fn rejects_aliases_of_the_directory_input_or_log() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let alias = temp.path().join("alias");
        let saved = store(&dir, 34);
        symlink(&dir, &alias).unwrap();
        assert!(Positions::in_directory(&alias, KEY, None).is_err());
        assert!(Positions::in_directory(&dir, KEY, Some(&alias.join(NAME))).is_err());
        saved.save(8).unwrap();
        let meta = dir.join(NAME).metadata().unwrap();
        let mut key = KEY;
        key[0] = meta.dev();
        key[1] = meta.ino();
        assert!(
            Positions::in_directory(&dir, key, None)
                .unwrap()
                .save(12)
                .is_err()
        );
        assert_eq!(saved.load().unwrap(), Some(8));
    }

    #[test]
    fn rejects_linked_state_and_refuses_a_staging_collision() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("tut");
        let store = store(&dir, 34);
        let path = dir.join(NAME);
        store.save(17).unwrap();
        let staging = dir.join(format!(".positions.{}", std::process::id()));
        stdfs::write(&staging, b"keep").unwrap();
        assert!(store.save(21).is_err());
        assert_eq!(stdfs::read(&staging).unwrap(), b"keep");
        assert_eq!(store.load().unwrap(), Some(17));
        stdfs::remove_file(&staging).unwrap();
        stdfs::hard_link(&path, &staging).unwrap();
        assert!(store.save(21).is_err());
        stdfs::remove_file(&path).unwrap();
        symlink(&staging, &path).unwrap();
        assert!(store.save(21).is_err());
        assert!(path.is_symlink());
    }
}
