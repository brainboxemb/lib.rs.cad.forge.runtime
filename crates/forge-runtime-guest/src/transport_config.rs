//! Negotiated ABI 2: trusted host sets capacity once before running authored source.
use std::cell::{Cell,RefCell};
use super::{USED,transport_limits::{DEFAULT_REPLY,MAX_REPLY}};
thread_local!{
    static REPLY:Cell<Option<u32>>=const{Cell::new(None)};
    static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}

#[unsafe(no_mangle)]
pub extern "C" fn forge_transport_configure(reply_capacity:u32)->u32{
    if USED.with(|u|u.get())||REPLY.with(|r|r.get().is_some()){return 1;}
    if !(DEFAULT_REPLY..=MAX_REPLY).contains(&reply_capacity){return 2;}
    REPLY.with(|r|r.set(Some(reply_capacity)));
    0
}

pub(crate) fn capacity()->Option<usize>{REPLY.with(|r|r.get().map(|n|n as usize))}

pub(crate) fn with_reply_buffer<T>(f:impl FnOnce(&mut [u8])->T)->Option<T>{
    let capacity=capacity()?;
    BUFFER.with(|buffer|{
        let mut bytes=buffer.borrow_mut();
        if bytes.len()!=capacity{bytes.resize(capacity,0);}
        Some(f(&mut bytes))
    })
}
