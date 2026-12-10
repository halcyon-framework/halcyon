use crate::{CreateError as Error, ErrorKind as Kind, Result};
use std::{
    ffi::CString,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Identity {
    pub device: u64,
    pub inode:  u64,
    pub mode:   u32,
}
impl Identity {
    pub fn of(metadata: &fs::Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode:  metadata.ino(),
            mode:   metadata.mode(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Directory {
    pub path:     PathBuf,
    pub file:     File,
    pub identity: Identity,
}
impl Directory {
    pub fn open(path: &Path) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)
            .map_err(|e| Error::new(Kind::Destination, Some(path.to_path_buf()), e.to_string()))?;
        let identity = Identity::of(
            &file
                .metadata()
                .map_err(|e| Error::new(Kind::Destination, Some(path.to_path_buf()), e.to_string()))?,
        );
        Ok(Self {
            path: path.to_path_buf(),
            file,
            identity,
        })
    }
    pub fn unchanged(&self) -> bool {
        fs::symlink_metadata(&self.path).is_ok_and(|m| m.is_dir() && Identity::of(&m) == self.identity)
    }
    pub fn create_directory(&self, name: &str) -> Result<Self> {
        let name_c = CString::new(name).map_err(|e| Error::new(Kind::Write, Some(self.path.clone()), e.to_string()))?;
        // The exclusive directory is created relative to the already bound parent.
        if unsafe { libc::mkdirat(self.file.as_raw_fd(), name_c.as_ptr(), 0o700) } != 0 {
            return Err(Error::new(Kind::Write, Some(self.path.join(name)), std::io::Error::last_os_error().to_string()));
        }
        let fd = unsafe { libc::openat(self.file.as_raw_fd(), name_c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(Error::new(Kind::Write, Some(self.path.join(name)), "created directory could not be opened safely; retained this path"));
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let identity = Identity::of(
            &file
                .metadata()
                .map_err(|e| Error::new(Kind::Write, Some(self.path.join(name)), e.to_string()))?,
        );
        Ok(Self {
            path: self.path.join(name),
            file,
            identity,
        })
    }
    pub fn write_new(&self, name: &str, data: &[u8]) -> Result<()> {
        self.write_new_impl(name, data, 0o644, false)
    }
    pub fn create_file(&self, name: &str, mode: u32) -> Result<File> {
        let name_c = CString::new(name).map_err(|e| Error::new(Kind::Write, Some(self.path.clone()), e.to_string()))?;
        let fd = unsafe {
            libc::openat(self.file.as_raw_fd(), name_c.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC, mode)
        };
        if fd < 0 {
            return Err(Error::new(Kind::Write, Some(self.path.join(name)), std::io::Error::last_os_error().to_string()));
        }
        let file = unsafe { File::from_raw_fd(fd) };
        file.set_permissions(fs::Permissions::from_mode(mode))
            .map_err(|e| Error::new(Kind::Write, Some(self.path.join(name)), e.to_string()))?;
        Ok(file)
    }
    pub fn write_new_mode(&self, name: &str, data: &[u8], mode: u32) -> Result<()> {
        self.write_new_impl(name, data, mode, true)
    }
    fn write_new_impl(&self, name: &str, data: &[u8], mode: u32, exact_mode: bool) -> Result<()> {
        let name_c = CString::new(name).map_err(|e| Error::new(Kind::Write, Some(self.path.clone()), e.to_string()))?;
        let fd = unsafe {
            libc::openat(self.file.as_raw_fd(), name_c.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC, mode)
        };
        if fd < 0 {
            return Err(Error::new(Kind::Write, Some(self.path.join(name)), std::io::Error::last_os_error().to_string()));
        }
        let mut file = unsafe { File::from_raw_fd(fd) };
        if exact_mode {
            file.set_permissions(fs::Permissions::from_mode(mode))
                .map_err(|e| Error::new(Kind::Write, Some(self.path.join(name)), e.to_string()))?;
        }
        file.write_all(data)
            .and_then(|_| file.sync_all())
            .map_err(|e| Error::new(Kind::Write, Some(self.path.join(name)), e.to_string()))
    }
    pub fn open_regular(&self, name: &str) -> Result<Option<(Identity, File)>> {
        let name_c = CString::new(name).map_err(|e| Error::new(Kind::ChangedInput, Some(self.path.clone()), e.to_string()))?;
        let fd = unsafe { libc::openat(self.file.as_raw_fd(), name_c.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        if fd < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::NotFound {
                return Ok(None);
            }
            return Err(Error::new(Kind::ChangedInput, Some(self.path.join(name)), e.to_string()));
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let metadata = file
            .metadata()
            .map_err(|e| Error::new(Kind::ChangedInput, Some(self.path.join(name)), e.to_string()))?;
        if !metadata.is_file() {
            return Err(Error::new(Kind::ChangedInput, Some(self.path.join(name)), "bound path is not a regular file"));
        }
        Ok(Some((Identity::of(&metadata), file)))
    }
    pub fn read_regular(&self, name: &str) -> Result<Option<(Identity, Vec<u8>)>> {
        let Some((identity, mut file)) = self.open_regular(name)? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|e| Error::new(Kind::ChangedInput, Some(self.path.join(name)), e.to_string()))?;
        Ok(Some((identity, bytes)))
    }
    pub fn temporary(&self, prefix: &str) -> Result<(String, Self)> {
        let mut random = [0u8; 16];
        File::open("/dev/urandom")
            .and_then(|mut file| file.read_exact(&mut random))
            .map_err(|e| Error::new(Kind::Write, Some(self.path.clone()), e.to_string()))?;
        let name = format!("{prefix}{}", random.iter().map(|b| format!("{b:02x}")).collect::<String>());
        let directory = self.create_directory(&name)?;
        Ok((name, directory))
    }
    pub fn remove_file(&self, name: &str) -> Result<()> {
        let name_c = CString::new(name).map_err(|e| Error::new(Kind::Cleanup, Some(self.path.clone()), e.to_string()))?;
        if unsafe { libc::unlinkat(self.file.as_raw_fd(), name_c.as_ptr(), 0) } != 0 {
            return Err(Error::new(Kind::Cleanup, Some(self.path.join(name)), std::io::Error::last_os_error().to_string()));
        }
        Ok(())
    }
    pub fn remove_directory(&self, name: &str) -> Result<()> {
        let name_c = CString::new(name).map_err(|e| Error::new(Kind::Cleanup, Some(self.path.clone()), e.to_string()))?;
        if unsafe { libc::unlinkat(self.file.as_raw_fd(), name_c.as_ptr(), libc::AT_REMOVEDIR) } != 0 {
            return Err(Error::new(Kind::Cleanup, Some(self.path.join(name)), std::io::Error::last_os_error().to_string()));
        }
        Ok(())
    }
    pub fn output(&self, command: &mut Command) -> std::io::Result<Output> {
        let fd = self.file.as_raw_fd();
        // Only fchdir runs between fork and exec. This borrow keeps the bound fd live.
        unsafe {
            command.pre_exec(move || if libc::fchdir(fd) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) });
        }
        command.output()
    }
    pub fn retained_path(&self) -> PathBuf {
        #[cfg(target_os = "macos")]
        {
            let mut buffer = vec![0u8; libc::PATH_MAX as usize];
            if unsafe { libc::fcntl(self.file.as_raw_fd(), libc::F_GETPATH, buffer.as_mut_ptr()) } == 0 {
                let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
                return PathBuf::from(std::ffi::OsStr::from_bytes(&buffer[..end]));
            }
        }
        self.path.clone()
    }
}

pub(crate) fn swap(parent: &Directory, left: &str, right: &str) -> Result<()> {
    swap_between(parent, left, parent, right)
}
pub(crate) fn swap_between(from: &Directory, left: &str, to: &Directory, right: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn renameatx_np(
                from: libc::c_int,
                source: *const libc::c_char,
                to: libc::c_int,
                destination: *const libc::c_char,
                flags: libc::c_uint,
            ) -> libc::c_int;
        }
        let a = CString::new(left).map_err(|e| Error::new(Kind::Apply, Some(from.path.clone()), e.to_string()))?;
        let b = CString::new(right).map_err(|e| Error::new(Kind::Apply, Some(to.path.clone()), e.to_string()))?;
        if unsafe { renameatx_np(from.file.as_raw_fd(), a.as_ptr(), to.file.as_raw_fd(), b.as_ptr(), 0x2) } == 0 {
            return Ok(());
        }
        Err(Error::new(Kind::Apply, Some(to.path.join(right)), format!("native atomic swap refused: {}", std::io::Error::last_os_error())))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (from, left, to, right);
        Err(Error::new(Kind::Host, None, "native swap primitive unavailable"))
    }
}

pub(crate) fn absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::new(Kind::Destination, Some(path.to_path_buf()), e.to_string())),
        Ok(_) => Err(Error::new(
            Kind::Destination,
            Some(path.to_path_buf()),
            "an entry already exists, including directories and links; Create never replaces or adopts it",
        )),
    }
}

pub(crate) fn publish(source: &Directory, name: &str, destination: &Directory, final_name: &std::ffi::OsStr) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn renameatx_np(
                from: libc::c_int,
                source: *const libc::c_char,
                to: libc::c_int,
                destination: *const libc::c_char,
                flags: libc::c_uint,
            ) -> libc::c_int;
        }
        let source_name = CString::new(name).map_err(|e| Error::new(Kind::Publication, Some(source.path.clone()), e.to_string()))?;
        let destination_name = CString::new(final_name.as_bytes()).map_err(|e| Error::new(Kind::Publication, Some(destination.path.clone()), e.to_string()))?;
        // Darwin SDK RENAME_EXCL. No ordinary rename or replacement fallback.
        if unsafe { renameatx_np(source.file.as_raw_fd(), source_name.as_ptr(), destination.file.as_raw_fd(), destination_name.as_ptr(), 0x0000_0004) } == 0 {
            return Ok(());
        }
        return Err(Error::new(
            Kind::Publication,
            Some(destination.path.join(final_name)),
            format!("kernel no-replace publication refused: {}", std::io::Error::last_os_error()),
        ));
    }
    #[cfg(target_os = "linux")]
    {
        let source_name = CString::new(name).map_err(|e| Error::new(Kind::Publication, Some(source.path.clone()), e.to_string()))?;
        let destination_name = CString::new(final_name.as_bytes()).map_err(|e| Error::new(Kind::Publication, Some(destination.path.clone()), e.to_string()))?;
        // Linux RENAME_NOREPLACE is the only admitted publication operation; no rename fallback.
        if unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                source.file.as_raw_fd(),
                source_name.as_ptr(),
                destination.file.as_raw_fd(),
                destination_name.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        } == 0
        {
            return Ok(());
        }
        Err(Error::new(
            Kind::Publication,
            Some(destination.path.join(final_name)),
            format!("kernel no-replace publication refused: {}", std::io::Error::last_os_error()),
        ))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (source, name, destination, final_name);
        Err(Error::new(Kind::Host, None, "native no-replace primitive unavailable"))
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    #[test]
    fn no_replace_boundary_preserves_a_concurrent_empty_directory_and_our_stage() {
        let temp = tempfile::tempdir().unwrap();
        let parent = Directory::open(temp.path()).unwrap();
        let stage = parent.create_directory("stage").unwrap();
        stage.write_new("ours", b"ours").unwrap();
        // Another writer wins after admission, at the real publication boundary.
        let concurrent = parent.create_directory("final").unwrap();
        let identity = concurrent.identity;
        assert_eq!(publish(&parent, "stage", &parent, OsStr::new("final")).unwrap_err().kind, Kind::Publication);
        assert_eq!(Identity::of(&fs::metadata(temp.path().join("final")).unwrap()), identity);
        assert!(fs::read_dir(temp.path().join("final")).unwrap().next().is_none());
        assert_eq!(fs::read(temp.path().join("stage/ours")).unwrap(), b"ours");
    }
}
