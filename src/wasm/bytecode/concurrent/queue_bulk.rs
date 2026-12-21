//! Queue overrides that use the collection iterator. Each concrete iterator
//! owns the rules for removing a particular entry and waking waiting producers.
use super::Class::{self, *};
use crate::wasm::bytecode::collections::{self, Class as C, spliterators};

const EACH: &str = "(Ljava/util/function/Consumer;)V";
const FILTER: &str = "(Ljava/util/function/Predicate;)Z";
const BULK: &str = "(Ljava/util/Collection;)Z";
const ARRAY: &str = "()[Ljava/lang/Object;";
const TYPED: &str = "([Ljava/lang/Object;)[Ljava/lang/Object;";
const TEXT: &str = "()Ljava/lang/String;";
const SPLIT: &str = "()Ljava/util/Spliterator;";

#[derive(Clone, Copy)]
pub(super) struct Method;

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => collections::Method;
        (ArrayBlockingQueue, "add", "(Ljava/lang/Object;)Z") => inherited(C::AbstractQueue, name, descriptor),
        (DelayQueue, "remove", "()Ljava/util/concurrent/Delayed;") =>
            inherited(C::AbstractQueue, name, "()Ljava/lang/Object;"),
        (LinkedTransferQueue, "contains", "(Ljava/lang/Object;)Z") => inherited(C::AbstractCollection, name, descriptor),
        (LinkedTransferQueue, "isEmpty", "()Z") => inherited(C::AbstractCollection, name, descriptor),
        (SynchronousQueue, "containsAll", BULK) => inherited(C::AbstractCollection, name, descriptor),
        (ArrayBlockingQueue | ConcurrentLinkedDeque | LinkedBlockingDeque | LinkedBlockingQueue |
            LinkedTransferQueue | PriorityBlockingQueue, "forEach", EACH) => inherited(C::Iterable, name, descriptor),
        (ArrayBlockingQueue | ConcurrentLinkedDeque | LinkedBlockingDeque | LinkedTransferQueue |
            PriorityBlockingQueue, "removeIf", FILTER) => inherited(C::Collection, name, descriptor),
        (ArrayBlockingQueue | ConcurrentLinkedDeque | LinkedBlockingDeque | LinkedTransferQueue |
            PriorityBlockingQueue | SynchronousQueue, "removeAll" | "retainAll", BULK) =>
            inherited(C::AbstractCollection, name, descriptor),
        (ArrayBlockingQueue | ConcurrentLinkedDeque | LinkedBlockingDeque | LinkedBlockingQueue |
            LinkedTransferQueue | SynchronousQueue | DelayQueue, "toArray", ARRAY | TYPED) =>
            inherited(C::AbstractCollection, name, descriptor),
        (ArrayBlockingQueue | ConcurrentLinkedDeque | LinkedBlockingDeque | LinkedBlockingQueue |
            LinkedTransferQueue | PriorityBlockingQueue | SynchronousQueue, "toString", TEXT) =>
            inherited(C::AbstractCollection, name, descriptor),
        (LinkedBlockingQueue | LinkedTransferQueue, "spliterator", SPLIT) =>
            // ORDERED | NONNULL | CONCURRENT
            collections::Method::Spliterators(spliterators::Method::DefaultCollection(0x1110)),
        (SynchronousQueue, "spliterator", SPLIT) => inherited(C::Collection, name, descriptor),
    }
}

fn inherited(owner: C, name: &str, descriptor: &str) -> collections::Method {
    collections::Method::find(owner, name, descriptor).expect("queue collection operation")
}
