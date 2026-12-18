//! The code in this module allows to call libxcb's C functions.
//!
//! At its heart, this module only contains an `extern "C"` block that defines the C functions so
//! that they can be called from Rust.
//!
//! However, this module also contains the implementation of the `dl-libxcb` features. When this
//! future is enabled, we do not link against libxcb, but instead use `libloading` to load
//! `libxcb.so` at runtime. Most of the code is actually responsible for this later feature.

use super::{
    c_char, c_int, c_uint, c_void, iovec, xcb_connection_t, xcb_generic_error_t,
    xcb_generic_event_t, xcb_protocol_request_t, xcb_setup_t, xcb_void_cookie_t,
};

#[cfg(feature = "dl-libxcb")]
pub(crate) mod libxcb_library {
    use super::LibxcbFuncs;
    use crate::errors::LibxcbLoadError;

    pub(super) struct LibxcbLibrary {
        // Needed to keep the library loaded
        _library: libloading::Library,
        pub(super) funcs: LibxcbFuncs,
        // (servoctl: the functions an older libxcb lacks, each with what stands in for it.)
        pub(super) wide: super::WideFuncs,
    }

    impl LibxcbLibrary {
        /// # Safety
        ///
        /// The functions pointers in `funcs` do not have lifetime,
        /// but they must not outlive the returned result.
        #[cold]
        #[inline(never)]
        unsafe fn load() -> Result<Self, LibxcbLoadError> {
            // TODO: Names for non-unix platforms
            #[cfg(not(unix))]
            compile_error!("dl-libxcb feature is not supported on non-unix");

            #[cfg(all(unix, target_os = "linux"))]
            const LIB_NAME: &str = "libxcb.so.1";

            // libtool turns -version-info differently into SONAMES on NetBSD.
            // Also, the library is apparently not in the default search path, hence use a full path.
            #[cfg(all(unix, target_os = "netbsd"))]
            const LIB_NAME: &str = "/usr/X11R7/lib/libxcb.so.2";

            // If we do not know anything, just assume libxcb.so and hope for the best.
            // This is actually the right thing to do on OpenBSD since the dynamic linker then does
            // some magic to find the right SONAME.
            #[cfg(all(unix, not(any(target_os = "linux", target_os = "netbsd"))))]
            const LIB_NAME: &str = "libxcb.so";

            let library = libloading::Library::new(LIB_NAME)
                .map_err(|e| LibxcbLoadError::OpenLibError(LIB_NAME.into(), e.to_string()))?;
            let funcs = LibxcbFuncs::new(&library).map_err(|(symbol, e)| {
                LibxcbLoadError::GetSymbolError(symbol.into(), e.to_string())
            })?;
            let wide = super::WideFuncs::new(&library).map_err(|(symbol, e)| {
                LibxcbLoadError::GetSymbolError(symbol.into(), e.to_string())
            })?;
            Ok(Self {
                _library: library,
                funcs,
                wide,
            })
        }
    }

    use once_cell::sync::Lazy;

    static LIBXCB_LIBRARY: Lazy<Result<LibxcbLibrary, LibxcbLoadError>> =
        Lazy::new(|| unsafe { LibxcbLibrary::load() });

    pub(super) fn get_libxcb() -> &'static LibxcbLibrary {
        #[cold]
        #[inline(never)]
        fn failed(e: &LibxcbLoadError) -> ! {
            panic!("failed to load libxcb: {e}");
        }
        match *LIBXCB_LIBRARY {
            Ok(ref library) => library,
            Err(ref e) => failed(e),
        }
    }

    /// Tries to dynamically load libxcb, returning an error on failure.
    ///
    /// It is not required to call this function, as libxcb will be lazily loaded.
    /// However, if a lazy load fails, a panic will be raised, missing the chance
    /// to (nicely) handle the error.
    ///
    /// It is safe to call this function more than once from the same or different
    /// threads. Only the first call will try to load libxcb, subsequent calls will
    /// always return the same result.
    pub fn load_libxcb() -> Result<(), LibxcbLoadError> {
        match Lazy::force(&LIBXCB_LIBRARY) {
            Ok(_) => Ok(()),
            Err(e) => Err(e.clone()),
        }
    }
}

macro_rules! make_ffi_fn_defs {
    {
        $(
            $(#[$fn_attr:meta])*
            fn $fn_name:ident($($fn_arg_name:ident: $fn_arg_type:ty),*) $(-> $fn_ret_ty:ty)?;
        )*
    } => {
        #[cfg(not(feature = "dl-libxcb"))]
        #[link(name = "xcb")]
        extern "C" {
            $(
                $(#[$fn_attr])*
                pub(crate) fn $fn_name($($fn_arg_name: $fn_arg_type),*) $(-> $fn_ret_ty)?;
            )*
        }

        #[cfg(feature = "dl-libxcb")]
        struct LibxcbFuncs {
            $(
                $(#[$fn_attr])*
                $fn_name: unsafe extern "C" fn($($fn_arg_name: $fn_arg_type),*) $(-> $fn_ret_ty)?,
            )*
        }

        #[cfg(feature = "dl-libxcb")]
        impl LibxcbFuncs {
            unsafe fn new(library: &libloading::Library) -> Result<Self, (&'static [u8], libloading::Error)> {
                Ok(Self {
                    $($fn_name: {
                        let symbol_name = concat!(stringify!($fn_name), "\0").as_bytes();
                        *library.get(symbol_name).map_err(|e| (stringify!($fn_name).as_bytes(), e))?
                    },)*
                })
            }
        }

        $(
            #[cfg(feature = "dl-libxcb")]
            $(#[$fn_attr])*
            pub(crate) unsafe fn $fn_name($($fn_arg_name: $fn_arg_type),*) $(-> $fn_ret_ty)? {
                (libxcb_library::get_libxcb().funcs.$fn_name)($($fn_arg_name),*)
            }
        )*
    };
}

make_ffi_fn_defs! {
    // From xcb.h
    fn xcb_flush(c: *mut xcb_connection_t) -> c_int;
    fn xcb_get_maximum_request_length(c: *mut xcb_connection_t) -> u32;
    fn xcb_prefetch_maximum_request_length(c: *mut xcb_connection_t);
    fn xcb_wait_for_event(c: *mut xcb_connection_t) -> *mut xcb_generic_event_t;
    fn xcb_poll_for_event(c: *mut xcb_connection_t) -> *mut xcb_generic_event_t;
    fn xcb_request_check(
        c: *mut xcb_connection_t,
        void_cookie: xcb_void_cookie_t
    ) -> *mut xcb_generic_error_t;
    fn xcb_get_setup(c: *mut xcb_connection_t) -> *const xcb_setup_t;
    #[cfg(unix)]
    fn xcb_get_file_descriptor(c: *mut xcb_connection_t) -> c_int;
    fn xcb_connection_has_error(c: *mut xcb_connection_t) -> c_int;
    fn xcb_disconnect(c: *mut xcb_connection_t);
    fn xcb_connect(
        displayname: *const c_char,
        screenp: *mut c_int
    ) -> *mut xcb_connection_t;
    fn xcb_generate_id(c: *mut xcb_connection_t) -> u32;

    // From xcbext.h
}

// ---------------------------------------------------------------------------------------------
// servoctl's change to x11rb 0.13.2 (the only one; see vendor/README.md).
//
// The five functions below take request numbers 64 bits wide. They came into libxcb late:
// four of them in libxcb 1.11 and 1.11.1 (2014, 2015) and `xcb_send_request_with_fds64` in
// 1.12 (2016). x11rb asks for all of them by name when it loads libxcb, and gives up when one
// is missing: on Ubuntu 14.04 and 16.04, Debian 8 and their like, a program that uses x11rb
// does not start. Here each is looked for by itself, and where an older libxcb lacks one, what
// that libxcb does have stands in for it:
//
// - the functions that take 32-bit request numbers (in every libxcb), with the number widened.
//   They count the same requests; the numbers part ways only after 4,294,967,296 requests on
//   one connection, which a window like servoctl's does not send in years;
// - for a request that carries file descriptors, `xcb_send_fd` for each (libxcb 1.9.2 on) and
//   then the request, which is what the newer function does inside.
//
// On a libxcb that has all five (2016 on), exactly the same functions are called as before.

#[cfg(not(feature = "dl-libxcb"))]
#[link(name = "xcb")]
extern "C" {
    pub(crate) fn xcb_discard_reply64(c: *mut xcb_connection_t, sequence: u64);
    pub(crate) fn xcb_send_request64(
        c: *mut xcb_connection_t,
        flags: c_int,
        vector: *mut iovec,
        request: *const xcb_protocol_request_t,
    ) -> u64;
    #[cfg(unix)]
    pub(crate) fn xcb_send_request_with_fds64(
        c: *mut xcb_connection_t,
        flags: c_int,
        vector: *mut iovec,
        request: *const xcb_protocol_request_t,
        num_fds: c_uint,
        fds: *mut c_int,
    ) -> u64;
    pub(crate) fn xcb_wait_for_reply64(
        c: *mut xcb_connection_t,
        request: u64,
        e: *mut *mut xcb_generic_error_t,
    ) -> *mut c_void;
    pub(crate) fn xcb_poll_for_reply64(
        c: *mut xcb_connection_t,
        request: u64,
        reply: *mut *mut c_void,
        error: *mut *mut xcb_generic_error_t,
    ) -> c_int;
}

#[cfg(feature = "dl-libxcb")]
type Discard64 = unsafe extern "C" fn(*mut xcb_connection_t, u64);
#[cfg(feature = "dl-libxcb")]
type Discard32 = unsafe extern "C" fn(*mut xcb_connection_t, c_uint);
#[cfg(feature = "dl-libxcb")]
type Send64 =
    unsafe extern "C" fn(*mut xcb_connection_t, c_int, *mut iovec, *const xcb_protocol_request_t) -> u64;
#[cfg(feature = "dl-libxcb")]
type Send32 =
    unsafe extern "C" fn(*mut xcb_connection_t, c_int, *mut iovec, *const xcb_protocol_request_t) -> c_uint;
#[cfg(feature = "dl-libxcb")]
type SendFds64 = unsafe extern "C" fn(
    *mut xcb_connection_t,
    c_int,
    *mut iovec,
    *const xcb_protocol_request_t,
    c_uint,
    *mut c_int,
) -> u64;
#[cfg(feature = "dl-libxcb")]
type SendFd = unsafe extern "C" fn(*mut xcb_connection_t, c_int);
#[cfg(feature = "dl-libxcb")]
type Wait64 =
    unsafe extern "C" fn(*mut xcb_connection_t, u64, *mut *mut xcb_generic_error_t) -> *mut c_void;
#[cfg(feature = "dl-libxcb")]
type Wait32 =
    unsafe extern "C" fn(*mut xcb_connection_t, c_uint, *mut *mut xcb_generic_error_t) -> *mut c_void;
#[cfg(feature = "dl-libxcb")]
type Poll64 = unsafe extern "C" fn(
    *mut xcb_connection_t,
    u64,
    *mut *mut c_void,
    *mut *mut xcb_generic_error_t,
) -> c_int;
#[cfg(feature = "dl-libxcb")]
type Poll32 = unsafe extern "C" fn(
    *mut xcb_connection_t,
    c_uint,
    *mut *mut c_void,
    *mut *mut xcb_generic_error_t,
) -> c_int;

/// One of the five, or what stands in for it on a libxcb that lacks it.
#[cfg(feature = "dl-libxcb")]
enum Either<New, Old> {
    New(New),
    Old(Old),
}

#[cfg(feature = "dl-libxcb")]
pub(crate) struct WideFuncs {
    discard: Either<Discard64, Discard32>,
    send: Either<Send64, Send32>,
    send_fds: Either<SendFds64, SendFd>,
    wait: Either<Wait64, Wait32>,
    poll: Either<Poll64, Poll32>,
}

#[cfg(feature = "dl-libxcb")]
impl WideFuncs {
    /// # Safety
    ///
    /// The function pointers must not outlive `library`; and each name must be a function of
    /// libxcb with the type it is asked for as.
    unsafe fn new(library: &libloading::Library) -> Result<Self, (&'static [u8], libloading::Error)> {
        /// The newer function if this libxcb has it, or else the older one, which it must have.
        unsafe fn either<New: Copy, Old: Copy>(
            library: &libloading::Library,
            new: &'static [u8],
            old: &'static [u8],
        ) -> Result<Either<New, Old>, (&'static [u8], libloading::Error)> {
            if let Ok(found) = library.get::<New>(new) {
                return Ok(Either::New(*found));
            }
            match library.get::<Old>(old) {
                Ok(found) => Ok(Either::Old(*found)),
                Err(e) => Err((&old[..old.len() - 1], e)),
            }
        }
        Ok(Self {
            discard: either(library, b"xcb_discard_reply64\0", b"xcb_discard_reply\0")?,
            send: either(library, b"xcb_send_request64\0", b"xcb_send_request\0")?,
            send_fds: either(library, b"xcb_send_request_with_fds64\0", b"xcb_send_fd\0")?,
            wait: either(library, b"xcb_wait_for_reply64\0", b"xcb_wait_for_reply\0")?,
            poll: either(library, b"xcb_poll_for_reply64\0", b"xcb_poll_for_reply\0")?,
        })
    }
}

#[cfg(feature = "dl-libxcb")]
pub(crate) unsafe fn xcb_discard_reply64(c: *mut xcb_connection_t, sequence: u64) {
    match &libxcb_library::get_libxcb().wide.discard {
        Either::New(f) => f(c, sequence),
        Either::Old(f) => f(c, sequence as c_uint),
    }
}

#[cfg(feature = "dl-libxcb")]
pub(crate) unsafe fn xcb_send_request64(
    c: *mut xcb_connection_t,
    flags: c_int,
    vector: *mut iovec,
    request: *const xcb_protocol_request_t,
) -> u64 {
    match &libxcb_library::get_libxcb().wide.send {
        Either::New(f) => f(c, flags, vector, request),
        Either::Old(f) => u64::from(f(c, flags, vector, request)),
    }
}

#[cfg(all(feature = "dl-libxcb", unix))]
pub(crate) unsafe fn xcb_send_request_with_fds64(
    c: *mut xcb_connection_t,
    flags: c_int,
    vector: *mut iovec,
    request: *const xcb_protocol_request_t,
    num_fds: c_uint,
    fds: *mut c_int,
) -> u64 {
    match &libxcb_library::get_libxcb().wide.send_fds {
        Either::New(f) => f(c, flags, vector, request, num_fds, fds),
        Either::Old(send_fd) => {
            for n in 0..num_fds as usize {
                send_fd(c, *fds.add(n));
            }
            xcb_send_request64(c, flags, vector, request)
        }
    }
}

#[cfg(feature = "dl-libxcb")]
pub(crate) unsafe fn xcb_wait_for_reply64(
    c: *mut xcb_connection_t,
    request: u64,
    e: *mut *mut xcb_generic_error_t,
) -> *mut c_void {
    match &libxcb_library::get_libxcb().wide.wait {
        Either::New(f) => f(c, request, e),
        Either::Old(f) => f(c, request as c_uint, e),
    }
}

#[cfg(feature = "dl-libxcb")]
pub(crate) unsafe fn xcb_poll_for_reply64(
    c: *mut xcb_connection_t,
    request: u64,
    reply: *mut *mut c_void,
    error: *mut *mut xcb_generic_error_t,
) -> c_int {
    match &libxcb_library::get_libxcb().wide.poll {
        Either::New(f) => f(c, request, reply, error),
        Either::Old(f) => f(c, request as c_uint, reply, error),
    }
}
