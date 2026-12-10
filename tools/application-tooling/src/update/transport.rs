use async_trait::async_trait;
use bytes::Bytes;
use futures_util::{Stream, TryStreamExt};
use std::{
    ffi::CString,
    fs::{self, File, OpenOptions},
    io,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt},
        },
    },
    path::{Component, Path, PathBuf},
    pin::Pin,
    sync::Arc,
};
use tokio_util::io::ReaderStream;
use tough::{Transport, TransportError, TransportErrorKind};
use url::Url;

type Response = Pin<Box<dyn Stream<Item = Result<Bytes, TransportError>> + Send + Sync>>;

#[derive(Debug, Clone)]
pub(super) struct BoundRepositoryTransport {
    path:     PathBuf,
    root:     Arc<File>,
    identity: (u64, u64),
}
impl BoundRepositoryTransport {
    pub(super) fn bind(path: &Path) -> io::Result<Self> {
        if !fs::symlink_metadata(path)?.is_dir() || path.canonicalize()? != path {
            return Err(io::Error::other("repository requires an exact ordinary path without links"));
        }
        let root = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)?;
        let metadata = root.metadata()?;
        Ok(Self {
            path:     path.to_owned(),
            root:     Arc::new(root),
            identity: (metadata.dev(), metadata.ino()),
        })
    }
    fn open(&self, path: &Path) -> io::Result<File> {
        let current = fs::symlink_metadata(&self.path)?;
        if !current.is_dir() || (current.dev(), current.ino()) != self.identity || self.path.canonicalize()? != self.path {
            return Err(io::Error::other("bound repository root changed"));
        }
        let relative = path
            .strip_prefix(&self.path)
            .map_err(|_| io::Error::other("file is outside configured repository"))?;
        let parts: Vec<_> = relative.components().collect();
        if parts.len() < 2 || !matches!(parts[0],Component::Normal(name) if name=="metadata" || name=="targets") {
            return Err(io::Error::other("file is outside metadata/targets media roles"));
        }
        let mut current = self.root.try_clone()?;
        for (i, part) in parts.iter().enumerate() {
            let Component::Normal(part) = part else {
                return Err(io::Error::other("invalid repository component"));
            };
            let name = CString::new(part.as_bytes()).map_err(io::Error::other)?;
            let kind = if i + 1 == parts.len() { libc::O_NONBLOCK } else { libc::O_DIRECTORY };
            let fd = unsafe { libc::openat(current.as_raw_fd(), name.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | kind) };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            current = unsafe { File::from_raw_fd(fd) };
        }
        if !current.metadata()?.is_file() {
            return Err(io::Error::other("repository entry is not a regular file"));
        }
        Ok(current)
    }
}
#[async_trait]
impl Transport for BoundRepositoryTransport {
    async fn fetch(&self, url: Url) -> Result<Response, TransportError> {
        if url.scheme() != "file" || url.host().is_some() || url.query().is_some() || url.fragment().is_some() {
            return Err(TransportError::new(TransportErrorKind::UnsupportedUrlScheme, url));
        }
        let path = url.to_file_path().map_err(|_| TransportError::new(TransportErrorKind::Other, &url))?;
        let file = self.open(&path).map_err(|e| {
            let kind = if e.kind() == io::ErrorKind::NotFound {
                TransportErrorKind::FileNotFound
            } else {
                TransportErrorKind::Other
            };
            TransportError::new_with_cause(kind, &url, e)
        })?;
        Ok(Box::pin(ReaderStream::new(tokio::fs::File::from_std(file)).map_err(move |e| TransportError::new_with_cause(TransportErrorKind::Other, &url, e))))
    }
}
