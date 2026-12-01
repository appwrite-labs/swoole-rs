//! Upstream's `SwooleTG.name_resolvers`: each thread's resolvers, asked in turn
//! before the system lookup, and `NameResolver::Context`, a lookup's state.
use crate::CellExt;
use core::any::Any;
use core::ffi::{c_int, c_void};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
};

/// `NameResolver::Context`. Native code only holds a pointer to one.
#[derive(Default)]
pub struct NameResolverContext {
    pub options: ResolverOptions,
    pub timeout: f64,
    /// A resolver's state kept for the rest of the lookup (the PHP resolver's
    /// cluster), dropped with the context or by [`release`](Self::release).
    pub private_data: Option<Box<dyn Any>>,
    /// Name and address family of the lookup that owns the current resolver state.
    pub query: (Vec<u8>, c_int),
    pub cluster: bool,
    pub is_final: bool,
    /// The list id of the resolver this lookup's state belongs to (`ctx->resolver`):
    /// the only one asked until the name or family changes or it leaves the list.
    pub resolver: Option<i64>,
    /// That resolver has no further answer for this lookup.
    pub exhausted: bool,
    /// What its [`Hold`] took (`ctx->resolver_owner`): the resolver outlives its removal
    /// until the state is forgotten.
    pub owner: Option<Box<dyn Any>>,
}

/// The address family and port-formatting preference for a resolver context.
#[derive(Clone)]
pub enum ResolverOptions {
    Owned(c_int, bool),
    Shared(Rc<Cell<(c_int, bool)>>),
}

impl Default for ResolverOptions {
    fn default() -> Self {
        Self::Owned(0, false)
    }
}

impl ResolverOptions {
    #[must_use]
    pub fn get(&self) -> (c_int, bool) {
        match self {
            Self::Owned(kind, with_port) => (*kind, *with_port),
            Self::Shared(options) => options.get(),
        }
    }

    pub fn set_kind(&mut self, kind: c_int) {
        match self {
            Self::Owned(current, _) => *current = kind,
            Self::Shared(options) => options.set((kind, options.get().1)),
        }
    }
}

impl NameResolverContext {
    fn begin_lookup(&mut self, name: &[u8]) {
        let family = self.options.get().0;
        if self.query.0 != name || self.query.1 != family {
            self.forget();
            self.query.0.clear();
            self.query.0.extend_from_slice(name);
            self.query.1 = family;
        }
        self.is_final = false;
    }

    /// What `listed` says of the resolver this lookup's state belongs to, if any.
    fn kept(&self, listed: impl FnOnce(i64) -> bool) -> Option<bool> {
        self.resolver.map(listed)
    }

    /// Carry on a lookup whose resolver is `listed` (or not; none if it has none):
    /// true if that resolver is exhausted, which ends the lookup with no answer.
    fn resume(&mut self, listed: Option<bool>) -> bool {
        match listed {
            Some(false) => self.forget(),
            Some(true) if self.exhausted => self.is_final = true,
            _ => {}
        }
        self.is_final
    }

    /// Whether this lookup asks resolver `id`: any, until one keeps its state here.
    fn asks(&self, id: i64) -> bool {
        self.resolver.is_none_or(|kept| kept == id)
    }

    /// Resolver `id`, kept alive by `held`, was asked: state it kept, or its last answer,
    /// ties the lookup to it, and the context keeps `held`.
    fn asked(&mut self, id: i64, held: &mut Option<Box<dyn Any>>) {
        if self.private_data.is_some() || self.exhausted {
            self.resolver = Some(id);
        }
        if self.resolver == Some(id) {
            self.owner = held.take();
        }
    }

    /// `Context::reset()`, the query aside.
    fn forget(&mut self) {
        self.release();
        self.cluster = false;
        self.resolver = None;
        self.owner = None;
        self.exhausted = false;
    }

    /// `ctx->dtor(ctx); ctx->private_data = nullptr;`.
    pub fn release(&mut self) {
        self.private_data = None;
    }
}

/// A resolver: answers `name` for `context` into `out` and returns true, or returns
/// false with nothing written. It may set `context.is_final` to end the lookup.
/// `private_data` is what was registered with it, `held` what its [`Hold`] took.
pub type Resolve = fn(
    private_data: *mut c_void,
    held: Option<&dyn Any>,
    name: &[u8],
    context: &mut NameResolverContext,
    out: &mut Vec<u8>,
) -> bool;

/// `NameResolver::owner`: a reference that keeps `private_data` alive for a lookup that
/// listed the resolver, even if it is removed meanwhile; none skips it.
pub type Hold = fn(private_data: *mut c_void) -> Option<Box<dyn Any>>;

/// `NameResolver::Type`'s `TYPE_PHP`.
pub const TYPE_PHP: c_int = 1;

/// `NameResolver`; callbacks and their state belong to the registering thread.
#[derive(Clone, Copy)]
struct Resolver {
    resolve: Resolve,
    hold: Option<Hold>,
    /// Exposed for transport to serialized coroutine threads; callbacks retain their owner.
    private_data: usize,
    kind: c_int,
    /// Its place in the list: ids rise along it, and are never reused.
    id: i64,
}

impl Resolver {
    fn private_data(self) -> *mut c_void {
        core::ptr::with_exposed_provenance_mut(self.private_data)
    }
}

/// The resolvers, and the ids the next prepended and appended ones take.
pub(crate) struct List {
    entries: Vec<Resolver>,
    front: i64,
    back: i64,
}

impl Default for List {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            front: 0,
            back: 1,
        }
    }
}

/// Independent threads own separate registries; coroutine threads retain their owner's.
pub(crate) type SharedRegistry = Arc<Mutex<List>>;

enum Registry {
    Local(List),
    Shared(SharedRegistry),
}

impl Default for Registry {
    fn default() -> Self {
        Self::Local(List::default())
    }
}

thread_local! {
    static RESOLVERS: Cell<Registry> = const { Cell::new(Registry::Local(List {
        entries: Vec::new(), front: 0, back: 1,
    })) };
}

/// Retains the registry for serialized thread-context coroutines.
pub(crate) fn shared_registry() -> SharedRegistry {
    RESOLVERS.with(|registry| {
        registry.with_taken(|registry| match registry {
            Registry::Local(list) => {
                let shared = Arc::new(Mutex::new(std::mem::take(list)));
                *registry = Registry::Shared(Arc::clone(&shared));
                shared
            }
            Registry::Shared(shared) => Arc::clone(shared),
        })
    })
}

/// Adopts the registry captured with the rest of the serialized coroutine context.
pub(crate) fn adopt_registry(registry: &SharedRegistry) {
    RESOLVERS.set(Registry::Shared(Arc::clone(registry)));
}

// Only list edits and snapshots run here; owner retention and callbacks run
// after the lock is released and the list restored, so neither crosses a yield.
fn resolvers<R>(f: impl FnOnce(&mut List) -> R) -> R {
    RESOLVERS.with(|registry| {
        registry.with_taken(|registry| match registry {
            Registry::Local(list) => f(list),
            Registry::Shared(shared) => {
                f(&mut shared.lock().unwrap_or_else(PoisonError::into_inner))
            }
        })
    })
}

/// `swoole_name_resolver_add({resolve, private_data, kind, owner}, append)`.
pub fn swr_v1_core_name_resolver_add(
    resolve: Resolve,
    hold: Option<Hold>,
    private_data: *mut c_void,
    kind: c_int,
    append: bool,
) {
    resolvers(|list| {
        let id = if append { list.back } else { list.front };
        let resolver = Resolver {
            resolve,
            hold,
            private_data: private_data.expose_provenance(),
            kind,
            id,
        };
        if append {
            list.back += 1;
            list.entries.push(resolver);
        } else {
            list.front -= 1;
            list.entries.insert(0, resolver);
        }
    });
}

/// Removes the first resolver `same(private_data, kind)` accepts and returns its
/// `private_data`, or null if none did. `same` runs while borrowing this thread's list.
pub fn swr_v1_core_name_resolver_remove(
    mut same: impl FnMut(*mut c_void, c_int) -> bool,
) -> *mut c_void {
    resolvers(|list| {
        let found = list
            .entries
            .iter()
            .position(|r| same(r.private_data(), r.kind));
        found.map_or(core::ptr::null_mut(), |index| {
            list.entries.remove(index).private_data()
        })
    })
}

/// Thread teardown clears its registry. Keep IDs unique across clears so a
/// suspended context never mistakes a new registration for its old resolver.
pub(crate) fn swr_v1_core_name_resolver_clear() {
    resolvers(|list| list.entries.clear());
}

/// Asks each resolver in turn; true once one answers (into `out`) or marks the context
/// final (with no answer, the lookup failed). False leaves the lookup to the system
/// resolver. A context that kept a resolver's state asks only that resolver, and
/// nobody once it is exhausted.
///
/// A resolver's code may add or remove resolvers, so the lookup asks those listed when
/// it began, as upstream's copy of the list does: one added meanwhile is not asked, and
/// one removed meanwhile still is, its [`Hold`] keeping it alive until the lookup ends
/// (or its context's state, if it is the context's resolver). The list borrow ends
/// before any call; resolvers return rather than unwind (a PHP bailout is deferred).
pub fn swr_v1_core_name_resolver_resolve(
    name: &[u8],
    context: &mut NameResolverContext,
    out: &mut Vec<u8>,
) -> bool {
    context.begin_lookup(name);
    let snapshot = resolvers(|list| list.entries.clone());
    let mut listed: Vec<(Resolver, Option<Box<dyn Any>>)> = snapshot
        .into_iter()
        .filter_map(|r| match r.hold {
            Some(hold) => Some((r, Some(hold(r.private_data())?))),
            None => Some((r, None)),
        })
        .collect();
    let kept = context.kept(|kept| listed.iter().any(|(r, _)| r.id == kept));
    // Forgetting may run a destructor, which may use the list.
    if context.resume(kept) {
        return true;
    }
    for (resolver, held) in &mut listed {
        if !context.asks(resolver.id) {
            continue;
        }
        let answered =
            (resolver.resolve)(resolver.private_data(), held.as_deref(), name, context, out);
        context.asked(resolver.id, held);
        if answered || context.is_final {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn answer(
        private_data: *mut c_void,
        _: Option<&dyn Any>,
        name: &[u8],
        context: &mut NameResolverContext,
        out: &mut Vec<u8>,
    ) -> bool {
        match name {
            b"name1" => {
                let text = unsafe { core::ffi::CStr::from_ptr(private_data.cast()) };
                *out = text.to_bytes().to_vec();
            }
            b"stop" => context.is_final = true,
            _ => return false,
        }
        name == b"name1"
    }

    /// How many times [`leave`] was asked.
    static LEFT: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

    fn leave(
        _: *mut c_void,
        _: Option<&dyn Any>,
        _: &[u8],
        _: &mut NameResolverContext,
        _: &mut Vec<u8>,
    ) -> bool {
        LEFT.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        swr_v1_core_name_resolver_remove(|_, kind| kind == 3);
        false
    }

    fn join(
        _: *mut c_void,
        _: Option<&dyn Any>,
        _: &[u8],
        _: &mut NameResolverContext,
        _: &mut Vec<u8>,
    ) -> bool {
        swr_v1_core_name_resolver_add(
            answer,
            None,
            c"127.0.0.3".as_ptr().cast_mut().cast(),
            5,
            true,
        );
        false
    }

    fn once(
        _: *mut c_void,
        _: Option<&dyn Any>,
        _: &[u8],
        context: &mut NameResolverContext,
        out: &mut Vec<u8>,
    ) -> bool {
        context.exhausted = true;
        *out = b"127.0.0.9".to_vec();
        true
    }

    fn lookup(name: &str) -> (bool, Vec<u8>) {
        let mut context = NameResolverContext::default();
        let mut out = Vec::new();
        let found = swr_v1_core_name_resolver_resolve(name.as_bytes(), &mut context, &mut out);
        (found, out)
    }

    #[test]
    fn coroutine_threads_share_the_activating_threads_registry() {
        swr_v1_core_name_resolver_clear();
        swr_v1_core_name_resolver_add(
            answer,
            None,
            c"127.0.0.10".as_ptr().cast_mut().cast(),
            2,
            true,
        );
        let shared = crate::shared_thread();
        std::thread::spawn(move || {
            assert!(!lookup("name1").0, "an independent thread starts empty");
            crate::adopt_shared_thread(&shared);
            assert_eq!(lookup("name1"), (true, b"127.0.0.10".to_vec()));
            let nested = crate::shared_thread();
            std::thread::spawn(move || {
                crate::adopt_shared_thread(&nested);
                assert_eq!(lookup("name1"), (true, b"127.0.0.10".to_vec()));
                swr_v1_core_name_resolver_remove(|_, kind| kind == 2);
                swr_v1_core_name_resolver_add(
                    answer,
                    None,
                    c"127.0.0.11".as_ptr().cast_mut().cast(),
                    2,
                    true,
                );
            })
            .join()
            .unwrap();
        })
        .join()
        .unwrap();
        assert_eq!(lookup("name1"), (true, b"127.0.0.11".to_vec()));
        swr_v1_core_name_resolver_clear();
    }

    #[test]
    fn registrations_and_thread_cleanup_are_isolated() {
        use std::sync::Barrier;
        swr_v1_core_name_resolver_clear();
        swr_v1_core_name_resolver_add(
            answer,
            None,
            c"127.0.0.10".as_ptr().cast_mut().cast(),
            2,
            true,
        );
        let ready = Barrier::new(2);
        let done = Barrier::new(2);
        let (before, during, after, parent_during) = std::thread::scope(|scope| {
            let child = scope.spawn(|| {
                let before = lookup("name1");
                swr_v1_core_name_resolver_add(
                    answer,
                    None,
                    c"127.0.0.11".as_ptr().cast_mut().cast(),
                    2,
                    true,
                );
                ready.wait();
                let during = lookup("name1");
                crate::lifecycle::swoole_thread_clean(false);
                let after = lookup("name1");
                done.wait();
                (before, during, after)
            });
            ready.wait();
            let parent_during = lookup("name1");
            done.wait();
            let (before, during, after) = child.join().unwrap();
            (before, during, after, parent_during)
        });
        let parent_after = lookup("name1");
        swr_v1_core_name_resolver_clear();
        assert_eq!(
            before,
            (false, Vec::new()),
            "a new thread inherits no resolver"
        );
        assert_eq!(during, (true, b"127.0.0.11".to_vec()));
        assert_eq!(
            after,
            (false, Vec::new()),
            "thread teardown clears its list"
        );
        assert_eq!(parent_during, (true, b"127.0.0.10".to_vec()));
        assert_eq!(parent_after, (true, b"127.0.0.10".to_vec()));
    }

    #[test]
    fn snapshot_and_context_keep_removed_owners_until_reset_or_drop() {
        struct Owner(Rc<Cell<usize>>);
        impl Drop for Owner {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
                // Owner destructors may reenter the registry.
                swr_v1_core_name_resolver_clear();
            }
        }
        thread_local! {
            static KEPT: RefCell<Option<Rc<Owner>>> = const { RefCell::new(None) };
        }
        fn hold(_: *mut c_void) -> Option<Box<dyn Any>> {
            KEPT.with_borrow(|owner| {
                owner
                    .clone()
                    .map(|owner| -> Box<dyn Any> { Box::new(owner) })
            })
        }
        fn resolve(
            _: *mut c_void,
            held: Option<&dyn Any>,
            _: &[u8],
            context: &mut NameResolverContext,
            out: &mut Vec<u8>,
        ) -> bool {
            swr_v1_core_name_resolver_remove(|_, kind| kind == 9);
            drop(KEPT.take());
            let owner = held.unwrap().downcast_ref::<Rc<Owner>>().unwrap();
            assert!(Rc::strong_count(owner) >= 1);
            context.exhausted = true;
            out.extend_from_slice(b"127.0.0.9");
            true
        }
        let dropped = Rc::new(Cell::new(0));
        for reset in [true, false] {
            let owner = Rc::new(Owner(Rc::clone(&dropped)));
            let weak = Rc::downgrade(&owner);
            KEPT.set(Some(owner));
            swr_v1_core_name_resolver_add(resolve, Some(hold), core::ptr::null_mut(), 9, true);
            let mut context = NameResolverContext::default();
            let mut out = Vec::new();
            assert!(swr_v1_core_name_resolver_resolve(
                b"name",
                &mut context,
                &mut out
            ));
            assert_eq!(out, b"127.0.0.9");
            assert!(
                weak.upgrade().is_some(),
                "removed owner survives the callback"
            );
            if reset {
                out.clear();
                assert!(!swr_v1_core_name_resolver_resolve(
                    b"name",
                    &mut context,
                    &mut out
                ));
                assert!(
                    weak.upgrade().is_none(),
                    "the next lookup releases the removed owner"
                );
                assert!(context.resolver.is_none() && !context.exhausted);
            }
            drop(context);
            assert!(
                weak.upgrade().is_none(),
                "dropping a lookup releases its owner"
            );
        }
        assert_eq!(dropped.get(), 2, "each owner released exactly once");
    }

    #[test]
    fn family_change_resets_exhausted_resolver_state() {
        swr_v1_core_name_resolver_add(once, None, core::ptr::null_mut(), 6, true);
        let mut context = NameResolverContext {
            options: ResolverOptions::Owned(libc::AF_INET, false),
            ..NameResolverContext::default()
        };
        for family in [libc::AF_INET, libc::AF_INET6] {
            context.options.set_kind(family);
            let mut out = Vec::new();
            assert!(swr_v1_core_name_resolver_resolve(
                b"name",
                &mut context,
                &mut out
            ));
            assert_eq!(out, b"127.0.0.9");
            out.clear();
            assert!(swr_v1_core_name_resolver_resolve(
                b"name",
                &mut context,
                &mut out
            ));
            assert!(out.is_empty() && context.is_final && context.exhausted);
        }
        swr_v1_core_name_resolver_clear();
    }

    #[test]
    fn resolvers_answer_in_turn_until_removed() {
        swr_v1_core_name_resolver_clear();
        swr_v1_core_name_resolver_add(
            answer,
            None,
            c"127.0.0.2".as_ptr().cast_mut().cast(),
            2,
            true,
        );
        assert_eq!(lookup("name1"), (true, b"127.0.0.2".to_vec()));
        assert_eq!(lookup("stop"), (true, Vec::new()));
        assert_eq!(lookup("localhost"), (false, Vec::new()));
        // One that unlinks itself mid-lookup: the next is still asked.
        swr_v1_core_name_resolver_add(leave, None, core::ptr::null_mut(), 3, false);
        assert_eq!(lookup("name1"), (true, b"127.0.0.2".to_vec()));
        assert!(swr_v1_core_name_resolver_remove(|_, kind| kind == 3).is_null());
        // Two identical entries, the first unlinking one of them: both are still asked.
        LEFT.store(0, core::sync::atomic::Ordering::Relaxed);
        swr_v1_core_name_resolver_add(leave, None, core::ptr::null_mut(), 3, false);
        swr_v1_core_name_resolver_add(leave, None, core::ptr::null_mut(), 3, false);
        assert_eq!(lookup("name1"), (true, b"127.0.0.2".to_vec()));
        assert_eq!(LEFT.load(core::sync::atomic::Ordering::Relaxed), 2);
        assert!(swr_v1_core_name_resolver_remove(|_, kind| kind == 3).is_null());
        let of_kind = |_, kind| kind == 2;
        assert!(!swr_v1_core_name_resolver_remove(of_kind).is_null());
        assert_eq!(lookup("name1"), (false, Vec::new()));
        assert!(swr_v1_core_name_resolver_remove(of_kind).is_null());
        // One appended mid-lookup is first asked in the next lookup.
        swr_v1_core_name_resolver_add(join, None, c"join".as_ptr().cast_mut().cast(), 4, true);
        assert_eq!(lookup("name1"), (false, Vec::new()));
        assert!(!swr_v1_core_name_resolver_remove(|_, kind| kind == 4).is_null());
        assert_eq!(lookup("name1"), (true, b"127.0.0.3".to_vec()));
        assert!(!swr_v1_core_name_resolver_remove(|_, kind| kind == 5).is_null());
        // An exhausted resolver ends its context's lookups of that name while listed.
        swr_v1_core_name_resolver_add(once, None, c"once".as_ptr().cast_mut().cast(), 6, true);
        swr_v1_core_name_resolver_add(
            answer,
            None,
            c"127.0.0.2".as_ptr().cast_mut().cast(),
            2,
            true,
        );
        let mut context = NameResolverContext::default();
        let mut ask = |name: &str| {
            let mut out = Vec::new();
            let found = swr_v1_core_name_resolver_resolve(name.as_bytes(), &mut context, &mut out);
            (found, out)
        };
        assert_eq!(ask("name1"), (true, b"127.0.0.9".to_vec()));
        assert_eq!(ask("name1"), (true, Vec::new()));
        assert_eq!(ask("other"), (true, b"127.0.0.9".to_vec()));
        assert_eq!(ask("name1"), (true, b"127.0.0.9".to_vec()));
        assert!(!swr_v1_core_name_resolver_remove(|_, kind| kind == 6).is_null());
        assert_eq!(ask("name1"), (true, b"127.0.0.2".to_vec()));
        assert!(!swr_v1_core_name_resolver_remove(of_kind).is_null());
    }
}
