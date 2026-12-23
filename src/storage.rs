//! FIFO writes with one receipt per request. No filesystem work in GTK callbacks.
use futures_channel::oneshot;
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
};

pub fn replace(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(dir)?;
    let (tmp, mut file) = loop {
        let tmp = dir.join(format!(
            ".{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
        {
            Ok(f) => break (tmp, f),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, dir.join(name))?;
        fs::File::open(dir)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

enum Job<T> {
    Write(T, oneshot::Sender<io::Result<()>>),
    Drain(bool, mpsc::Sender<bool>),
}
pub struct Queue<T> {
    tx: Option<mpsc::Sender<Job<T>>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl<T: Send + 'static> Queue<T> {
    pub fn new(mut save: impl FnMut(&T) -> io::Result<()> + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<Job<T>>();
        let worker = thread::spawn(move || {
            let mut failed = None;
            for job in rx {
                let (data, reply) = match job {
                    Job::Drain(retry, ack) => {
                        if retry {
                            if let Some(data) = failed.as_ref() {
                                match save(data) {
                                    Ok(()) => failed = None,
                                    Err(e) => eprintln!("Lunette: {e}"),
                                }
                            }
                        }
                        let _ = ack.send(failed.is_none());
                        continue;
                    }
                    Job::Write(data, reply) => (data, reply),
                };
                let result = save(&data);
                if let Err(e) = &result {
                    eprintln!("Lunette: {e}");
                }
                failed = result.is_err().then_some(data);
                let _ = reply.send(result);
            }
        });
        Self {
            tx: Some(tx),
            worker: Some(worker),
        }
    }
    // Only after leaving the GTK event loop.
    pub fn drain(&self) -> bool {
        self.finish(false)
    }
    pub fn retry_failed(&self) -> bool {
        self.finish(true)
    }
    fn finish(&self, retry: bool) -> bool {
        let (tx, rx) = mpsc::channel();
        self.tx
            .as_ref()
            .is_some_and(|q| q.send(Job::Drain(retry, tx)).is_ok())
            && rx.recv() == Ok(true)
    }
    pub fn submit(&self, data: T) -> oneshot::Receiver<io::Result<()>> {
        let (tx, rx) = oneshot::channel();
        if let Some(queue) = &self.tx {
            let _ = queue.send(Job::Write(data, tx));
        }
        rx
    }
}
impl<T> Drop for Queue<T> {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
#[test]
fn independent_receipts_and_shutdown() {
    let q = Queue::new(|&ok: &bool| {
        if ok {
            Ok(())
        } else {
            Err(io::Error::other("test"))
        }
    });
    let mut a = q.submit(false);
    let mut b = q.submit(true);
    drop(q);
    assert!(a.try_recv().unwrap().unwrap().is_err());
    assert!(b.try_recv().unwrap().unwrap().is_ok());
}

#[test]
fn retry_only_latest_failed_snapshot() {
    let (tx, rx) = mpsc::channel();
    let mut blocked = true;
    let q = Queue::new(move |&revision: &u32| {
        tx.send(revision).unwrap();
        if revision == 2 && blocked {
            blocked = false;
            return Err(io::Error::other("storage unavailable"));
        }
        Ok(())
    });
    drop(q.submit(1));
    drop(q.submit(2));
    assert!(!q.drain());
    assert!(q.retry_failed());
    assert!(q.retry_failed());
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [1, 2, 2]);
}
