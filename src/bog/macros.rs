pub use crate::{_ibog, _wbog, cbog, dbog, ebog, ibog, mbog, nbog, wbog};

#[macro_export]
/// Bog an `INFO` message, optionally tagged: `ibog!("tag"; "msg {}", x)`.
macro_rules! ibog {
    // With tag expressions
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::INFO,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    // Without tag
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::INFO,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog a `DEBUG` message, optionally tagged: `dbog!("tag"; "msg {}", x)`.
macro_rules! dbog {
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::DEBUG,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::DEBUG,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog an `ERROR` message, optionally tagged: `ebog!("tag"; "msg {}", x)`.
macro_rules! ebog {
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::ERROR,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::ERROR,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog a `WARN` message, optionally tagged: `wbog!("tag"; "msg {}", x)`.
macro_rules! wbog {
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::WARN,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::WARN,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog a `NOTE` message, optionally tagged: `nbog!("tag"; "msg {}", x)`.
macro_rules! nbog {
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::NOTE,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::NOTE,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog a tag-only message, with no level prefix: `mbog!("tag"; "msg {}", x)`.
macro_rules! mbog {
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::EMPTY,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::EMPTY,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog at a custom level: `cbog!("LABEL"; "tag"; "msg {}", x)`.
macro_rules! cbog {
    ($discriminant:literal ; $($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::CUSTOM($discriminant),
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($discriminant:literal ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::CUSTOM($discriminant),
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog a low-priority `WARN` message, optionally tagged.
macro_rules! _wbog {
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::_WRN,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::_WRN,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}

#[macro_export]
/// Bog a low-priority `INFO` message, optionally tagged.
macro_rules! _ibog {
    ($($harg:expr),* ; $($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::_NFO,
            format_args!($($harg),*),
            format_args!($($arg),*),
        );
    }};
    ($($arg:expr),*) => {{
        $crate::BOGGER::bog_args(
            $crate::bog::BogLevel::_NFO,
            format_args!(""),
            format_args!($($arg),*),
        );
    }};
}
