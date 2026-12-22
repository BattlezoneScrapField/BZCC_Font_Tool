//! Two interface languages. Both texts stand side by side at the place of use.

use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[cfg(not(test))]
static RUSSIAN: AtomicBool = AtomicBool::new(false);
// Tests run side by side, so each has a language of its own.
#[cfg(test)]
thread_local!(static RUSSIAN: AtomicBool = const { AtomicBool::new(false) });

pub fn set(russian: bool) {
    #[cfg(not(test))]
    RUSSIAN.store(russian, Ordering::Relaxed);
    #[cfg(test)]
    RUSSIAN.with(|r| r.store(russian, Ordering::Relaxed));
}

pub fn russian() -> bool {
    #[cfg(not(test))]
    return RUSSIAN.load(Ordering::Relaxed);
    #[cfg(test)]
    RUSSIAN.with(|r| r.load(Ordering::Relaxed))
}

/// Whether Windows speaks Russian.
pub fn system_russian() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x19 }
}

/// `tr!("Stop", "Стоп")`
#[macro_export]
macro_rules! tr {
    ($en:expr, $ru:expr $(,)?) => {
        if $crate::i18n::russian() { $ru } else { $en }
    };
}
