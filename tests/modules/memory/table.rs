use super::*;
use std::alloc::{Layout as Alloc, alloc, dealloc};
use std::cell::RefCell;

thread_local! {
    static WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ERRORS: RefCell<Vec<c_int>> = const { RefCell::new(Vec::new()) };
}

fn record_warning(message: &[u8]) {
    WARNINGS.with(|w| {
        w.borrow_mut()
            .push(String::from_utf8_lossy(message).into_owned());
    });
}

fn record_error(code: c_int) {
    ERRORS.with(|e| e.borrow_mut().push(code));
}

fn warnings() -> Vec<String> {
    WARNINGS.with(|w| w.borrow_mut().drain(..).collect())
}

/// The key a row holds.
/// # Safety
/// `row` is a row of a created table.
unsafe fn row_key(row: *const Row) -> Vec<u8> {
    Live(row.cast_mut()).key()
}

/// `TableRow::unlock()`.
/// # Safety
/// `row` is a row of a created table this process locked.
unsafe fn unlock(row: *mut Row) {
    Live(row).unlock();
}

/// A row's column data up to the end of `column`.
/// # Safety
/// `row` is a locked row of the column's table, and nothing else reaches its data
/// for `'a`.
unsafe fn data<'a>(row: *const Row, column: &Column) -> &'a mut [u8] {
    let size = column.index + column.width as usize;
    unsafe { slice::from_raw_parts_mut(Live(row.cast_mut()).data(), size) }
}

/// A number column's 8 bytes.
/// # Safety
/// As `data`.
unsafe fn get_number(row: *const Row, column: &Column) -> u64 {
    field_number(column.field(unsafe { data(row, column) }))
}

/// A string column's bytes, valid while the row is locked.
/// # Safety
/// As `data`.
unsafe fn get_string<'a>(row: *const Row, column: &Column) -> &'a [u8] {
    field_bytes(column.field(unsafe { data(row, column) }))
}

/// A string column's text up to its NUL, as `ASSERT_STREQ` reads it: within the
/// row's data, past the length the column records.
/// # Safety
/// As `data`.
unsafe fn get_c_string<'a>(row: *const Row, column: &Column) -> &'a std::ffi::CStr {
    let field: &'a [u8] = unsafe { data(row, column) };
    let start = field_bytes(column.field(field)).as_ptr().addr() - field.as_ptr().addr();
    std::ffi::CStr::from_bytes_until_nul(&field[start..]).unwrap()
}

/// The raw row access the tests drive, beside the guards.
trait Raw {
    /// `Table::clear_row`.
    unsafe fn clear_row(&self, row: *mut Row);
    /// `TableRow::set_value` with this table's warning log.
    unsafe fn set_value(&self, row: *mut Row, column: &Column, value: *const u8, length: usize);
}

impl Raw for Handle {
    unsafe fn clear_row(&self, row: *mut Row) {
        for column in self.columns() {
            clear(unsafe { data(row, column) }, column);
        }
    }

    unsafe fn set_value(&self, row: *mut Row, column: &Column, value: *const u8, length: usize) {
        // A number takes its 8 bytes whatever the length; a null string is empty.
        let length = if column.kind == ColumnType::String {
            length
        } else {
            8
        };
        let value = if value.is_null() {
            &[][..]
        } else {
            unsafe { slice::from_raw_parts(value, length) }
        };
        set(
            unsafe { data(row, column) },
            column,
            value,
            Live(row),
            self.table.warning,
        );
    }
}

/// `swoole_hash_php` (DJB "times 33"), as upstream's default.
fn djb(key: &[u8], compared: usize) -> u64 {
    key[..compared].iter().fold(5381u64, |hash, &byte| {
        hash.wrapping_mul(33).wrapping_add(u64::from(byte))
    })
}

fn collide(_: &[u8], _: usize) -> u64 {
    0
}

/// A table whose header is in heap memory (C++ uses shared memory; the logic is the
/// same) and whose arena is a mapping.
struct Owned {
    table: *mut Table,
    handle: Handle,
    arena: *mut std::ffi::c_void,
    arena_len: usize,
}

impl Owned {
    fn new(rows: u32, conflict: f32) -> Self {
        #[expect(clippy::cast_ptr_alignment, reason = "alloc honours Table's layout")]
        let table = unsafe { alloc(Alloc::new::<Table>()) }.cast::<Table>();
        assert!(!table.is_null());
        assert!(
            Table::init(
                unsafe { &mut *table.cast() },
                rows,
                conflict,
                djb,
                record_warning,
                record_error
            )
            .is_some()
        );
        Owned {
            table,
            handle: Handle::new(unsafe { &mut *table }),
            arena: ptr::null_mut(),
            arena_len: 0,
        }
    }

    fn get(&self) -> &Handle {
        &self.handle
    }

    fn get_mut(&mut self) -> &mut Handle {
        &mut self.handle
    }

    fn create(&mut self) -> bool {
        let size = self.get().arena_size();
        if size == 0 {
            return false;
        }
        let mut arena = crate::memory::members::Shm::malloc(size);
        let payload = arena.as_ptr();
        let created = self.handle.create(&mut arena);
        if created {
            self.arena = payload;
            self.arena_len = size;
        }
        arena.free();
        created
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        let created = self.get().ready();
        let mut arena = self.handle.destroy();
        assert_eq!(!arena.is_null(), created);
        assert!(arena.is_null() || arena.as_ptr() == self.arena);
        // Other processes sharing the header see the table destroyed.
        assert!(!self.get().ready());
        arena.free();
        unsafe { dealloc(self.table.cast(), Alloc::new::<Table>()) };
    }
}

fn three_columns(rows: u32, conflict: f32) -> Owned {
    let mut table = Owned::new(rows, conflict);
    assert!(table.get_mut().add_column(b"id", TYPE_INT, 0));
    assert!(table.get_mut().add_column(b"name", TYPE_STRING, 32));
    assert!(table.get_mut().add_column(b"score", TYPE_FLOAT, 0));
    assert!(table.create());
    table
}

fn put(table: &Handle, key: &[u8], id: i64) -> i32 {
    let (mut lock, mut flags) = (ptr::null_mut(), -1);
    let row = table.set(key, &mut lock, Some(&mut flags));
    assert!(!row.is_null() && !lock.is_null());
    let column = table.column(b"id").unwrap();
    unsafe {
        table.set_value(row, column, (&raw const id).cast(), 0);
        unlock(lock);
    }
    flags
}

fn read(table: &Handle, key: &[u8]) -> Option<i64> {
    let mut lock = ptr::null_mut();
    let row = table.get(key, &mut lock);
    let value = (!row.is_null())
        .then(|| unsafe { get_number(row, table.column(b"id").unwrap()) }.cast_signed());
    unsafe { unlock(lock) };
    value
}

#[test]
fn make_clamps_rows_and_conflict_as_upstream() {
    for (rows, size) in [(0, 64), (65, 128), (1024, 1024), (0x9000_0000, 0x8000_0000)] {
        assert_eq!(Owned::new(rows, 0.2).get().size(), size);
    }
    assert!((Owned::new(64, 1.2).get().conflict_proportion() - 1.0).abs() < f32::EPSILON);
    assert!((Owned::new(64, 0.1).get().conflict_proportion() - 0.2).abs() < f32::EPSILON);
    assert!((Owned::new(64, 0.5).get().conflict_proportion() - 0.5).abs() < f32::EPSILON);
}

#[test]
fn columns_reject_duplicates_and_keep_their_offsets() {
    let mut table = Owned::new(64, 0.2);
    let t = table.get_mut();
    assert!(t.add_column(b"integer", TYPE_INT, 0));
    assert!(t.add_column(b"binary", TYPE_STRING, 12));
    assert!(!t.add_column(b"integer", TYPE_FLOAT, 0));
    assert!(t.add_column(b"field\0name", TYPE_STRING, 4));
    assert!(!t.add_column(b"bad", 8, 0));
    assert_eq!(
        warnings(),
        [
            "Table::add_column(): column[integer] already exists",
            "Table::add_column(): unknown column type"
        ]
    );
    assert_eq!((t.columns().len(), t.column_size()), (3, 3));
    let integer = t.column(b"integer").unwrap();
    assert_eq!(
        (integer.kind, integer.width, integer.index),
        (ColumnType::Int, 8, 0)
    );
    let binary = t.column(b"binary").unwrap();
    assert_eq!((binary.width, binary.index), (16, 8));
    assert_eq!(t.column(b"field\0name").unwrap().index, 24);
    assert!(t.column(b"field").is_none());
    assert!(table.create());
    assert!(!table.get_mut().add_column(b"late", TYPE_INT, 0));
    assert!(!table.create());
}

#[test]
fn sizes_match_upstream_accounting() {
    for (rows, conflict, width) in [(64, 0.2, 0), (1024, 0.2, 9), (128, 1.0, 13), (65, 0.5, 31)] {
        let mut table = Owned::new(rows, conflict);
        assert!(table.get_mut().add_column(b"s", TYPE_STRING, width));
        let size = table.get().size();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "upstream's float row count"
        )]
        let all = (size as f32 * (1.0 + conflict)) as usize;
        let row = (80 + width + 4).next_multiple_of(8);
        let total = all * row + 48 + (all - size) * 24 + size * 8;
        assert_eq!(table.get().memory_total(), total);
        assert!(table.create());
        assert_eq!(table.get().memory_size(), total);
        assert_eq!(table.get().total_slices() as usize, all - size);
        assert_eq!(table.get().available_slices(), table.get().total_slices());
        assert!(table.arena_len >= total);
    }
}

#[test]
fn set_get_del_and_counters() {
    let table = three_columns(64, 0.2);
    let t = table.get();
    assert_eq!(put(t, b"a", 1), NEW_ROW);
    assert_eq!(put(t, b"a", 2), 0);
    assert_eq!(put(t, b"b", 3), NEW_ROW);
    assert_eq!(
        (read(t, b"a"), read(t, b"b"), read(t, b"c")),
        (Some(2), Some(3), None)
    );
    assert!(t.exists(b"a") && !t.exists(b"c"));
    assert_eq!(t.count(), 2);
    assert!(t.del(b"a") && !t.del(b"a") && !t.del(b"c"));
    assert_eq!((t.count(), read(t, b"a")), (1, None));
    assert_eq!(
        t.stats(),
        Stats {
            insert_count: 2,
            update_count: 1,
            delete_count: 1,
            ..Stats::default()
        }
    );
}

#[test]
fn only_nonempty_keys_that_fit_the_row_are_accepted() {
    let table = three_columns(64, 0.2);
    let t = table.get();
    let key = [b'q'; KEY_SIZE];
    let valid = &key[..KEY_SIZE - 1];
    put(t, valid, 7);
    for invalid in [&key[..0], &key[..]] {
        let mut lock = ptr::null_mut();
        assert!(t.set(invalid, &mut lock, None).is_null());
        assert!(lock.is_null());
        assert!(t.get(invalid, &mut lock).is_null());
        assert!(lock.is_null());
        assert!(!t.exists(invalid) && !t.del(invalid));
    }
    assert!(t.exists(valid) && t.del(valid));
}

#[test]
fn collisions_chain_and_deleting_the_root_promotes_the_next() {
    let mut table = three_columns(64, 0.2);
    table.get_mut().set_hash(collide);
    let t = table.get();
    assert_eq!(put(t, b"k0", 0), NEW_ROW);
    assert_eq!(put(t, b"k1", 1), NEW_ROW);
    assert_eq!(put(t, b"k2", 2), NEW_ROW | CONFLICT);
    assert_eq!(put(t, b"k2", 5), CONFLICT);
    let stats = t.stats();
    assert_eq!((stats.conflict_count, stats.conflict_max_level), (2, 2));
    assert_eq!(t.available_slices() + 2, t.total_slices());
    let id = t.column(b"id").unwrap();
    let root = t.getdel(b"k0", None).unwrap();
    assert_eq!(field_number(id.field(&root)), 0);
    assert_eq!(unsafe { row_key(t.by_index(0)) }, b"k1");
    assert_eq!((read(t, b"k1"), read(t, b"k2")), (Some(1), Some(5)));
    assert_eq!(t.getdel(b"k2", Some(id)).unwrap(), 5_i64.to_ne_bytes());
    assert!(t.del(b"k1"));
    assert_eq!((t.count(), t.available_slices()), (0, t.total_slices()));
    assert!(t.by_index(0).is_null());
}

#[test]
fn failed_pool_lock_preserves_collision_rows_and_pool_capacity() {
    let mut table = three_columns(64, 0.2);
    table.get_mut().set_hash(collide);
    table.get_mut().table.mutex.reset_errorchecking();
    let t = table.get();
    put(t, b"root", 1);
    put(t, b"collision", 2);
    let spare = t.available_slices();

    assert_eq!(t.mutex.lock(), Ok(()));
    assert_eq!(t.available_slices(), 0);
    assert!(!t.lock_set(b"new").unwrap().found());
    assert_eq!(ERRORS.with(RefCell::take), [libc::EDEADLK]);
    assert!(!t.del(b"root"));
    assert!(!t.del(b"collision"));
    assert_eq!(t.mutex.unlock(), Ok(()), "the original lock is still held");

    assert_eq!(t.available_slices(), spare);
    assert_eq!(
        (read(t, b"root"), read(t, b"collision")),
        (Some(1), Some(2))
    );
    assert_eq!((t.count(), t.stats().delete_count), (2, 0));
}

#[test]
fn failed_iterator_lock_preserves_the_cursor() {
    let mut table = three_columns(64, 0.2);
    table.get_mut().table.iterator_mutex.reset_errorchecking();
    let t = table.get();
    put(t, b"only", 1);
    t.forward();
    assert_eq!(t.current_row().unwrap().key(), b"only");

    assert_eq!(t.iterator_mutex.lock(), Ok(()));
    t.rewind();
    assert!(t.current_row().is_none());
    assert_eq!(
        t.iterator_mutex.unlock(),
        Ok(()),
        "the original lock is still held"
    );

    assert_eq!(t.current_row().unwrap().key(), b"only");
    t.forward();
    assert_eq!(t.current_row().unwrap().key(), b"");
}

#[test]
fn exhaustion_keeps_the_root_locked_and_flags_untouched() {
    let mut table = three_columns(64, 0.2);
    table.get_mut().set_hash(collide);
    let t = table.get();
    let capacity = t.total_slices() as usize + 1;
    for i in 0..capacity {
        put(t, format!("full{i}").as_bytes(), 0);
    }
    let (mut lock, mut flags) = (ptr::null_mut(), 717);
    assert!(t.set(b"exhausted", &mut lock, Some(&mut flags)).is_null());
    assert_eq!((flags, lock, t.available_slices()), (717, t.by_index(0), 0));
    assert_eq!(
        unsafe { (*lock).lock_owner.load(Ordering::Relaxed) },
        std::process::id()
    );
    assert_eq!(
        ERRORS.with(|e| e.borrow_mut().drain(..).collect::<Vec<_>>()),
        [501]
    );
    unsafe { unlock(lock) };
    assert_eq!(t.count(), capacity);
}

#[test]
fn iteration_visits_every_row_once_including_chains() {
    let mut table = three_columns(64, 0.2);
    let hashes: [Hash; 2] = [djb, collide];
    for hash in hashes {
        table.get_mut().set_hash(hash);
        let t = table.get();
        let keys: Vec<Vec<u8>> = (0..10).map(|i| format!("key{i}").into_bytes()).collect();
        for (i, key) in keys.iter().enumerate() {
            put(t, key, i64::try_from(i).unwrap());
        }
        let mut seen = Vec::new();
        t.rewind();
        loop {
            t.forward();
            let key = t.current_row().unwrap().key().to_vec();
            if key.is_empty() {
                break;
            }
            seen.push(key);
        }
        seen.sort();
        assert_eq!(seen, keys);
        for key in &keys {
            assert!(t.del(key));
        }
    }
}

#[test]
fn values_clear_and_cut_strings_with_a_warning() {
    let table = three_columns(64, 0.2);
    let t = table.get();
    let (mut lock, name) = (ptr::null_mut(), t.column(b"name").unwrap());
    let row = t.set(b"golang", &mut lock, None);
    let long = [b'x'; 40];
    unsafe { t.set_value(row, name, long.as_ptr(), long.len()) };
    assert_eq!(unsafe { get_string(row, name) }, &long[..32]);
    assert_eq!(
        warnings(),
        ["TableRow::set_value(): [key=golang,field=name]string value is too long"]
    );
    let score = t.column(b"score").unwrap();
    let value = 4.5f64;
    unsafe { t.set_value(row, score, (&raw const value).cast(), 0) };
    assert_eq!(f64::from_bits(unsafe { get_number(row, score) }), 4.5);
    unsafe { t.clear_row(row) };
    assert_eq!(
        unsafe { (get_string(row, name), get_number(row, score)) },
        (&[][..], 0)
    );
    unsafe { t.set_value(row, name, ptr::null(), 9) };
    assert_eq!(unsafe { get_string(row, name) }, b"");
    unsafe { unlock(lock) };
}

#[test]
#[cfg_attr(miri, ignore = "Miri can't spawn a process")]
fn a_lock_whose_owner_died_is_taken_over() {
    let table = three_columns(64, 0.2);
    let t = table.get();
    put(t, b"java", 1);
    let mut child = std::process::Command::new("true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    let mut lock = ptr::null_mut();
    assert!(!t.get(b"java", &mut lock).is_null());
    unsafe { (*lock).lock_owner.store(pid, Ordering::Relaxed) };
    assert_eq!(read(t, b"java"), Some(1));
    assert_eq!(
        warnings(),
        [format!(
            "TableRow::lock(): lock process[{pid}] not exists, force unlock"
        )]
    );
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no kill")]
fn a_live_owner_lock_is_not_taken_over() {
    let table = three_columns(64, 0.2);
    let t = table.get();
    put(t, b"java", 1);
    let mut lock = ptr::null_mut();
    assert!(!t.get(b"java", &mut lock).is_null());
    let address = ptr::from_ref(t).expose_provenance();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (read_tx, read_rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let t = unsafe { &*ptr::with_exposed_provenance::<Handle>(address) };
        started_tx.send(()).unwrap();
        read_tx.send((read(t, b"java"), warnings())).unwrap();
    });
    started_rx.recv().unwrap();
    let blocked = read_rx.recv_timeout(std::time::Duration::from_millis(2_100));
    unsafe { unlock(lock) };
    assert_eq!(blocked, Err(std::sync::mpsc::RecvTimeoutError::Timeout));
    assert_eq!(
        read_rx.recv_timeout(std::time::Duration::from_secs(1)),
        Ok((Some(1), Vec::<String>::new()))
    );
    worker.join().unwrap();
}

#[test]
#[cfg_attr(miri, ignore = "Miri has no kill, which a contended row lock calls")]
fn threads_update_one_row_under_its_lock() {
    let table = three_columns(64, 0.2);
    put(table.get(), b"shared", 0);
    let address = ptr::from_ref(table.get()).expose_provenance();
    let workers: Vec<_> = (0..4)
        .map(|_| {
            std::thread::spawn(move || {
                let t = unsafe { &*ptr::with_exposed_provenance::<Handle>(address) };
                let id = t.column(b"id").unwrap();
                for _ in 0..1000 {
                    let mut lock = ptr::null_mut();
                    let row = t.get(b"shared", &mut lock);
                    let value = unsafe { get_number(row, id) } + 1;
                    unsafe { t.set_value(row, id, (&raw const value).cast(), 0) };
                    unsafe { unlock(lock) };
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    assert_eq!(read(table.get(), b"shared"), Some(4000));
}

#[test]
fn uncreated_tables_refuse_row_operations() {
    let table = Owned::new(64, 0.2);
    let t = table.get();
    let mut lock = ptr::null_mut();
    assert!(t.set(b"a", &mut lock, None).is_null() && lock.is_null());
    assert!(t.get(b"a", &mut lock).is_null() && !t.exists(b"a") && !t.del(b"a"));
    assert!(t.current_row().is_none() && !t.ready() && !t.is_created());
    assert_eq!((t.available_slices(), t.total_slices()), (0, 0));
    t.rewind();
    t.forward();
}

// Upstream's core-tests/src/memory/table.cpp, one test per TEST, with its inputs and
// expected values. `Upstream` is its `table_t`: a table with `id`, `name` (32 bytes)
// and `score` columns whose header and arena are shared mappings, as
// `Table::make` and `Table::create` lay them out, so forked children share it.

struct Entry {
    name: Vec<u8>,
    id: i64,
    score: f64,
}

fn row(name: &[u8], id: i64, score: f64) -> Entry {
    Entry {
        name: name.to_vec(),
        id,
        score,
    }
}

/// `Table::make(rows_size, conflict_proportion)`, its header in a shared mapping.
fn make(rows: u32, conflict: f32) -> *mut Table {
    let table = crate::memory::members::sw_shm_malloc(size_of::<Table>()).cast::<Table>();
    assert!(!table.is_null());
    assert!(
        Table::init(
            unsafe { &mut *table.cast() },
            rows,
            conflict,
            djb,
            record_warning,
            record_error
        )
        .is_some()
    );
    table
}

/// The handle of a table [`make`] made.
fn handle(table: *mut Table) -> Handle {
    Handle::new(unsafe { &mut *table })
}

/// `Table::destroy()`. The handle is taken, not passed: a handle argument's reference
/// into the header would have to outlive the call that unmaps the header.
fn destroy(table: *mut Table, handle: &mut Option<Handle>) {
    let mut handle = handle.take().unwrap();
    handle.destroy().free();
    drop(handle);
    // The mapping `make` made for the table, given up here.
    let mut mapping = unsafe {
        std::mem::transmute::<*mut std::ffi::c_void, crate::memory::members::Shm>(table.cast())
    };
    mapping.free();
}

struct Upstream(*mut Table, Option<Handle>);

impl Upstream {
    fn new(rows: u32) -> Self {
        let table = make(rows, 0.2);
        let mut this = handle(table);
        assert!(this.add_column(b"id", TYPE_INT, 0));
        assert!(this.add_column(b"name", TYPE_STRING, 32));
        assert!(this.add_column(b"score", TYPE_FLOAT, 0));
        assert!(
            crate::memory::members::swr_table_create(&mut this),
            "create failed"
        );
        Upstream(table, Some(this))
    }

    fn ptr(&self) -> &Handle {
        self.1.as_ref().unwrap()
    }

    fn ptr_mut(&mut self) -> &mut Handle {
        self.1.as_mut().unwrap()
    }

    fn set(&self, key: &str, value: &Entry) -> bool {
        let table = self.ptr();
        let mut lock = ptr::null_mut();
        let row = table.set(key.as_bytes(), &mut lock, None);
        if row.is_null() {
            unsafe { unlock(lock) };
            return false;
        }
        let column = |name: &[u8]| table.column(name).unwrap();
        unsafe {
            table.set_value(row, column(b"id"), (&raw const value.id).cast(), 8);
            table.set_value(row, column(b"name"), value.name.as_ptr(), value.name.len());
            table.set_value(row, column(b"score"), (&raw const value.score).cast(), 8);
            unlock(lock);
        }
        true
    }

    fn get(&self, key: &str) -> Entry {
        let table = self.ptr();
        let mut lock = ptr::null_mut();
        let found = table.get(key.as_bytes(), &mut lock);
        let column = |name: &[u8]| table.column(name).unwrap();
        let mut result = row(b"", 0, 0.0);
        if !found.is_null() {
            unsafe {
                result.id = get_number(found, column(b"id")).cast_signed();
                result.score = f64::from_bits(get_number(found, column(b"score")));
                result.name = get_string(found, column(b"name")).to_vec();
            }
        }
        unsafe { unlock(lock) };
        result
    }

    fn del(&self, key: &str) -> bool {
        self.ptr().del(key.as_bytes())
    }

    fn exists(&self, key: &str) -> bool {
        let mut lock = ptr::null_mut();
        let row = self.ptr().get(key.as_bytes(), &mut lock);
        unsafe { unlock(lock) };
        !row.is_null()
    }

    fn count(&self) -> usize {
        self.ptr().count()
    }

    /// A table filled by `create_table`.
    fn colliding(rows: u32) -> Self {
        let mut table = Upstream::new(rows);
        table.create_table();
        table
    }

    /// `create_table`: five rows that all hash to 1.
    fn create_table(&mut self) {
        self.ptr_mut().set_hash(one);
        let table = &*self;
        assert!(table.set("php", &row(b"php", 1, 1.245)));
        assert!(table.set("java", &row(b"java", 2, JAVA_SCORE)));
        assert!(table.set("c++", &row(b"c++", 3, 4.888)));
        assert!(table.set("js", &row(b"js", 9, 6565.0)));
        assert!(table.set("golang", &row(b"golang", 4, 9.888)));
    }

    fn used_slices(&self) -> usize {
        (self.ptr().total_slices() - self.ptr().available_slices()) as usize
    }
}

impl Drop for Upstream {
    fn drop(&mut self) {
        destroy(self.0, &mut self.1);
    }
}

fn one(_: &[u8], _: usize) -> u64 {
    1
}

const TEST_TABLE_SIZE: u32 = 128;
#[expect(clippy::approx_constant, reason = "upstream's literal, not pi")]
const JAVA_SCORE: f64 = 3.141_592_6;
const TEST_JPG_MD5SUM: &str = "64a42b4c0f3c65a14c23b60d3880a917";

/// `TEST(table, create)`.
#[test]
fn table_create() {
    let mut table = Upstream::new(1024);
    assert!(!crate::memory::members::swr_table_create(table.ptr_mut())); // create again should fail
    let ptr = table.ptr();
    assert!(ptr.memory_size() > ptr.size() * ptr.column_size());
    assert!(table.set("php", &row(b"php", 1, 1.245)));
    assert!(table.set("java", &row(b"java", 2, JAVA_SCORE)));
    assert!(table.set("c++", &row(b"c++", 3, 4.888)));
    assert_eq!(table.count(), 3);
    let r1 = table.get("java");
    assert_eq!(r1.id, 2);
    assert_eq!(r1.score.to_bits(), JAVA_SCORE.to_bits());
    assert_eq!(r1.name, b"java");
    assert!(ptr.column(b"not-exists").is_none());
    assert!(table.exists("php"));
    assert!(table.del("php"));
    assert!(!table.exists("php"));
    assert!(!table.del("not-exists"));
    // Test with a string that is longer than the column size
    let long = format!("golang {TEST_JPG_MD5SUM}{TEST_JPG_MD5SUM}");
    assert!(table.set("golang", &row(long.as_bytes(), 3, 4.888)));
    warnings();
}

/// `start_iterator`: every row the iterator yields exists, and it yields `count()`.
fn start_iterator(ptr: &Handle) {
    ptr.rewind();
    let mut count = 0;
    loop {
        ptr.forward();
        let row = ptr.current_row().unwrap();
        let key = row.key();
        if key.is_empty() {
            break;
        }
        assert!(ptr.exists(key));
        count += 1;
    }
    assert_eq!(count, ptr.count());
}

/// `TEST(table, iterator)`.
#[test]
fn table_iterator() {
    let table = Upstream::new(1024);
    table.set("php", &row(b"php", 1, 1.245));
    table.set("java", &row(b"java", 2, JAVA_SCORE));
    table.set("c++", &row(b"c++", 3, 4.888));
    start_iterator(table.ptr());
}

/// `TEST(table, iterator_2)`: every key hashes to 1.
#[test]
fn table_iterator_2() {
    let mut table = Upstream::new(1024);
    table.ptr_mut().set_hash(one);
    table.set("php", &row(b"php", 1, 1.245));
    table.set("java", &row(b"java", 2, JAVA_SCORE));
    table.set("c++", &row(b"c++", 3, 4.888));
    start_iterator(table.ptr());
}

/// `TEST(table, conflict1)`.
#[test]
fn table_conflict1() {
    let mut table = Upstream::new(TEST_TABLE_SIZE);
    assert!(!table.exists("swift"));
    table.create_table();
    assert!(!table.exists("kotlin"));
    assert!(table.del("php"));
    assert!(!table.exists("php"));
    assert!(table.set("rust", &row(b"rust", 5, 9.888)));
    assert!(table.del("golang"));
    assert!(!table.exists("golang"));
    assert!(table.set("erlang", &row(b"erlang", 6, 12.888)));
    assert!(table.del("java"));
    assert!(!table.exists("java"));
    assert_eq!(table.used_slices(), table.count() - 1);
}

/// `TEST(table, conflict2)`.
#[test]
fn table_conflict2() {
    let table = Upstream::colliding(TEST_TABLE_SIZE);
    assert!(table.del("java"));
    assert!(!table.exists("java"));
    assert!(table.set("rust", &row(b"rust", 5, 9.888)));
    assert!(table.del("golang"));
    assert!(!table.exists("golang"));
    assert!(table.set("erlang", &row(b"erlang", 6, 12.888)));
    assert_eq!(table.used_slices(), table.count() - 1);
}

/// `TEST(table, conflict3)`.
#[test]
fn table_conflict3() {
    let table = Upstream::colliding(TEST_TABLE_SIZE);
    assert!(table.del("golang"));
    assert!(table.set("erlang", &row(b"erlang", 6, 12.888)));
    assert!(table.del("java"));
    assert_eq!(table.used_slices(), table.count() - 1);
}

/// `TEST(table, conflict4)`.
#[test]
fn table_conflict4() {
    let table = Upstream::colliding(TEST_TABLE_SIZE);
    assert!(table.del("c++"));
    assert!(table.set("rust", &row(b"rust", 5, 9.888)));
    assert!(table.del("golang"));
    assert!(table.set("erlang", &row(b"erlang", 6, 12.888)));
    assert!(table.del("java"));
    assert_eq!(table.used_slices(), table.count() - 1);
}

/// `TEST(table, get_value)`: clearing a string column keeps its bytes, which
/// `ASSERT_STREQ` reads up to their NUL.
#[test]
fn table_get_value() {
    let table = Upstream::colliding(TEST_TABLE_SIZE);
    let ptr = table.ptr();
    let mut lock = ptr::null_mut();
    let row = ptr.get(b"php", &mut lock);
    unsafe { unlock(lock) };
    let column_id = ptr.column(b"id").unwrap();
    let column_name = ptr.column(b"name").unwrap();
    let column_score = ptr.column(b"score").unwrap();
    let streq = |expected: &std::ffi::CStr| {
        assert_eq!(unsafe { get_c_string(row, column_name) }, expected);
    };
    streq(c"php");
    assert_eq!(
        f64::from_bits(unsafe { get_number(row, column_score) }),
        1.245
    );
    assert_eq!(unsafe { get_number(row, column_id) }.cast_signed(), 1);
    clear(unsafe { data(row, column_id) }, column_id);
    clear(unsafe { data(row, column_name) }, column_name);
    clear(unsafe { data(row, column_score) }, column_score);
    streq(c"php");
    assert_eq!(
        f64::from_bits(unsafe { get_number(row, column_score) }),
        0.0
    );
    assert_eq!(unsafe { get_number(row, column_id) }.cast_signed(), 0);
}

/// `TEST(table, lock)`: four threads in turn take the row's lock and release it.
#[test]
#[cfg_attr(miri, ignore = "Miri has no kill, which a contended row lock calls")]
fn table_lock() {
    let table = Upstream::colliding(TEST_TABLE_SIZE);
    let address = ptr::from_ref(table.ptr()).expose_provenance();
    for _ in 0..=3 {
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let ptr = unsafe { &*ptr::with_exposed_provenance::<Handle>(address) };
                    let mut lock = ptr::null_mut();
                    let row = ptr.get(b"php", &mut lock);
                    let value = unsafe { get_c_string(row, ptr.column(b"name").unwrap()) };
                    assert_eq!(value, c"php");
                    unsafe { unlock(lock) };
                })
                .join()
                .unwrap();
        });
    }
}

/// `TEST(table, size_limit)`.
#[test]
fn table_size_limit() {
    let t1 = make(0x9000_0000, 1.2);
    let mut h1 = handle(t1);
    assert_eq!(h1.size(), 0x8000_0000);
    assert_eq!(h1.conflict_proportion(), 1.0);
    assert!(!h1.add_column(b"bad_field", 8, 0));
    let t2 = make(1024, 0.1);
    let h2 = handle(t2);
    assert_eq!(h2.size(), 1024);
    assert_eq!(h2.conflict_proportion(), 0.2f32);
    destroy(t1, &mut Some(h1));
    destroy(t2, &mut Some(h2));
    warnings();
}

/// Waits for `child` and returns its exit status.
fn wait(child: libc::pid_t) -> c_int {
    assert!(child > 0);
    let mut status = 0;
    assert_eq!(unsafe { libc::waitpid(child, &raw mut status, 0) }, child);
    assert!(libc::WIFEXITED(status));
    libc::WEXITSTATUS(status)
}

/// `TEST(table, lock_crash)`: a child exits holding the row's lock; the parent
/// still gets the row.
#[test]
#[cfg_attr(miri, ignore = "Miri has no fork")]
fn table_lock_crash() {
    let table = Upstream::colliding(TEST_TABLE_SIZE);
    let ptr = table.ptr();
    let child = unsafe { libc::fork() };
    if child == 0 {
        let mut lock = ptr::null_mut();
        ptr.get(b"java", &mut lock);
        // Do not leave the parent's PID in shared memory if the child crashes.
        if unsafe { (*lock).lock_owner.load(Ordering::Relaxed) } != std::process::id() {
            unsafe { libc::_exit(1) };
        }
        unsafe { libc::usleep(5) };
        unsafe { libc::_exit(200) }; // Simulate a crash in the child process, no release lock
    }
    assert_eq!(wait(child), 200);
    let mut lock = ptr::null_mut();
    assert!(!ptr.get(b"java", &mut lock).is_null());
    assert_eq!(
        unsafe { (*lock).lock_owner.load(Ordering::Relaxed) },
        std::process::id()
    );
    unsafe { unlock(lock) };
}

/// `TEST(table, lock_race)`: a child and the parent take the row's lock at once.
#[test]
#[cfg_attr(miri, ignore = "Miri has no fork")]
fn table_lock_race() {
    let table = Upstream::colliding(TEST_TABLE_SIZE);
    let ptr = table.ptr();
    let child = unsafe { libc::fork() };
    if child == 0 {
        let mut lock = ptr::null_mut();
        let found = !ptr.get(b"java", &mut lock).is_null();
        unsafe { libc::usleep(5) };
        unsafe { unlock(lock) };
        unsafe { libc::_exit(c_int::from(!found)) };
    }
    let mut lock = ptr::null_mut();
    assert!(!ptr.get(b"java", &mut lock).is_null());
    unsafe { unlock(lock) };
    assert_eq!(wait(child), 0);
}

/// The guards: a new row's flag, typed reads and writes, the unlock on drop,
/// the iterator's copy, and another table's column reading as empty rather
/// than past the row.
#[test]
fn guards_read_and_write_locked_rows() {
    let table = three_columns(64, 0.2);
    let t = table.get();
    let column = |name: &[u8]| t.column(name).unwrap();
    let (id, name, score) = (column(b"id"), column(b"name"), column(b"score"));
    let mut row = t.lock_set(b"k").unwrap();
    assert!(row.found() && row.is_new());
    row.set_number(id, 7);
    row.set_bytes(name, b"seven");
    row.set_number(score, 1.5f64.to_bits());
    row.set_bytes(id, b"ignored");
    drop(row);
    let mut row = t.lock_set(b"k").unwrap();
    assert!(!row.is_new());
    assert_eq!((row.number(id), row.bytes(name)), (7, &b"seven"[..]));
    assert_eq!(f64::from_bits(row.number(score)), 1.5);
    row.clear_row(t.columns());
    assert_eq!((row.number(id), row.bytes(name)), (0, &b""[..]));
    drop(row);
    assert!(!t.lock_get(b"none").unwrap().found());
    let mut wide = Owned::new(64, 0.2);
    assert!(wide.get_mut().add_column(b"pad", TYPE_STRING, 512));
    assert!(wide.get_mut().add_column(b"far", TYPE_STRING, 64));
    let far = wide.get().column(b"far").unwrap();
    assert_eq!(t.lock_get(b"k").unwrap().bytes(far), b"");
    // Every guard above unlocked its bucket, or this would keep spinning.
    assert!(t.lock_set(b"k").unwrap().found());
    assert_eq!(warnings(), Vec::<String>::new());
    t.rewind();
    t.forward();
    let current = t.current_row().unwrap();
    assert_eq!((current.key(), current.number(id)), (&b"k"[..], 0));
    t.forward();
    assert_eq!(t.current_row().unwrap().key(), b"");
}
