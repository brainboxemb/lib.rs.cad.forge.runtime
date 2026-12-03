//! Shared fixed policy for zero-import qualification and source validation.
use std::{sync::mpsc,thread,time::Duration};
use wasmtime::{Engine,Store,StoreLimits,StoreLimitsBuilder};

pub const FUEL: u64 = 10_000_000_000;
pub const MEMORY: usize = 256 * 1024 * 1024;
pub const MAX_RESULT: usize = 2 * 1024 * 1024;
pub const STACK: usize = 16 * 1024 * 1024;
pub const TIMEOUT: Duration = Duration::from_secs(15);

pub fn store(engine:&Engine,fuel:u64,memory:usize)->Result<Store<StoreLimits>,String>{
    let limits=StoreLimitsBuilder::new().memory_size(memory).table_elements(10000)
        .instances(1).tables(1).memories(1).trap_on_grow_failure(true).build();
    let mut store=Store::new(engine,limits);
    store.limiter(|limits|limits);
    store.set_fuel(fuel).map_err(string)?;
    store.set_epoch_deadline(1);
    store.epoch_deadline_trap();
    Ok(store)
}

pub fn watchdog<T>(engine:&Engine,timeout:Duration,work:impl FnOnce()->T)->T{
    let (done,receiver)=mpsc::channel::<()>();
    let tick=engine.clone();
    let watcher=thread::spawn(move || {
        if matches!(receiver.recv_timeout(timeout),Err(mpsc::RecvTimeoutError::Timeout)) { tick.increment_epoch(); }
    });
    let result=work();
    let _=done.send(());
    watcher.join().expect("watchdog thread failed");
    result
}

pub fn string(error:impl std::fmt::Display)->String{error.to_string()}
