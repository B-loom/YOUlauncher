//! The part of cap-std's API the game uses, over `std::fs`, for the Nintendo Switch.
//!
//! cap-std confines file access to a directory handle with `openat` and its relatives, which
//! Horizon OS does not have. On the Switch a `Dir` is the path of a directory instead. That
//! keeps paths relative to the directory the caller opened, but it is not a sandbox: there is
//! nothing to escape through on the SD card (FAT has no symbolic links) and no mod runs there,
//! the only code that would need confining.

use std::io;
use std::path::{Path, PathBuf};

/// Permission to open paths from nothing (`cap_std::ambient_authority`).
#[derive(Clone, Copy, Debug)]
pub struct AmbientAuthority(());

pub fn ambient_authority() -> AmbientAuthority {
    AmbientAuthority(())
}

pub mod fs {
    use super::*;

    /// A directory, named by its path (see the crate's documentation).
    #[derive(Debug)]
    pub struct Dir {
        path: PathBuf,
    }

    impl Dir {
        pub fn open_ambient_dir<P: AsRef<Path>>(path: P, _authority: AmbientAuthority) -> io::Result<Self> {
            let path = path.as_ref().to_path_buf();
            if !std::fs::metadata(&path)?.is_dir() {
                return Err(io::Error::new(io::ErrorKind::NotADirectory, "not a directory"));
            }
            Ok(Self { path })
        }

        /// The path inside this directory; absolute paths and `..` are refused, as cap-std does.
        fn join(&self, path: &Path) -> io::Result<PathBuf> {
            use std::path::Component;
            if path.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "path escapes the directory"));
            }
            Ok(self.path.join(path))
        }

        pub fn open_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<Dir> {
            let path = self.join(path.as_ref())?;
            if !std::fs::metadata(&path)?.is_dir() {
                return Err(io::Error::new(io::ErrorKind::NotADirectory, "not a directory"));
            }
            Ok(Dir { path })
        }

        pub fn create_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::create_dir(self.join(path.as_ref())?)
        }

        pub fn create_dir_all<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::create_dir_all(self.join(path.as_ref())?)
        }

        pub fn metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
            std::fs::metadata(self.join(path.as_ref())?).map(Metadata)
        }

        pub fn symlink_metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
            std::fs::symlink_metadata(self.join(path.as_ref())?).map(Metadata)
        }

        pub fn dir_metadata(&self) -> io::Result<Metadata> {
            std::fs::metadata(&self.path).map(Metadata)
        }

        pub fn open<P: AsRef<Path>>(&self, path: P) -> io::Result<File> {
            self.open_with(path, OpenOptions::new().read(true))
        }

        pub fn create<P: AsRef<Path>>(&self, path: P) -> io::Result<File> {
            self.open_with(path, OpenOptions::new().write(true).create(true).truncate(true))
        }

        pub fn open_with<P: AsRef<Path>>(&self, path: P, options: &OpenOptions) -> io::Result<File> {
            options.std.open(self.join(path.as_ref())?).map(File::from_std)
        }

        pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(&self, from: P, to_dir: &Dir, to: Q) -> io::Result<()> {
            std::fs::rename(self.join(from.as_ref())?, to_dir.join(to.as_ref())?)
        }

        pub fn remove_file<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::remove_file(self.join(path.as_ref())?)
        }

        pub fn remove_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::remove_dir(self.join(path.as_ref())?)
        }

        pub fn remove_dir_all<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            std::fs::remove_dir_all(self.join(path.as_ref())?)
        }

        /// `create_dir` with a builder's options (its recursion and mode).
        pub fn create_dir_with<P: AsRef<Path>>(&self, path: P, builder: &DirBuilder) -> io::Result<()> {
            builder.std.create(self.join(path.as_ref())?)
        }

        /// Removes this (empty) directory itself, as cap-std does through its open handle.
        pub fn remove_open_dir(self) -> io::Result<()> {
            std::fs::remove_dir(&self.path)
        }

        pub fn exists<P: AsRef<Path>>(&self, path: P) -> bool {
            self.join(path.as_ref()).map(|p| p.exists()).unwrap_or(false)
        }

        pub fn is_file<P: AsRef<Path>>(&self, path: P) -> bool {
            self.join(path.as_ref()).map(|p| p.is_file()).unwrap_or(false)
        }

        pub fn is_dir<P: AsRef<Path>>(&self, path: P) -> bool {
            self.join(path.as_ref()).map(|p| p.is_dir()).unwrap_or(false)
        }

        pub fn read<P: AsRef<Path>>(&self, path: P) -> io::Result<Vec<u8>> {
            std::fs::read(self.join(path.as_ref())?)
        }

        pub fn read_to_string<P: AsRef<Path>>(&self, path: P) -> io::Result<String> {
            std::fs::read_to_string(self.join(path.as_ref())?)
        }

        pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(&self, path: P, contents: C) -> io::Result<()> {
            std::fs::write(self.join(path.as_ref())?, contents)
        }

        pub fn entries(&self) -> io::Result<ReadDir> {
            std::fs::read_dir(&self.path).map(ReadDir)
        }

        pub fn read_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<ReadDir> {
            std::fs::read_dir(self.join(path.as_ref())?).map(ReadDir)
        }

        pub fn try_clone(&self) -> io::Result<Dir> {
            Ok(Dir { path: self.path.clone() })
        }

        /// For the extension traits (cap-fs-ext): the directory's path.
        #[doc(hidden)]
        pub fn __switch_path(&self, path: &Path) -> io::Result<PathBuf> {
            self.join(path)
        }

        #[doc(hidden)]
        pub fn __switch_from_path(path: PathBuf) -> Dir {
            Dir { path }
        }
    }

    pub struct ReadDir(std::fs::ReadDir);

    impl Iterator for ReadDir {
        type Item = io::Result<DirEntry>;

        fn next(&mut self) -> Option<Self::Item> {
            self.0.next().map(|e| e.map(DirEntry))
        }
    }

    pub struct DirEntry(std::fs::DirEntry);

    impl DirEntry {
        pub fn file_name(&self) -> std::ffi::OsString {
            self.0.file_name()
        }

        pub fn metadata(&self) -> io::Result<Metadata> {
            self.0.metadata().map(Metadata)
        }

        pub fn file_type(&self) -> io::Result<FileType> {
            self.0.file_type()
        }
    }

    pub type FileType = std::fs::FileType;
    pub type Permissions = std::fs::Permissions;

    #[derive(Clone, Debug)]
    pub struct Metadata(std::fs::Metadata);

    impl Metadata {
        pub fn file_type(&self) -> FileType {
            self.0.file_type()
        }

        pub fn is_file(&self) -> bool {
            self.0.is_file()
        }

        pub fn is_dir(&self) -> bool {
            self.0.is_dir()
        }

        pub fn is_symlink(&self) -> bool {
            self.0.file_type().is_symlink()
        }

        pub fn len(&self) -> u64 {
            self.0.len()
        }

        pub fn permissions(&self) -> Permissions {
            self.0.permissions()
        }

        pub fn modified(&self) -> io::Result<crate::time::SystemTime> {
            self.0.modified().map(crate::time::SystemTime::from_std)
        }

        pub fn accessed(&self) -> io::Result<crate::time::SystemTime> {
            self.0.accessed().map(crate::time::SystemTime::from_std)
        }

        pub fn created(&self) -> io::Result<crate::time::SystemTime> {
            self.0.created().map(crate::time::SystemTime::from_std)
        }

        pub fn from_std(metadata: std::fs::Metadata) -> Self {
            Self(metadata)
        }
    }

    /// `cap_std::fs::MetadataExt` (unix): the std one.
    pub use std::os::unix::fs::MetadataExt;
    /// `cap_std::fs::OpenOptionsExt` (unix): the std one, on the wrapped options.
    pub trait OpenOptionsExt {
        fn mode(&mut self, mode: u32) -> &mut Self;
    }

    impl OpenOptionsExt for OpenOptions {
        fn mode(&mut self, mode: u32) -> &mut Self {
            std::os::unix::fs::OpenOptionsExt::mode(&mut self.std, mode);
            self
        }
    }

    impl std::os::unix::fs::MetadataExt for Metadata {
        fn dev(&self) -> u64 { self.0.dev() }
        fn ino(&self) -> u64 { self.0.ino() }
        fn mode(&self) -> u32 { self.0.mode() }
        fn nlink(&self) -> u64 { self.0.nlink() }
        fn uid(&self) -> u32 { self.0.uid() }
        fn gid(&self) -> u32 { self.0.gid() }
        fn rdev(&self) -> u64 { self.0.rdev() }
        fn size(&self) -> u64 { self.0.size() }
        fn atime(&self) -> i64 { self.0.atime() }
        fn atime_nsec(&self) -> i64 { self.0.atime_nsec() }
        fn mtime(&self) -> i64 { self.0.mtime() }
        fn mtime_nsec(&self) -> i64 { self.0.mtime_nsec() }
        fn ctime(&self) -> i64 { self.0.ctime() }
        fn ctime_nsec(&self) -> i64 { self.0.ctime_nsec() }
        fn blksize(&self) -> u64 { self.0.blksize() }
        fn blocks(&self) -> u64 { self.0.blocks() }
    }

    #[derive(Clone, Debug)]
    pub struct OpenOptions {
        std: std::fs::OpenOptions,
        /// For cap-fs-ext's `follow`: kept, not acted on (no links on the SD card).
        pub(crate) follow: bool,
    }

    impl OpenOptions {
        pub fn new() -> Self {
            Self { std: std::fs::OpenOptions::new(), follow: true }
        }
        pub fn read(&mut self, read: bool) -> &mut Self {
            self.std.read(read);
            self
        }
        pub fn write(&mut self, write: bool) -> &mut Self {
            self.std.write(write);
            self
        }
        pub fn append(&mut self, append: bool) -> &mut Self {
            self.std.append(append);
            self
        }
        pub fn truncate(&mut self, truncate: bool) -> &mut Self {
            self.std.truncate(truncate);
            self
        }
        pub fn create(&mut self, create: bool) -> &mut Self {
            self.std.create(create);
            self
        }
        pub fn create_new(&mut self, create_new: bool) -> &mut Self {
            self.std.create_new(create_new);
            self
        }

        #[doc(hidden)]
        pub fn __switch_follow(&mut self, follow: bool) -> &mut Self {
            self.follow = follow;
            self
        }
    }

    impl Default for OpenOptions {
        fn default() -> Self {
            Self::new()
        }
    }

    #[derive(Debug)]
    pub struct File {
        std: std::fs::File,
    }

    impl File {
        pub fn from_std(std: std::fs::File) -> Self {
            Self { std }
        }
        pub fn into_std(self) -> std::fs::File {
            self.std
        }
        pub fn metadata(&self) -> io::Result<Metadata> {
            self.std.metadata().map(Metadata)
        }
        pub fn sync_all(&self) -> io::Result<()> {
            self.std.sync_all()
        }
        pub fn sync_data(&self) -> io::Result<()> {
            self.std.sync_data()
        }
        pub fn set_len(&self, size: u64) -> io::Result<()> {
            self.std.set_len(size)
        }
        pub fn try_clone(&self) -> io::Result<File> {
            self.std.try_clone().map(File::from_std)
        }
    }

    impl io::Read for File {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.std.read(buf)
        }
    }

    impl io::Read for &File {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            (&self.std).read(buf)
        }
    }

    impl io::Write for File {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.std.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.std.flush()
        }
    }

    impl io::Seek for File {
        fn seek(&mut self, pos: io::SeekFrom) -> io::Result<u64> {
            self.std.seek(pos)
        }
    }

    use std::io::{Read as _, Seek as _, Write as _};

    pub struct DirBuilder {
        std: std::fs::DirBuilder,
    }

    impl DirBuilder {
        pub fn new() -> Self {
            Self { std: std::fs::DirBuilder::new() }
        }
        pub fn recursive(&mut self, recursive: bool) -> &mut Self {
            self.std.recursive(recursive);
            self
        }
    }

    impl Default for DirBuilder {
        fn default() -> Self {
            Self::new()
        }
    }

    pub trait DirBuilderExt {
        fn mode(&mut self, mode: u32) -> &mut Self;
    }

    impl DirBuilderExt for DirBuilder {
        fn mode(&mut self, mode: u32) -> &mut Self {
            std::os::unix::fs::DirBuilderExt::mode(&mut self.std, mode);
            self
        }
    }
}

pub mod time {
    use std::time::{Duration, SystemTimeError};

    #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub struct SystemTime(std::time::SystemTime);

    impl SystemTime {
        pub fn from_std(time: std::time::SystemTime) -> Self {
            Self(time)
        }
        pub fn into_std(self) -> std::time::SystemTime {
            self.0
        }
        pub fn duration_since(&self, earlier: SystemTime) -> Result<Duration, SystemTimeError> {
            self.0.duration_since(earlier.0)
        }
    }
}
