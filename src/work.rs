use crate::state::Result;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

pub type Job<T> = Option<Receiver<Result<T>>>;
pub fn start<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Job<T> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(work());
    });
    Some(receiver)
}
pub fn poll<T>(job: &mut Job<T>) -> Option<Result<T>> {
    let result = match job.as_ref()?.try_recv() {
        Ok(value) => value,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err("后台操作失败，请重试".into()),
    };
    *job = None;
    Some(result)
}
