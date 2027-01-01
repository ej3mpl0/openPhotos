//! DefWindowProc runs its own message pump while the title bar or border
//! is held. Bridge the player's next deadline to that pump. An unmoving
//! pointer must not freeze playback or trigger polling on idle windows.
use super::*;
use windows::{Win32::System::Threading::*, core::Owned};

pub(super) const FALLBACK: usize = 0x4f50;

thread_local! {
    static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) };
}

struct Clock {
    wait: Owned<PTP_WAIT>,
    timer: Owned<HANDLE>,
}

impl Clock {
    fn new(hwnd: HWND) -> Result<Self> {
        unsafe extern "system" fn wake(
            _: PTP_CALLBACK_INSTANCE,
            context: *mut std::ffi::c_void,
            _: PTP_WAIT,
            _: u32,
        ) {
            // The context is just the HWND. Only its UI thread touches the
            // player, COM apartment, canvas or the thread-local clock.
            unsafe {
                let _ = PostMessageW(Some(HWND(context)), WM_WAKE, WPARAM(0), LPARAM(0));
            }
        }
        unsafe {
            let timer = Owned::new(CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                (TIMER_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE).0,
            )?);
            let wait = Owned::new(CreateThreadpoolWait(Some(wake), Some(hwnd.0), None)?);
            Ok(Self { wait, timer })
        }
    }

    fn arm(&self, delay: std::time::Duration) -> Result<()> {
        // Negative FILETIME is relative. A draw can finish past its deadline.
        let due = -(delay.as_nanos().div_ceil(100).max(1) as i64);
        unsafe {
            SetWaitableTimer(*self.timer, &due, 0, None, None, false)?;
            SetThreadpoolWait(*self.wait, Some(*self.timer), None);
        }
        Ok(())
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        // Drain callbacks before either the timer or the window can close.
        unsafe {
            SetThreadpoolWait(*self.wait, None, None);
            WaitForThreadpoolWaitCallbacks(*self.wait, true);
        }
    }
}

pub(super) fn advance(hwnd: HWND, resize: bool) {
    let Some(next) = crate::live_frame(resize) else {
        return;
    };
    let delay = next.saturating_duration_since(Instant::now());
    let armed = CLOCK.with_borrow_mut(|clock| {
        if clock.is_none() {
            *clock = Clock::new(hwnd).ok();
        }
        clock.as_ref().is_some_and(|c| c.arm(delay).is_ok())
    });
    if !armed {
        // Older versions of Windows can lack high-resolution timers.
        unsafe {
            SetTimer(Some(hwnd), FALLBACK, delay.as_millis() as u32, None);
        }
    }
}

pub(super) fn stop(hwnd: HWND) {
    CLOCK.set(None);
    unsafe {
        let _ = KillTimer(Some(hwnd), FALLBACK);
    }
}
