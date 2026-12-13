//! The part of cap-fs-ext the game uses, over the Switch cap-std (`../cap-std-switch`).
//! "No follow" is kept but has nothing to refuse: the SD card's FAT has no symbolic links.

use cap_std::fs::{Dir, Metadata, OpenOptions};
use std::io;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FollowSymlinks {
    Yes,
    No,
}

impl FollowSymlinks {
    pub fn follow(follow: bool) -> Self {
        if follow { Self::Yes } else { Self::No }
    }
}

pub trait OpenOptionsFollowExt {
    fn follow(&mut self, follow: FollowSymlinks) -> &mut Self;
}

impl OpenOptionsFollowExt for OpenOptions {
    fn follow(&mut self, follow: FollowSymlinks) -> &mut Self {
        self.__switch_follow(follow == FollowSymlinks::Yes)
    }
}

pub trait DirExt {
    fn open_dir_nofollow<P: AsRef<Path>>(&self, path: P) -> io::Result<Dir>;
    fn remove_file_or_symlink<P: AsRef<Path>>(&self, path: P) -> io::Result<()>;
}

impl DirExt for Dir {
    fn open_dir_nofollow<P: AsRef<Path>>(&self, path: P) -> io::Result<Dir> {
        let path = self.__switch_path(path.as_ref())?;
        if !std::fs::symlink_metadata(&path)?.is_dir() {
            return Err(io::Error::new(io::ErrorKind::NotADirectory, "not a directory"));
        }
        Ok(Dir::__switch_from_path(path))
    }

    fn remove_file_or_symlink<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        self.remove_file(path)
    }
}

/// `cap_fs_ext::MetadataExt`: the parts portable code reads.
pub trait MetadataExt {
    fn dev(&self) -> u64;
    fn ino(&self) -> u64;
    fn nlink(&self) -> u64;
}

impl MetadataExt for Metadata {
    fn dev(&self) -> u64 {
        std::os::unix::fs::MetadataExt::dev(self)
    }
    fn ino(&self) -> u64 {
        std::os::unix::fs::MetadataExt::ino(self)
    }
    fn nlink(&self) -> u64 {
        std::os::unix::fs::MetadataExt::nlink(self)
    }
}
