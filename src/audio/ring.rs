use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Ring<T> {
    slots: Box<[UnsafeCell<Option<T>>]>,
    head: AtomicUsize,
    tail: AtomicUsize,
}

// SAFETY: a slot is written only by the single producer before `head` is released and read only by
// the single consumer after `head` is acquired, so no slot is ever accessed from two threads at once.
unsafe impl<T: Send> Sync for Ring<T> {}

pub struct Producer<T>(Arc<Ring<T>>);
pub struct Consumer<T>(Arc<Ring<T>>);

pub fn channel<T>(capacity: usize) -> (Producer<T>, Consumer<T>) {
    let cap = capacity.max(2).next_power_of_two();
    let slots = (0..cap).map(|_| UnsafeCell::new(None)).collect();
    let ring = Arc::new(Ring { slots, head: AtomicUsize::new(0), tail: AtomicUsize::new(0) });
    (Producer(ring.clone()), Consumer(ring))
}

impl<T> Producer<T> {
    /// Hands the value back when the ring is full.
    pub fn push(&mut self, v: T) -> Result<(), T> {
        let ring = &*self.0;
        let head = ring.head.load(Ordering::Relaxed);
        let tail = ring.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= ring.slots.len() {
            return Err(v);
        }
        let Some(slot) = ring.slots.get(head & (ring.slots.len() - 1)) else {
            return Err(v);
        };
        // SAFETY: this slot is outside [tail, head), so the consumer will not touch it until head advances.
        unsafe { *slot.get() = Some(v) };
        ring.head.store(head.wrapping_add(1), Ordering::Release);
        Ok(())
    }
}

impl<T> Consumer<T> {
    pub fn pop(&mut self) -> Option<T> {
        let ring = &*self.0;
        let tail = ring.tail.load(Ordering::Relaxed);
        let head = ring.head.load(Ordering::Acquire);
        if tail == head {
            return None;
        }
        let slot = ring.slots.get(tail & (ring.slots.len() - 1))?;
        // SAFETY: the producer released this slot with the head store we just acquired.
        let v = unsafe { (*slot.get()).take() };
        ring.tail.store(tail.wrapping_add(1), Ordering::Release);
        v
    }
}
