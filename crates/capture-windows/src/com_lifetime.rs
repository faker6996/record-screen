//! Keeps COM running for as long as the app does.

use windows::Win32::System::Com::CoIncrementMTAUsage;

/// Call this first in `main`. Without it, COM ends whenever the last thread that uses it is done,
/// for example after listing the microphones. Windows then unloads the screen capture library
/// while the `windows` crate still holds a pointer into it, and the next capture crashes the app.
pub fn keep_com_running() {
    // SAFETY: has no preconditions. The returned cookie is only needed to undo the call.
    if let Err(error) = unsafe { CoIncrementMTAUsage() } {
        eprintln!("unable to keep COM running: {error}");
    }
}
