//! The frame of an internal function call, parsed as Zend's fast ZPP macros do.
mod ext;

use crate::{
    Array, Class, Value, ZStr,
    helpers::CText,
    sys::{
        self, IS_FALSE, IS_NULL, IS_RESOURCE, IS_TRUE, zend_execute_data, zend_long, zend_object,
        zend_string, zval,
    },
};
use std::{
    ffi::{CStr, c_int},
    ptr,
};

// Zend's parameter parsing and its errors. Each reads the executing frame
// (`EG(current_execute_data)`) for the function it names or for its typing
// mode, so they are private: only `Call`'s methods call them, from the handler
// Zend passed that frame. The parsers' coercions run inside `zend_try`
// (nonzero for a bailout), since a deprecation runs the user error handler.
unsafe extern "C" {
    /// `GC_FLAGS(object) & IS_OBJ_DESTRUCTOR_CALLED`: it reads the live
    /// object's header only.
    safe fn swr_zend_object_destructor_called(object: crate::ObjectRef<'_>) -> bool;
    /// `zend_parse_arg_long_slow` of the live argument into `out`; `parsed`
    /// says whether it converted. A coerced argument is replaced in its slot.
    safe fn swr_zend_try_parse_long(
        arg: &Value,
        out: &mut zend_long,
        n: u32,
        parsed: &mut bool,
    ) -> c_int;
    /// `zend_parse_arg_bool_slow`, as [`swr_zend_try_parse_long`].
    safe fn swr_zend_try_parse_bool(
        arg: &Value,
        out: &mut bool,
        n: u32,
        parsed: &mut bool,
    ) -> c_int;
    /// `zend_parse_arg_double_slow`, as [`swr_zend_try_parse_long`].
    safe fn swr_zend_try_parse_double(
        arg: &Value,
        out: &mut f64,
        n: u32,
        parsed: &mut bool,
    ) -> c_int;
    /// `zend_parse_arg_str_slow`, as [`swr_zend_try_parse_long`]: `out` names
    /// the converted string, which the argument's slot keeps.
    safe fn swr_zend_try_parse_str(
        arg: &Value,
        out: &mut *mut zend_string,
        n: u32,
        parsed: &mut bool,
    ) -> c_int;
    /// `zend_parse_arg_str_or_long_slow`, as [`swr_zend_try_parse_str`], with
    /// `long` written for an int.
    safe fn swr_zend_try_parse_str_or_long(
        arg: &Value,
        string: &mut *mut zend_string,
        long: &mut zend_long,
        n: u32,
        parsed: &mut bool,
    ) -> c_int;
    /// `zend_wrong_parameters_count_error`: an `ArgumentCountError`.
    safe fn zend_wrong_parameters_count_error(min: u32, max: u32);
    /// `zend_wrong_parameter_type_error`: the `TypeError` naming the live
    /// argument and what was expected, which indexes Zend's table of names.
    safe fn zend_wrong_parameter_type_error(n: u32, expected: Expected, arg: &Value);
    /// `zend_wrong_parameter_class_error`: the `TypeError` naming the class
    /// and the live argument; Zend copies both names.
    safe fn zend_wrong_parameter_class_error(n: u32, name: CText<'_>, arg: &Value);
    /// `zend_argument_type_error(n, format, ...)`: called only with `"%s"`
    /// and the message, which Zend copies.
    safe fn zend_argument_type_error(n: u32, format: CText<'_>, ...);
    /// `zend_argument_value_error`, as [`zend_argument_type_error`].
    safe fn zend_argument_value_error(n: u32, format: CText<'_>, ...);
}

/// `zend_argument_value_error(n, "%s", message)` for argument `n` of the function
/// running in C's frame, where Rust holds no [`Call`]: a `ValueError` naming it.
pub fn argument_value_error(n: u32, message: &CStr) {
    zend_argument_value_error(n, c"%s".into(), CText::from(message));
}

/// Each discriminant comes from bindgen over the installed Zend headers (zend-sys/build.rs).
/// Zend reads its own type-name table in `zend_wrong_parameter_type_error`.
#[derive(Clone, Copy)]
#[repr(u32)]
pub(crate) enum Expected {
    Long = sys::_zend_expected_type_Z_EXPECTED_LONG,
    Bool = sys::_zend_expected_type_Z_EXPECTED_BOOL,
    BoolOrNull = sys::_zend_expected_type_Z_EXPECTED_BOOL_OR_NULL,
    String = sys::_zend_expected_type_Z_EXPECTED_STRING,
    StringOrNull = sys::_zend_expected_type_Z_EXPECTED_STRING_OR_NULL,
    StringOrLong = sys::_zend_expected_type_Z_EXPECTED_STRING_OR_LONG,
    Path = sys::_zend_expected_type_Z_EXPECTED_PATH,
    Double = sys::_zend_expected_type_Z_EXPECTED_DOUBLE,
    Array = sys::_zend_expected_type_Z_EXPECTED_ARRAY,
    ArrayOrNull = sys::_zend_expected_type_Z_EXPECTED_ARRAY_OR_NULL,
    ArrayOrString = sys::_zend_expected_type_Z_EXPECTED_ARRAY_OR_STRING,
    Resource = sys::_zend_expected_type_Z_EXPECTED_RESOURCE,
    Object = sys::_zend_expected_type_Z_EXPECTED_OBJECT,
}

/// Zval slots `zend_execute_data` occupies before the first argument
/// (`ZEND_CALL_FRAME_SLOT`).
const FRAME_SLOT: usize = size_of::<zend_execute_data>().div_ceil(size_of::<zval>());

/// [`Call::array_or_str`]'s argument.
pub enum ArrayOrStr<'a> {
    Array(&'a Array),
    Str(&'a ZStr),
}

/// The arguments did not parse; Zend has raised the error (or a user error
/// handler bailed out of a coercion's deprecation, which is deferred).
#[derive(Debug)]
pub struct Invalid;

/// A ZPP slow-path coercion inside `zend_try`: whether it parsed. Coercions
/// raise deprecations, which run the user error handler.
/// `parse` is one of the shim's `swr_zend_try_parse_*`, whose output is a `T`.
/// # Errors
/// That handler bailed out; the bailout is deferred and nothing more is raised.
#[cold]
fn coerce<T>(
    parse: extern "C" fn(&Value, &mut T, u32, &mut bool) -> c_int,
    arg: &Value,
    out: &mut T,
    n: u32,
) -> Result<bool, Invalid> {
    let mut parsed = false;
    let bailed = parse(arg, out, n, &mut parsed);
    match crate::bailout::trapped(bailed) {
        Ok(()) => Ok(parsed),
        Err(bailout) => {
            bailout.defer();
            Err(Invalid)
        }
    }
}

/// A call's return slot, lent to C for the call: it holds a valid zval the call
/// owns (Zend's null, or what a `set_*` put there), which nothing outside this
/// crate can borrow, so C may write, release or replace it, as a handler's
/// `return_value` is used. One pointer wide, as C takes a `zval *`.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct ReturnSlot<'a>(&'a Value);

/// A call's frame, lent to C for the call: the live `execute_data` Zend passed
/// the handler, with its function, `$this` and arguments, which C may parse as
/// a handler's own `ZEND_PARSE_PARAMETERS` block does. One pointer wide, as C
/// takes a `zend_execute_data *`.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct CallFrame<'a>(
    *mut zend_execute_data,
    std::marker::PhantomData<&'a zend_execute_data>,
);

/// One call of an internal function or method: what Zend passes a handler
/// (`INTERNAL_FUNCTION_PARAMETERS`), live for `'f`, the handler's run.
pub struct Call<'f> {
    pub(crate) frame: *mut zend_execute_data,
    live: std::marker::PhantomData<&'f zend_execute_data>,
    ret: &'f Value,
}

/// The frame Zend passes an internal function's handler (`execute_data`),
/// live for its call. Rust never makes one: it is a
/// [`Handler`](crate::arginfo::Handler)'s parameter, which Zend's call stands
/// for, and [`Call::run`] takes it with the call's [`Returned`].
#[repr(transparent)]
pub struct Entered<'a>(
    *mut zend_execute_data,
    std::marker::PhantomData<&'a zend_execute_data>,
);

/// The return slot Zend passes an internal function's handler with its
/// [`Entered`] frame (`return_value`), live for the call: never null, as Zend
/// passes every internal handler a slot, a temporary when the result goes unused.
#[repr(transparent)]
pub struct Returned<'a>(&'a Value);

impl<'f> Call<'f> {
    /// `body` over the call Zend passed a handler: its frame and return slot,
    /// which live for the handler, as the `Call` lent to `body` does.
    #[inline]
    pub fn run(
        Entered(frame, live): Entered<'f>,
        Returned(ret): Returned<'f>,
        body: impl FnOnce(&mut Self),
    ) {
        body(&mut Self { frame, live, ret });
    }

    /// The handler's frame, live for the call.
    #[inline]
    fn executing(&self) -> crate::opcode::Executing<'f> {
        crate::opcode::Executing(self.frame, self.live)
    }

    /// This thread runs PHP for as long as the call lasts.
    #[must_use]
    pub fn php(&self) -> crate::local::Php<'_> {
        crate::local::Php(std::marker::PhantomData)
    }

    /// `EX(This)`: its value is `$this` and its `u2` the argument count.
    #[inline]
    fn this_slot(&self) -> &'f Value {
        self.executing().this()
    }

    /// The return slot, live for the handler (`new`).
    #[must_use]
    #[inline]
    pub(crate) fn ret_slot(&self) -> &'f Value {
        self.ret
    }

    /// An owned snapshot of the return value, valid across later writes.
    #[must_use]
    #[inline]
    pub fn ret(&self) -> crate::Owned {
        self.ret_slot().referred().copy()
    }

    /// Edit a passed by-reference argument's array. The exclusive call borrow
    /// prevents retaining a borrow of any argument across this edit.
    ///
    /// ```compile_fail
    /// use swoole_rs_zend::Call;
    /// fn edit(call: &mut Call) {
    ///     let first = call.array_ref(1).unwrap().index(0).unwrap();
    ///     call.edit_arg_array(1, |array| for i in 0..64 { array.push_long(i); });
    ///     let _ = first.long();
    /// }
    /// ```
    pub fn edit_arg_array<R>(
        &mut self,
        n: u32,
        edit: impl FnOnce(&mut crate::ArrayMut) -> R,
    ) -> Option<R> {
        self.passed_arg(n)
            .then(|| self.arg_value(n).referred().edit_array_slot(edit))
            .flatten()
    }

    /// The passed arguments, which the frame holds for the call, lent to
    /// another call ([`crate::bailout::call`]).
    #[must_use]
    #[inline]
    pub fn args(&self) -> crate::Zvals<'_> {
        crate::Zvals::counted(self.arg(1), self.num_args())
    }

    /// `EX(func)`: the function this call runs, which Zend keeps for the call.
    #[must_use]
    #[inline]
    pub fn function(&self) -> crate::Function<'_> {
        // The handler's live frame, which runs a function.
        crate::Function(self.executing().func(), std::marker::PhantomData)
    }

    /// `ZEND_NUM_ARGS()`.
    #[must_use]
    #[inline]
    pub fn num_args(&self) -> u32 {
        // A call frame's `This.u2` holds the argument count.
        self.this_slot().u2()
    }

    /// `Z_OBJ_P(ZEND_THIS)`: null without an object (a static method).
    #[must_use]
    #[inline]
    pub fn this(&self) -> *mut zend_object {
        self.this_object().unwrap_or(ptr::null_mut())
    }

    /// `GC_FLAGS(Z_OBJ_P(ZEND_THIS)) & IS_OBJ_DESTRUCTOR_CALLED`: Zend is running
    /// `$this`'s destructor (`SW_PREVENT_USER_DESTRUCT`), not user code. False
    /// without a `$this`.
    #[must_use]
    #[inline]
    pub fn destructor_called(&self) -> bool {
        self.this_value()
            .and_then(Value::object_ref)
            .is_some_and(|this| swr_zend_object_destructor_called(this))
    }

    /// `ZVAL_COPY(&value, ZEND_THIS)`: `$this` with a reference of its own,
    /// or None without one (a static method).
    #[must_use]
    pub fn this_owned(&self) -> Option<crate::Owned> {
        self.this_value().map(Value::copy)
    }

    /// `$this`'s [`Custom`](crate::Custom) data, or None when `$this` is no `T`
    /// object (a static method). The frame holds `$this` for the call.
    #[must_use]
    #[inline]
    pub fn custom<T: crate::Custom>(&self) -> Option<&T> {
        self.this_slot().object_ref()?.custom()
    }

    /// `ZEND_THIS` holding an object, borrowed for the call, or None without
    /// one (a static method).
    #[must_use]
    #[inline]
    pub fn this_value(&self) -> Option<&Value> {
        Some(self.this_slot()).filter(|this| this.object().is_some())
    }

    /// `Z_OBJ_P(ZEND_THIS)`, or None without an object (a static method).
    #[inline]
    pub(crate) fn this_object(&self) -> Option<*mut zend_object> {
        self.this_slot().object()
    }

    /// `ZSTR_VAL(Z_OBJCE_P(ZEND_THIS)->name)`, or None without a `$this` (a
    /// static method).
    #[must_use]
    #[inline]
    pub fn class_name(&self) -> Option<&CStr> {
        self.this_value()?.class_name()
    }

    /// Property writes on `$this` under `scope` (`None` for none), or None
    /// without one (a static method). The frame holds `$this` for the call.
    #[must_use]
    #[inline]
    pub fn props(&self, scope: Option<&Class>) -> Option<crate::Props<'_>> {
        self.this_value()?.props(scope)
    }

    /// `ZEND_CALL_ARG(execute_data, n)`'s address, 1-based; a slot only when
    /// [`Call::passed_arg`].
    #[inline]
    pub(crate) fn arg(&self, n: u32) -> *mut zval {
        self.frame
            .cast::<zval>()
            .wrapping_add(FRAME_SLOT + (n as usize).wrapping_sub(1))
    }

    /// Whether argument `n` (1-based) was passed: `1..=num_args()`. Argument 0
    /// would be the frame's own last bytes, and one past the count is not
    /// part of the frame.
    #[inline]
    pub(crate) fn passed_arg(&self, n: u32) -> bool {
        n.wrapping_sub(1) < self.num_args()
    }

    /// Passed argument `n`, borrowed for the call.
    /// # Panics
    /// Argument `n` was not passed (the caller's arity check allows it).
    #[inline]
    pub(crate) fn arg_value(&self, n: u32) -> &Value {
        match self.args().values().get(n.wrapping_sub(1) as usize) {
            Some(value) => value,
            None => unpassed(n),
        }
    }

    /// `ZEND_PARSE_PARAMETERS_START(min, max)`'s count check.
    /// # Errors
    /// The count is outside `min..=max`; Zend has thrown an `ArgumentCountError`.
    #[inline]
    pub fn arity(&self, min: u32, max: u32) -> Result<(), Invalid> {
        let count = self.num_args();
        if (min..=max).contains(&count) {
            return Ok(());
        }
        zend_wrong_parameters_count_error(min, max);
        Err(Invalid)
    }

    /// `Z_PARAM_LONG` of argument `n` (1-based), or `default` when an optional
    /// argument was not passed.
    /// # Errors
    /// The argument is not an int under the caller's typing mode; Zend has thrown.
    #[inline]
    pub fn long(&self, n: u32, default: i64) -> Result<i64, Invalid> {
        if !self.passed_arg(n) {
            return Ok(default);
        }
        let arg = self.arg_value(n);
        if let Some(long) = arg.as_long() {
            return Ok(long);
        }
        let mut out = 0;
        if coerce(swr_zend_try_parse_long, arg, &mut out, n)? {
            return Ok(out);
        }
        Err(Self::wrong(n, arg, Expected::Long))
    }

    /// `Z_PARAM_BOOL` of argument `n` (1-based), or `default` when an optional
    /// argument was not passed.
    /// # Errors
    /// The argument is not a bool under the caller's typing mode; Zend has thrown.
    #[inline]
    pub fn bool(&self, n: u32, default: bool) -> Result<bool, Invalid> {
        if !self.passed_arg(n) {
            return Ok(default);
        }
        self.parse_bool(n, false)
            .map(|parsed| parsed.unwrap_or(false))
    }

    /// `Z_PARAM_BOOL_OR_NULL` of argument `n` (1-based): `None` when null or
    /// not passed.
    /// # Errors
    /// The argument is not a bool or null under the caller's typing mode; Zend
    /// has thrown.
    #[inline]
    pub fn bool_or_null(&self, n: u32) -> Result<Option<bool>, Invalid> {
        if !self.passed_arg(n) {
            return Ok(None);
        }
        self.parse_bool(n, true)
    }

    /// Passed argument `n` as a bool; a null is `None` when `nullable`, and
    /// is coerced (`false`, with Zend's deprecation) otherwise.
    fn parse_bool(&self, n: u32, nullable: bool) -> Result<Option<bool>, Invalid> {
        let arg = self.arg_value(n);
        match arg.kind() {
            IS_TRUE => return Ok(Some(true)),
            IS_FALSE => return Ok(Some(false)),
            IS_NULL if nullable => return Ok(None),
            _ => {}
        }
        let mut out = false;
        if coerce(swr_zend_try_parse_bool, arg, &mut out, n)? {
            return Ok(Some(out));
        }
        let expected = if nullable {
            Expected::BoolOrNull
        } else {
            Expected::Bool
        };
        Err(Self::wrong(n, arg, expected))
    }

    /// `Z_PARAM_STR` of argument `n` (1-based): a string the frame keeps alive
    /// (a coerced value replaces the argument), or `None` when an optional
    /// argument was not passed.
    /// # Errors
    /// The argument is not a string under the caller's typing mode; Zend has thrown.
    #[inline]
    pub fn str(&self, n: u32) -> Result<Option<*mut zend_string>, Invalid> {
        Ok(self.zstr(n)?.map(ZStr::as_ptr))
    }

    /// [`Call::str`], borrowed for the call.
    /// # Errors
    /// As [`Call::str`].
    #[inline]
    pub fn zstr(&self, n: u32) -> Result<Option<&ZStr>, Invalid> {
        if !self.passed_arg(n) {
            return Ok(None);
        }
        self.parse_str(n, Expected::String).map(Some)
    }

    /// Passed argument `n` as a string, reporting `expected` if it is none.
    #[inline]
    pub(crate) fn parse_str(&self, n: u32, expected: Expected) -> Result<&ZStr, Invalid> {
        self.arg_value(n)
            .str()
            .map_or_else(|| self.coerce_str(n, expected), Ok)
    }

    /// [`Self::parse_str`] of an argument that is no string.
    #[cold]
    fn coerce_str(&self, n: u32, expected: Expected) -> Result<&ZStr, Invalid> {
        let arg = self.arg_value(n);
        let mut out = ptr::null_mut();
        if coerce(swr_zend_try_parse_str, arg, &mut out, n)? {
            // Zend left the converted string (`out`) in the argument slot,
            // which keeps it for the call.
            if let Some(string) = arg.str() {
                return Ok(string);
            }
        }
        Err(Self::wrong(n, arg, expected))
    }

    /// `Z_PARAM_DOUBLE` of argument `n` (1-based), or `default` when an optional
    /// argument was not passed.
    /// # Errors
    /// The argument is not a float under the caller's typing mode; Zend has thrown.
    #[inline]
    pub fn double(&self, n: u32, default: f64) -> Result<f64, Invalid> {
        if !self.passed_arg(n) {
            return Ok(default);
        }
        let arg = self.arg_value(n);
        if let Some(double) = arg.as_double() {
            return Ok(double);
        }
        let mut out = 0.0;
        if coerce(swr_zend_try_parse_double, arg, &mut out, n)? {
            return Ok(out);
        }
        Err(Self::wrong(n, arg, Expected::Double))
    }

    /// `Z_PARAM_STRING` of argument `n` (1-based), or `default` when an optional
    /// argument was not passed. The bytes are NUL-terminated and live for the call.
    /// # Errors
    /// The argument is not a string under the caller's typing mode; Zend has thrown.
    #[inline]
    pub fn string<'a>(&'a self, n: u32, default: &'a [u8]) -> Result<&'a [u8], Invalid> {
        Ok(self.zstr(n)?.map_or(default, ZStr::bytes))
    }

    /// `Z_PARAM_ARRAY` of argument `n` (1-based), which must be passed.
    /// # Errors
    /// The argument is not an array; Zend has thrown.
    #[inline]
    pub fn array(&self, n: u32) -> Result<&Value, Invalid> {
        self.array_ref(n).map(|_| self.arg_value(n))
    }

    /// [`Call::array`]'s table, borrowed for the call.
    /// # Errors
    /// As [`Call::array`].
    #[inline]
    pub fn array_ref(&self, n: u32) -> Result<&Array, Invalid> {
        let arg = self.arg_value(n);
        arg.array()
            .ok_or_else(|| Self::wrong(n, arg, Expected::Array))
    }

    /// `Z_PARAM_ARRAY_HT_OR_STR` of argument `n` (1-based), which must be passed:
    /// its table, or its string (coerced under the caller's typing mode, the
    /// argument replaced, as [`Call::zstr`]).
    /// # Errors
    /// It is neither; Zend has thrown.
    pub fn array_or_str(&self, n: u32) -> Result<ArrayOrStr<'_>, Invalid> {
        if let Some(array) = self.arg_value(n).array() {
            return Ok(ArrayOrStr::Array(array));
        }
        self.parse_str(n, Expected::ArrayOrString)
            .map(ArrayOrStr::Str)
    }

    /// `Z_PARAM_RESOURCE` of argument `n` (1-based), which must be passed.
    /// # Errors
    /// The argument is not a resource; Zend has thrown.
    #[inline]
    pub fn resource(&self, n: u32) -> Result<&Value, Invalid> {
        let arg = self.arg_value(n);
        if arg.kind() == IS_RESOURCE {
            return Ok(arg);
        }
        Err(Self::wrong(n, arg, Expected::Resource))
    }

    /// `zend_argument_type_error(n, "%s", message)`: a `TypeError` naming argument `n`.
    #[inline]
    pub fn argument_type_error(&self, n: u32, message: &CStr) {
        zend_argument_type_error(n, c"%s".into(), CText::from(message));
    }

    /// `zend_argument_value_error(n, "%s", message)`: a `ValueError` naming argument `n`.
    #[inline]
    pub fn argument_value_error(&self, n: u32, message: &CStr) {
        zend_argument_value_error(n, c"%s".into(), CText::from(message));
    }

    /// Make by-reference argument `n` (1-based), which must be passed, hold
    /// `value`: `zval_ptr_dtor` of what it referred to, then `ZVAL_COPY_VALUE`.
    /// The exclusive borrow means nothing borrowed from an argument
    /// ([`Call::value`], [`Call::zstr`], [`Call::array_ref`], ...) is still
    /// used: what it held is released.
    #[inline]
    pub fn assign(&mut self, n: u32, value: crate::Owned) {
        // Nothing borrows what the slot holds (above): it reads null while
        // that is released, then takes over the value.
        self.arg_value(n).referred().lend_slot(|old| *old = value);
    }

    /// `Z_PARAM_OBJECT_OF_CLASS`'s report of argument `n` (1-based), which is
    /// no instance of the class registered as `name`.
    #[cold]
    pub fn wrong_class(&self, n: u32, name: &CStr, arg: &Value) {
        zend_wrong_parameter_class_error(n, name.into(), arg);
    }

    /// `ZEND_PARSE_PARAMETERS_END`'s report of a wrong argument.
    #[cold]
    fn wrong(n: u32, arg: &Value, expected: Expected) -> Invalid {
        // What `zend_wrong_parameter_error` does for `ZPP_ERROR_WRONG_ARG`.
        zend_wrong_parameter_type_error(n, expected, arg);
        Invalid
    }

    /// `RETVAL_LONG`.
    #[inline]
    pub fn set_long(&self, value: i64) {
        self.set_owned(crate::Owned::long(value));
    }

    /// `Z_PARAM_ZVAL` of argument `n` (1-based), or null when an optional
    /// argument was not passed.
    #[must_use]
    #[inline]
    pub fn zval(&self, n: u32) -> *mut zval {
        if !self.passed_arg(n) {
            return ptr::null_mut();
        }
        self.arg(n)
    }

    /// [`Call::zval`], borrowed for the call.
    #[must_use]
    #[inline]
    pub fn value(&self, n: u32) -> Option<&crate::Value> {
        self.passed_arg(n).then(|| self.arg_value(n))
    }

    /// The return slot (`return_value`).
    #[must_use]
    #[inline]
    pub fn return_value(&self) -> *mut zval {
        self.ret.as_ptr()
    }

    /// The return slot, lent to C for the call.
    #[must_use]
    #[inline]
    pub fn return_slot(&self) -> ReturnSlot<'_> {
        ReturnSlot(self.ret_slot())
    }

    /// The frame, lent to C for the call.
    #[must_use]
    #[inline]
    pub fn call_frame(&self) -> CallFrame<'_> {
        CallFrame(self.frame, std::marker::PhantomData)
    }

    /// `RETVAL_ZVAL(value, 0, 0)` of a value this owns.
    #[inline]
    pub fn set_owned(&self, value: crate::Owned) {
        // The return slot holds nothing that needs releasing.
        self.ret_slot().put(value);
    }

    /// `RETVAL_STR(string)`: the return slot takes over its reference.
    #[inline]
    pub fn set_zstring(&self, string: crate::ZString) {
        self.set_owned(string.into());
    }

    /// `RETURN_ZVAL(ZEND_THIS, 1, 0)`: return `$this` with a new reference
    /// (nothing in a static method).
    pub fn set_this(&self) {
        if let Some(this) = self.this_owned() {
            self.set_owned(this);
        }
    }

    /// `array_init(return_value)`.
    pub fn set_array(&self) {
        self.set_owned(crate::OwnedArray::default().into_owned());
    }

    /// Add to the array in the return slot, after `set_array` (nothing unless
    /// the slot holds an array).
    pub(crate) fn add(&self, add: impl FnOnce(&mut crate::ArrayMut)) {
        self.ret_slot()
            .lend_slot(|slot| slot.array_mut().map(|array| add(array)));
    }

    /// `add_assoc_long_ex(return_value, key, value)`, after `set_array`
    /// (nothing unless the return slot holds an array).
    pub fn add_assoc_long(&self, key: &CStr, value: i64) {
        self.add(|array| array.insert_long(key.to_bytes(), value));
    }

    /// `add_assoc_stringl_ex(return_value, key, value)`, as [`Call::add_assoc_long`].
    pub fn add_assoc_stringl(&self, key: &CStr, value: &[u8]) {
        self.add(|array| array.insert_bytes(key.to_bytes(), Some(value)));
    }

    /// `add_assoc_double_ex(return_value, key, value)`, as [`Call::add_assoc_long`].
    pub fn add_assoc_double(&self, key: &CStr, value: f64) {
        self.add(|array| array.insert_double(key.to_bytes(), value));
    }

    /// `add_next_index_long(return_value, value)`, as [`Call::add_assoc_long`].
    pub fn add_next_index_long(&self, value: i64) {
        self.add(|array| array.push_long(value));
    }

    /// `zend_update_property_long(scope, Z_OBJ_P(ZEND_THIS), name, value)`;
    /// `scope` is the class whose view of the property to update (NULL if none).
    /// A static method has no `$this` to update.
    #[inline]
    pub fn update_property_long(&self, scope: Option<&Class>, name: &CStr, value: i64) {
        if let Some(props) = self.props(scope) {
            props.long(name, value);
        }
    }

    /// `zend_update_property(scope, Z_OBJ_P(ZEND_THIS), name, value)`: the
    /// property takes a copy. A dynamic property's deprecation runs the user
    /// error handler, so this traps its bailout. A static method has no `$this`
    /// to update.
    /// # Errors
    /// The error handler bailed out.
    pub fn update_property(
        &self,
        scope: Option<&Class>,
        name: &[u8],
        value: &Value,
    ) -> Result<(), crate::bailout::Bailout> {
        self.props(scope)
            .map_or(Ok(()), |props| props.update_trapped(name, value))
    }

    /// `RETURN_ZVAL(zend_read_property(scope, Z_OBJ_P(ZEND_THIS), name, 1, &rv), 1, 0)`:
    /// a copy of the property, read silently. The read can run PHP code (a
    /// subclass's `__get` or property hook), so it runs inside `zend_try` and a
    /// bailout is deferred, leaving the return slot as it was. A static method
    /// has no `$this` to read.
    pub fn set_property(&self, scope: Option<&Class>, name: &[u8]) {
        let Some(this) = self.this_value() else {
            return;
        };
        match this.read(scope.and_then(Class::class_entry), name, true) {
            Ok(Some(property)) => self.set_owned(property),
            Ok(None) => {}
            Err(bailout) => bailout.defer(),
        }
    }

    /// `RETVAL_BOOL`.
    #[inline]
    pub fn set_bool(&self, value: bool) {
        self.set_owned(crate::Owned::bool(value));
    }

    /// `RETVAL_NULL`.
    #[inline]
    pub fn set_null(&self) {
        self.set_owned(crate::Owned::null());
    }

    /// `RETVAL_EMPTY_STRING`.
    #[inline]
    pub fn set_empty_string(&self) {
        self.set_zstring(crate::ZString::empty());
    }

    /// `RETVAL_EMPTY_ARRAY`.
    #[inline]
    pub fn set_empty_array(&self) {
        self.set_owned(crate::Owned::empty_array());
    }
}

/// The caller asked for an argument past `num_args`. Kept out of line so
/// `arg_value` inlines as the bare index it was.
#[cold]
#[inline(never)]
fn unpassed(n: u32) -> ! {
    unreachable!("argument {n} was not passed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_follow_the_frame() {
        // The slot count Zend's macro computes: whole zvals covering the frame.
        assert_eq!(
            FRAME_SLOT * size_of::<zval>() - size_of::<zend_execute_data>(),
            (size_of::<zval>() - size_of::<zend_execute_data>() % size_of::<zval>())
                % size_of::<zval>(),
            "frame slot rounds the frame up to whole zvals"
        );
    }
}
