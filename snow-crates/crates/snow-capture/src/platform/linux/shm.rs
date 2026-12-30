//! MIT-SHM backing segments for zero-copy captures.
//!
//! Prefers `memfd_create` + `shm_attach_fd`; when the server cannot receive
//! file descriptors, falls back to a private System V segment that is marked
//! for removal immediately after attachment.

use std::ffi::c_void;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, Weak};

use x11rb::connection::Connection as _;
use x11rb::protocol::shm::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

use crate::error::{CaptureError, CaptureResult};

/// Segments kept attached for reuse when they become idle.
const MAX_FREE_SEGMENTS: usize = 3;

enum SegmentKind {
    MemFd,
    SysV,
}

struct ShmSegment {
    shmseg: shm::Seg,
    ptr: NonNull<u8>,
    map_len: usize,
    kind: SegmentKind,
}

// The segment is owned exclusively by the pool or by a single acquired lease;
// shared memory access is synchronized by that ownership transfer.
unsafe impl Send for ShmSegment {}

pub(crate) struct MappedShmPixels {
    ptr: NonNull<u8>,
    len: usize,
    segment: Option<ShmSegment>,
    pool: Weak<ShmPool>,
    conn: Arc<RustConnection>,
}

unsafe impl Send for MappedShmPixels {}
unsafe impl Sync for MappedShmPixels {}

impl MappedShmPixels {
    pub(crate) fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `ptr` points to a writable mapping of at least `len` bytes
        // owned exclusively by this lease until `segment` is recycled/detached.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }

    pub(crate) fn shmseg(&self) -> shm::Seg {
        self.segment
            .as_ref()
            .expect("segment is live until drop")
            .shmseg
    }
}

impl AsRef<[u8]> for MappedShmPixels {
    fn as_ref(&self) -> &[u8] {
        // SAFETY: same invariant as `as_mut_slice`.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
}

impl Drop for MappedShmPixels {
    fn drop(&mut self) {
        if let Some(segment) = self.segment.take() {
            if let Some(pool) = self.pool.upgrade() {
                pool.recycle(segment);
            } else {
                detach_segment(&self.conn, &segment);
            }
        }
    }
}

pub(crate) struct ShmPool {
    conn: Arc<RustConnection>,
    free: Mutex<Vec<ShmSegment>>,
}

impl ShmPool {
    pub(crate) fn new(conn: Arc<RustConnection>) -> Self {
        Self {
            conn,
            free: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn acquire(self: &Arc<Self>, len: usize) -> CaptureResult<MappedShmPixels> {
        if len == 0 {
            return Err(CaptureError::InvalidConfig(
                "SHM capture buffer length must be positive".into(),
            ));
        }
        let reuse = {
            let mut free = self
                .free
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            free.iter()
                .enumerate()
                .filter(|(_, segment)| segment.map_len >= len)
                .min_by_key(|(_, segment)| segment.map_len)
                .map(|(index, _)| index)
                .map(|index| free.swap_remove(index))
        };
        let segment = match reuse {
            Some(segment) => segment,
            None => create_segment(&self.conn, len)?,
        };
        Ok(MappedShmPixels {
            ptr: segment.ptr,
            len,
            segment: Some(segment),
            pool: Arc::downgrade(self),
            conn: Arc::clone(&self.conn),
        })
    }

    fn recycle(&self, segment: ShmSegment) {
        let mut free = self
            .free
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if free.len() < MAX_FREE_SEGMENTS {
            free.push(segment);
            return;
        }
        drop(free);
        detach_segment(&self.conn, &segment);
    }
}

impl Drop for ShmPool {
    fn drop(&mut self) {
        let segments: Vec<ShmSegment> = self
            .free
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .drain(..)
            .collect();
        for segment in &segments {
            detach_segment(&self.conn, segment);
        }
    }
}

fn create_segment(conn: &RustConnection, len: usize) -> CaptureResult<ShmSegment> {
    match create_memfd_segment(conn, len) {
        Ok(segment) => Ok(segment),
        Err(memfd_error) => create_sysv_segment(conn, len).map_err(|_| memfd_error),
    }
}

fn create_memfd_segment(conn: &RustConnection, len: usize) -> CaptureResult<ShmSegment> {
    let shmseg = conn.generate_id()?;
    // SAFETY: plain libc syscall wrappers; every returned fd/pointer is checked.
    let fd = unsafe { libc::memfd_create(c"snow-shot-shm".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io_error("memfd_create"));
    }
    // SAFETY: `fd` is a freshly created descriptor owned by us.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let ptr = map_fd(&fd, len)?;

    // SAFETY: duplicate our descriptor for the server; CLOEXEC keeps it out of
    // child processes while the socket carries it during `shm_attach_fd`.
    let server_fd = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 0) };
    if server_fd < 0 {
        // SAFETY: `ptr` is a valid mapping of `len` bytes.
        unsafe { libc::munmap(ptr.as_ptr().cast(), len) };
        return Err(io_error("fcntl(F_DUPFD_CLOEXEC)"));
    }
    // SAFETY: `server_fd` is a fresh descriptor owned by us.
    let server_fd = unsafe { OwnedFd::from_raw_fd(server_fd) };
    let attached = match conn.shm_attach_fd(shmseg, server_fd, false) {
        Ok(cookie) => cookie.check().map_err(CaptureError::from),
        Err(error) => Err(error.into()),
    };
    if let Err(error) = attached {
        // SAFETY: `ptr` is a valid mapping of `len` bytes.
        unsafe { libc::munmap(ptr.as_ptr().cast(), len) };
        return Err(error);
    }
    Ok(ShmSegment {
        shmseg,
        ptr,
        map_len: len,
        kind: SegmentKind::MemFd,
    })
}

fn map_fd(fd: &OwnedFd, len: usize) -> CaptureResult<NonNull<u8>> {
    let len_off = libc::off_t::try_from(len).map_err(|_| CaptureError::BufferOverflow)?;
    // SAFETY: `fd` is a valid memfd descriptor.
    if unsafe { libc::ftruncate(fd.as_raw_fd(), len_off) } != 0 {
        return Err(io_error("ftruncate"));
    }
    // SAFETY: anonymous shared mapping backed by the memfd.
    let mapped = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd.as_raw_fd(),
            0,
        )
    };
    if mapped == libc::MAP_FAILED {
        return Err(io_error("mmap"));
    }
    match NonNull::new(mapped.cast::<u8>()) {
        Some(ptr) => Ok(ptr),
        None => {
            // SAFETY: `mapped` came from a successful `mmap` of `len` bytes.
            unsafe { libc::munmap(mapped, len) };
            Err(CaptureError::platform(anyhow::anyhow!(
                "mmap returned a null pointer"
            )))
        }
    }
}

fn create_sysv_segment(conn: &RustConnection, len: usize) -> CaptureResult<ShmSegment> {
    let shmseg = conn.generate_id()?;
    // SAFETY: plain libc wrappers; resources are cleaned up on every failure.
    let shmid = unsafe { libc::shmget(libc::IPC_PRIVATE, len, libc::IPC_CREAT | 0o600) };
    if shmid < 0 {
        return Err(io_error("shmget"));
    }
    let failed = (-1_isize) as *mut c_void;
    // SAFETY: attaches the private segment read-write.
    let mapped = unsafe { libc::shmat(shmid, std::ptr::null(), 0) };
    if mapped == failed {
        let error = io_error("shmat");
        // SAFETY: `shmid` is a valid segment we created.
        unsafe { libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut()) };
        return Err(error);
    }
    let Some(ptr) = NonNull::new(mapped.cast::<u8>()) else {
        // SAFETY: `mapped` is an attached segment we created.
        unsafe {
            libc::shmdt(mapped);
            libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut());
        }
        return Err(CaptureError::platform(anyhow::anyhow!(
            "shmat returned a null pointer"
        )));
    };
    let attached = match conn.shm_attach(shmseg, shmid as u32, false) {
        Ok(cookie) => cookie.check().map_err(CaptureError::from),
        Err(error) => Err(error.into()),
    };
    if let Err(error) = attached {
        // SAFETY: `ptr` is our attached mapping; clean both local and segment.
        unsafe {
            libc::shmdt(mapped);
            libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut());
        }
        return Err(error);
    }
    // Mark for removal so the kernel frees the segment once both sides detach.
    // SAFETY: `shmid` is a valid segment; failure here is non-fatal and only
    // delays removal until the server shuts down.
    unsafe { libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut()) };
    Ok(ShmSegment {
        shmseg,
        ptr,
        map_len: len,
        kind: SegmentKind::SysV,
    })
}

fn detach_segment(conn: &RustConnection, segment: &ShmSegment) {
    let _ = conn.shm_detach(segment.shmseg).map(|cookie| cookie.check());
    // SAFETY: the mapping/attachment is valid and exclusively owned by the pool.
    unsafe {
        match segment.kind {
            SegmentKind::MemFd => {
                libc::munmap(segment.ptr.as_ptr().cast(), segment.map_len);
            }
            SegmentKind::SysV => {
                libc::shmdt(segment.ptr.as_ptr().cast());
            }
        }
    }
    let _ = conn.flush();
}

fn io_error(context: &str) -> CaptureError {
    CaptureError::platform(anyhow::anyhow!(
        "{context}: {}",
        std::io::Error::last_os_error()
    ))
}
