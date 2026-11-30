//! PCAN-Basic FFI: constants, structures, DLL loader and Windows event.
//!
//! Values come from PCAN-Basic API V4.10.1.968 (PCANBasic.h last change 2024-09-24).
//!
//! This is the only module of the crate allowed to use `unsafe`.

#![allow(unsafe_code)]
// Off Windows only the constants needed by `convert` are used.
#![cfg_attr(not(windows), allow(dead_code))]

use std::mem::size_of;

// Channel handles.
pub(crate) const PCAN_NONEBUS: u16 = 0x00;
pub(crate) const PCAN_USBBUS1: u16 = 0x51;
pub(crate) const PCAN_USBBUS2: u16 = 0x52;
pub(crate) const PCAN_USBBUS3: u16 = 0x53;
pub(crate) const PCAN_USBBUS4: u16 = 0x54;
pub(crate) const PCAN_USBBUS5: u16 = 0x55;
pub(crate) const PCAN_USBBUS6: u16 = 0x56;
pub(crate) const PCAN_USBBUS7: u16 = 0x57;
pub(crate) const PCAN_USBBUS8: u16 = 0x58;
pub(crate) const PCAN_USBBUS9: u16 = 0x509;
pub(crate) const PCAN_USBBUS10: u16 = 0x50A;
pub(crate) const PCAN_USBBUS11: u16 = 0x50B;
pub(crate) const PCAN_USBBUS12: u16 = 0x50C;
pub(crate) const PCAN_USBBUS13: u16 = 0x50D;
pub(crate) const PCAN_USBBUS14: u16 = 0x50E;
pub(crate) const PCAN_USBBUS15: u16 = 0x50F;
pub(crate) const PCAN_USBBUS16: u16 = 0x510;

// Status codes.
pub(crate) const PCAN_ERROR_OK: u32 = 0x0;
pub(crate) const PCAN_ERROR_XMTFULL: u32 = 0x1;
pub(crate) const PCAN_ERROR_OVERRUN: u32 = 0x2;
pub(crate) const PCAN_ERROR_BUSLIGHT: u32 = 0x4;
pub(crate) const PCAN_ERROR_BUSHEAVY: u32 = 0x8;
pub(crate) const PCAN_ERROR_BUSOFF: u32 = 0x10;
pub(crate) const PCAN_ERROR_QRCVEMPTY: u32 = 0x20;
pub(crate) const PCAN_ERROR_QOVERRUN: u32 = 0x40;
pub(crate) const PCAN_ERROR_QXMTFULL: u32 = 0x80;
#[allow(dead_code)] // Reference value, not used yet.
pub(crate) const PCAN_ERROR_NODRIVER: u32 = 0x200;
pub(crate) const PCAN_ERROR_ILLHW: u32 = 0x1400;
pub(crate) const PCAN_ERROR_ILLNET: u32 = 0x1800;
pub(crate) const PCAN_ERROR_ILLCLIENT: u32 = 0x1C00;
pub(crate) const PCAN_ERROR_ILLPARAMTYPE: u32 = 0x4000;
pub(crate) const PCAN_ERROR_BUSPASSIVE: u32 = 0x40000;
#[allow(dead_code)] // Reference value, not used yet.
pub(crate) const PCAN_ERROR_CAUTION: u32 = 0x2000000;
#[allow(dead_code)] // Reference value, not used yet.
pub(crate) const PCAN_ERROR_INITIALIZE: u32 = 0x4000000;
#[allow(dead_code)] // Reference value, not used yet.
pub(crate) const PCAN_ERROR_ILLOPERATION: u32 = 0x8000000;

// Parameters.
pub(crate) const PCAN_RECEIVE_EVENT: u8 = 0x03;
pub(crate) const PCAN_LISTEN_ONLY: u8 = 0x08;
pub(crate) const PCAN_CHANNEL_CONDITION: u8 = 0x0D;
#[allow(dead_code)] // Reference value, not used yet.
pub(crate) const PCAN_ALLOW_STATUS_FRAMES: u8 = 0x1E;
pub(crate) const PCAN_ALLOW_ERROR_FRAMES: u8 = 0x20;
pub(crate) const PCAN_ATTACHED_CHANNELS_COUNT: u8 = 0x2A;
pub(crate) const PCAN_ATTACHED_CHANNELS: u8 = 0x2B;
pub(crate) const PCAN_ALLOW_ECHO_FRAMES: u8 = 0x2C;
pub(crate) const PCAN_PARAMETER_OFF: u32 = 0x00;
pub(crate) const PCAN_PARAMETER_ON: u32 = 0x01;

// Channel conditions.
pub(crate) const PCAN_CHANNEL_UNAVAILABLE: u32 = 0;
pub(crate) const PCAN_CHANNEL_AVAILABLE: u32 = 1;
pub(crate) const PCAN_CHANNEL_OCCUPIED: u32 = 2;
pub(crate) const PCAN_CHANNEL_PCANVIEW: u32 = 3;

// Message types.
pub(crate) const PCAN_MESSAGE_STANDARD: u8 = 0x00;
pub(crate) const PCAN_MESSAGE_RTR: u8 = 0x01;
pub(crate) const PCAN_MESSAGE_EXTENDED: u8 = 0x02;
pub(crate) const PCAN_MESSAGE_FD: u8 = 0x04;
#[allow(dead_code)] // Reference value, not used yet.
pub(crate) const PCAN_MESSAGE_BRS: u8 = 0x08;
#[allow(dead_code)] // Reference value, not used yet.
pub(crate) const PCAN_MESSAGE_ESI: u8 = 0x10;
pub(crate) const PCAN_MESSAGE_ECHO: u8 = 0x20;
pub(crate) const PCAN_MESSAGE_ERRFRAME: u8 = 0x40;
pub(crate) const PCAN_MESSAGE_STATUS: u8 = 0x80;

// Bit rates (BTR0BTR1).
pub(crate) const PCAN_BAUD_1M: u16 = 0x0014;
pub(crate) const PCAN_BAUD_500K: u16 = 0x001C;
pub(crate) const PCAN_BAUD_250K: u16 = 0x011C;
pub(crate) const PCAN_BAUD_125K: u16 = 0x031C;

pub(crate) const FEATURE_FD_CAPABLE: u32 = 0x01;
pub(crate) const MAX_LENGTH_HARDWARE_NAME: usize = 33;

/// `TPCANMsg`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TpcanMsg {
    pub(crate) id: u32,
    pub(crate) msgtype: u8,
    pub(crate) len: u8,
    pub(crate) data: [u8; 8],
}

/// `TPCANTimestamp`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TpcanTimestamp {
    pub(crate) millis: u32,
    pub(crate) millis_overflow: u16,
    pub(crate) micros: u16,
}

/// `TPCANChannelInformation` (natural alignment, no `#pragma pack` in the header).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TpcanChannelInformation {
    pub(crate) channel_handle: u16,
    pub(crate) device_type: u8,
    pub(crate) controller_number: u8,
    pub(crate) device_features: u32,
    pub(crate) device_name: [u8; MAX_LENGTH_HARDWARE_NAME],
    pub(crate) device_id: u32,
    pub(crate) channel_condition: u32,
}

const _: () = assert!(size_of::<TpcanMsg>() == 16);
const _: () = assert!(size_of::<TpcanTimestamp>() == 8);
const _: () = assert!(size_of::<TpcanChannelInformation>() == 52);

impl TpcanMsg {
    /// An all-zero message, used as a receive buffer.
    pub(crate) const ZERO: Self = Self {
        id: 0,
        msgtype: 0,
        len: 0,
        data: [0; 8],
    };
}

impl TpcanTimestamp {
    /// An all-zero timestamp, used as a receive buffer.
    pub(crate) const ZERO: Self = Self {
        millis: 0,
        millis_overflow: 0,
        micros: 0,
    };
}

impl TpcanChannelInformation {
    /// An all-zero record, used as a receive buffer.
    pub(crate) const ZERO: Self = Self {
        channel_handle: 0,
        device_type: 0,
        controller_number: 0,
        device_features: 0,
        device_name: [0; MAX_LENGTH_HARDWARE_NAME],
        device_id: 0,
        channel_condition: 0,
    };
}

#[cfg(windows)]
pub(crate) use windows::{Event, PcanLib, library};

#[cfg(windows)]
mod windows {
    use std::ffi::{CStr, c_char, c_void};
    use std::mem::size_of;
    use std::ptr;
    use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
    use std::time::Duration;

    use libloading::os::windows::{LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, Library};
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    use super::{
        PCAN_ATTACHED_CHANNELS, PCAN_ATTACHED_CHANNELS_COUNT, PCAN_ERROR_OK, PCAN_NONEBUS,
        PCAN_RECEIVE_EVENT, TpcanChannelInformation, TpcanMsg, TpcanTimestamp,
    };
    use crate::DriverError;

    const DLL_NAME: &str = "PCANBasic.dll";
    const DLL_MISSING: &str = "PCANBasic.dll not found: install the PEAK drivers";
    /// Size of the buffer `CAN_GetErrorText` writes to (documented minimum: 256 bytes).
    const ERROR_TEXT_LEN: usize = 256;
    /// Primary language ID for English.
    const LANGUAGE_ENGLISH: u16 = 0x09;

    type InitializeFn = unsafe extern "system" fn(u16, u16, u8, u32, u16) -> u32;
    type UninitializeFn = unsafe extern "system" fn(u16) -> u32;
    type ReadFn = unsafe extern "system" fn(u16, *mut TpcanMsg, *mut TpcanTimestamp) -> u32;
    type WriteFn = unsafe extern "system" fn(u16, *mut TpcanMsg) -> u32;
    type GetStatusFn = unsafe extern "system" fn(u16) -> u32;
    type ValueFn = unsafe extern "system" fn(u16, u8, *mut c_void, u32) -> u32;
    type GetErrorTextFn = unsafe extern "system" fn(u32, u16, *mut c_char) -> u32;

    /// Serializes every call into PCAN-Basic.
    ///
    /// The PCAN-Basic documentation (`PCANBasic_enu.chm`, "Understanding PCAN-Basic") only
    /// states that "PCAN-Basic supports connecting several CAN channels simultaneously"; it
    /// never documents the API as thread-safe. Channels may live on different threads
    /// (one `PcanInterface` each), so calls are serialized. Calls are short and never block:
    /// waiting happens on the Windows event, outside this lock.
    static CALL_LOCK: Mutex<()> = Mutex::new(());

    fn call_lock() -> MutexGuard<'static, ()> {
        CALL_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `PCANBasic.dll`, loaded once per process.
    pub(crate) struct PcanLib {
        initialize: InitializeFn,
        uninitialize: UninitializeFn,
        read: ReadFn,
        write: WriteFn,
        get_status: GetStatusFn,
        get_value: ValueFn,
        set_value: ValueFn,
        get_error_text: GetErrorTextFn,
        /// Keeps the DLL mapped for as long as the function pointers above are used.
        _library: Library,
    }

    /// Loads `PCANBasic.dll` on first use and returns it.
    ///
    /// # Errors
    ///
    /// [`DriverError::Unavailable`] if the DLL or one of its functions cannot be found.
    pub(crate) fn library() -> Result<&'static PcanLib, DriverError> {
        static LIBRARY: OnceLock<Result<PcanLib, ()>> = OnceLock::new();
        LIBRARY
            .get_or_init(|| PcanLib::load().map_err(|_| ()))
            .as_ref()
            .map_err(|()| DriverError::Unavailable(DLL_MISSING))
    }

    impl PcanLib {
        fn load() -> Result<Self, libloading::Error> {
            // SAFETY: PCANBasic.dll is PEAK's driver library; its initialisation and
            // termination routines have no requirements on the caller. The search is limited
            // to the application directory and System32 (where the PEAK installer puts it),
            // never the current directory.
            let library =
                unsafe { Library::load_with_flags(DLL_NAME, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) }?;
            // SAFETY: each type below matches the C prototype declared in PCANBasic.h
            // (`__stdcall`, i.e. `extern "system"`; TPCANHandle = WORD, TPCANBaudrate = WORD,
            // TPCANType = BYTE, TPCANParameter = BYTE, TPCANStatus = DWORD). The pointers are
            // copied out of their `Symbol`s and stay valid because `_library` is stored with
            // them and never unloaded while `Self` lives (the instance is a process static).
            unsafe {
                Ok(Self {
                    initialize: *library.get::<InitializeFn>(b"CAN_Initialize\0")?,
                    uninitialize: *library.get::<UninitializeFn>(b"CAN_Uninitialize\0")?,
                    read: *library.get::<ReadFn>(b"CAN_Read\0")?,
                    write: *library.get::<WriteFn>(b"CAN_Write\0")?,
                    get_status: *library.get::<GetStatusFn>(b"CAN_GetStatus\0")?,
                    get_value: *library.get::<ValueFn>(b"CAN_GetValue\0")?,
                    set_value: *library.get::<ValueFn>(b"CAN_SetValue\0")?,
                    get_error_text: *library.get::<GetErrorTextFn>(b"CAN_GetErrorText\0")?,
                    _library: library,
                })
            }
        }

        /// `CAN_Initialize` for a plug-and-play channel (HwType, IOPort and Interrupt are 0).
        pub(crate) fn initialize(&self, handle: u16, btr0btr1: u16) -> u32 {
            let _lock = call_lock();
            // SAFETY: plain integer arguments; the function pointer comes from the loaded DLL.
            unsafe { (self.initialize)(handle, btr0btr1, 0, 0, 0) }
        }

        /// `CAN_Uninitialize`.
        pub(crate) fn uninitialize(&self, handle: u16) -> u32 {
            let _lock = call_lock();
            // SAFETY: plain integer argument; the function pointer comes from the loaded DLL.
            unsafe { (self.uninitialize)(handle) }
        }

        /// `CAN_Read`: returns the status code with the message and its timestamp.
        pub(crate) fn read(&self, handle: u16) -> (u32, TpcanMsg, TpcanTimestamp) {
            let mut msg = TpcanMsg::ZERO;
            let mut timestamp = TpcanTimestamp::ZERO;
            let code = {
                let _lock = call_lock();
                // SAFETY: both pointers refer to live, properly aligned `#[repr(C)]` locals
                // whose layout matches TPCANMsg / TPCANTimestamp (sizes asserted above).
                unsafe { (self.read)(handle, &raw mut msg, &raw mut timestamp) }
            };
            (code, msg, timestamp)
        }

        /// `CAN_Write`.
        pub(crate) fn write(&self, handle: u16, msg: &TpcanMsg) -> u32 {
            // The C prototype takes a non-const pointer: hand it a private copy.
            let mut msg = *msg;
            let _lock = call_lock();
            // SAFETY: the pointer refers to a live, properly aligned `#[repr(C)]` local whose
            // layout matches TPCANMsg.
            unsafe { (self.write)(handle, &raw mut msg) }
        }

        /// `CAN_GetStatus`.
        pub(crate) fn status(&self, handle: u16) -> u32 {
            let _lock = call_lock();
            // SAFETY: plain integer argument; the function pointer comes from the loaded DLL.
            unsafe { (self.get_status)(handle) }
        }

        /// `CAN_GetValue` for a 32-bit parameter.
        ///
        /// # Errors
        ///
        /// The PCAN status code when it is not `PCAN_ERROR_OK`.
        pub(crate) fn get_u32(&self, handle: u16, param: u8) -> Result<u32, u32> {
            let mut value = 0_u32;
            let code = {
                let _lock = call_lock();
                // SAFETY: the buffer is a live u32 and its exact size is passed.
                unsafe {
                    (self.get_value)(handle, param, (&raw mut value).cast(), size_u32::<u32>())
                }
            };
            if code == PCAN_ERROR_OK {
                Ok(value)
            } else {
                Err(code)
            }
        }

        /// `CAN_SetValue` for a 32-bit parameter.
        pub(crate) fn set_u32(&self, handle: u16, param: u8, value: u32) -> u32 {
            let mut value = value;
            let _lock = call_lock();
            // SAFETY: the buffer is a live u32 and its exact size is passed.
            unsafe { (self.set_value)(handle, param, (&raw mut value).cast(), size_u32::<u32>()) }
        }

        /// Registers `event` as the receive event of `handle` (`PCAN_RECEIVE_EVENT`).
        pub(crate) fn set_receive_event(&self, handle: u16, event: &Event) -> u32 {
            self.set_event_handle(handle, event.0)
        }

        /// Unregisters the receive event of `handle`.
        pub(crate) fn clear_receive_event(&self, handle: u16) -> u32 {
            self.set_event_handle(handle, ptr::null_mut())
        }

        fn set_event_handle(&self, handle: u16, value: HANDLE) -> u32 {
            let mut value = value;
            let _lock = call_lock();
            // SAFETY: PCAN_RECEIVE_EVENT takes a HANDLE-sized buffer (PEAK's
            // 08_EventDrivenRead sample passes `&hEvent, sizeof(hEvent)`); the buffer is a
            // live HANDLE and its exact size is passed. The event outlives its registration:
            // `PcanInterface` unregisters it and uninitializes the channel before dropping it.
            unsafe {
                (self.set_value)(
                    handle,
                    PCAN_RECEIVE_EVENT,
                    (&raw mut value).cast(),
                    size_u32::<HANDLE>(),
                )
            }
        }

        /// Information about every attached PCAN channel
        /// (`PCAN_ATTACHED_CHANNELS_COUNT`, then `PCAN_ATTACHED_CHANNELS`).
        ///
        /// # Errors
        ///
        /// The PCAN status code of the failing call.
        pub(crate) fn channel_informations(&self) -> Result<Vec<TpcanChannelInformation>, u32> {
            let count = self.get_u32(PCAN_NONEBUS, PCAN_ATTACHED_CHANNELS_COUNT)?;
            let count = usize::try_from(count).unwrap_or(0);
            if count == 0 {
                return Ok(Vec::new());
            }
            let mut channels = vec![TpcanChannelInformation::ZERO; count];
            let Ok(len) = u32::try_from(count * size_of::<TpcanChannelInformation>()) else {
                return Ok(Vec::new());
            };
            let code = {
                let _lock = call_lock();
                // SAFETY: the buffer is a live array of `count` `#[repr(C)]` records matching
                // TPCANChannelInformation (size asserted above), and its exact length in bytes
                // is passed, so the DLL never writes past it.
                unsafe {
                    (self.get_value)(
                        PCAN_NONEBUS,
                        PCAN_ATTACHED_CHANNELS,
                        channels.as_mut_ptr().cast(),
                        len,
                    )
                }
            };
            if code == PCAN_ERROR_OK {
                Ok(channels)
            } else {
                Err(code)
            }
        }

        /// English description of a status code (`CAN_GetErrorText`).
        pub(crate) fn error_text(&self, code: u32) -> String {
            let mut buffer = [0 as c_char; ERROR_TEXT_LEN];
            let status = {
                let _lock = call_lock();
                // SAFETY: the buffer holds the 256 bytes the API requires.
                unsafe { (self.get_error_text)(code, LANGUAGE_ENGLISH, buffer.as_mut_ptr()) }
            };
            if status != PCAN_ERROR_OK {
                return format!("unknown PCAN error 0x{code:X}");
            }
            // Guarantee termination even if the DLL filled the whole buffer.
            buffer[ERROR_TEXT_LEN - 1] = 0;
            // SAFETY: the buffer is live and NUL-terminated (last byte forced to 0 above).
            let text = unsafe { CStr::from_ptr(buffer.as_ptr()) };
            text.to_string_lossy().into_owned()
        }
    }

    fn size_u32<T>() -> u32 {
        u32::try_from(size_of::<T>()).expect("parameter buffers are a few bytes")
    }

    /// An auto-reset Win32 event, signalled by the driver when a message is received.
    pub(crate) struct Event(HANDLE);

    // SAFETY: a Win32 event handle is a process-wide kernel object reference usable from any
    // thread; `Event` only waits on it and closes it exactly once, in `Drop`.
    unsafe impl Send for Event {}

    impl Event {
        /// Creates an unnamed, auto-reset, initially non-signalled event.
        ///
        /// Returns `None` if Windows refuses to create it.
        pub(crate) fn new() -> Option<Self> {
            // SAFETY: null security attributes and a null name are documented as valid;
            // the returned handle is owned by `Self` and closed once in `Drop`.
            let handle = unsafe { CreateEventW(ptr::null(), FALSE, FALSE, ptr::null()) };
            (!handle.is_null()).then_some(Self(handle))
        }

        /// Waits until the event is signalled or `timeout` expires; `true` if signalled.
        ///
        /// The timeout is rounded up to whole milliseconds and capped at `u32::MAX - 1`, so
        /// it is never `INFINITE`; a zero timeout only tests the state.
        pub(crate) fn wait(&self, timeout: Duration) -> bool {
            let millis = timeout.as_nanos().div_ceil(1_000_000);
            let millis = u32::try_from(millis).unwrap_or(u32::MAX).min(u32::MAX - 1);
            // SAFETY: `self.0` is a valid event handle until `Drop`.
            unsafe { WaitForSingleObject(self.0, millis) == WAIT_OBJECT_0 }
        }
    }

    impl Drop for Event {
        fn drop(&mut self) {
            // SAFETY: `self.0` was returned by `CreateEventW` and is closed exactly once.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use std::time::Instant;

        use super::*;

        #[test]
        fn event_wait_times_out_and_zero_never_blocks() {
            let event = Event::new().unwrap();
            let start = Instant::now();
            assert!(!event.wait(Duration::ZERO));
            assert!(!event.wait(Duration::from_micros(1)));
            assert!(start.elapsed() < Duration::from_secs(1));
        }
    }
}
