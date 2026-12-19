//! Small, latest-request-first queues. Each worker may own just one undelivered
//! result. Discarding obsolete work bounds memory even when a dialog is open.
use crate::common::{Apartment, Wake};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
};
use windows::Win32::System::Com::COINIT_MULTITHREADED;

struct State<J> {
    pending: VecDeque<J>,
    running: Vec<J>,
    stop: bool,
}
type Shared<J> = Arc<(Mutex<State<J>>, Condvar)>;

pub struct Queue<J, R> {
    shared: Shared<J>,
    receiver: mpsc::Receiver<(J, R)>,
}

impl<J: Clone + Eq + Send + 'static, R: Send + 'static> Queue<J, R> {
    pub fn new<F>(name: &str, threads: usize, wake: Wake, work: F) -> Self
    where
        F: Fn(&J) -> R + Send + Sync + 'static,
    {
        let shared = Arc::new((
            Mutex::new(State {
                pending: VecDeque::<J>::new(),
                running: Vec::new(),
                stop: false,
            }),
            Condvar::new(),
        ));
        let (sender, receiver) = mpsc::channel();
        let work = Arc::new(work);
        for _ in 0..threads {
            let state = shared.clone();
            let send = sender.clone();
            let work = work.clone();
            thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    let _apartment = Apartment::init(COINIT_MULTITHREADED);
                    let (lock, cv) = &*state;
                    loop {
                        let job = {
                            let mut q = lock.lock().unwrap();
                            while !q.stop && (q.pending.is_empty() || q.running.len() >= threads) {
                                q = cv.wait(q).unwrap();
                            }
                            if q.stop {
                                break;
                            }
                            let job = q.pending.pop_front().unwrap();
                            q.running.push(job.clone());
                            job
                        };
                        let output = work(&job);
                        if send.send((job, output)).is_err() {
                            break;
                        }
                        wake.signal();
                    }
                })
                .expect("worker thread");
        }
        Self { shared, receiver }
    }

    pub fn is_running(&self, matches: impl Fn(&J) -> bool) -> bool {
        self.shared.0.lock().unwrap().running.iter().any(matches)
    }
    pub fn replace(&self, jobs: impl IntoIterator<Item = J>) {
        let (lock, cv) = &*self.shared;
        let mut q = lock.lock().unwrap();
        q.pending.clear();
        for job in jobs {
            if !q.running.contains(&job) && !q.pending.contains(&job) {
                q.pending.push_back(job);
            }
        }
        if !q.pending.is_empty() {
            cv.notify_all();
        }
    }

    pub fn take(&self) -> Option<(J, R)> {
        let item = self.receiver.try_recv().ok()?;
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().running.retain(|j| *j != item.0);
        cv.notify_one();
        Some(item)
    }
}

impl<J, R> Drop for Queue<J, R> {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().stop = true;
        cv.notify_all();
    }
}
