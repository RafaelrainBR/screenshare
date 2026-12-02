//! The index.html SVGs the iced app draws (ui/dock.rs, room.rs, join.rs, panel.rs), one path per
//! entry; rects, circles and lines written as paths.
pub const SCREEN: &[&str] = &["M5 4h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z", "M8 21h8M12 18v3"];
pub const STOP_SCREEN: &[&str] = &["M5 4h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z", "M9 8h6v6H9z"];
pub const CAMERA_ON: &[&str] = &["M5 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z", "m15 10 6-3v10l-6-3"];
pub const CAMERA_OFF: &[&str] = &["M5 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z", "m15 10 6-3v10l-6-3M3 3l18 18"];
pub const MIC: &[&str] = &["M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0V5ZM5 11a7 7 0 0 0 14 0M12 18v3M8 21h8"];
pub const MIC_OFF: &[&str] = &["M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0V5ZM5 11a7 7 0 0 0 14 0M12 18v3M8 21h8", "M3 3l18 18"];
pub const OUTPUT: &[&str] = &["M11 5 6 9H3v6h3l5 4V5ZM15 9a4 4 0 0 1 0 6M18 6a8 8 0 0 1 0 12"];
pub const OUTPUT_OFF: &[&str] = &["M11 5 6 9H3v6h3l5 4V5ZM15 9a4 4 0 0 1 0 6M18 6a8 8 0 0 1 0 12", "M3 3l18 18"];
pub const LEAVE: &[&str] = &["M14 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4M10 16l-4-4 4-4M6 12h10"];
pub const CHEVRON_DOWN: &[&str] = &["m6 9 6 6 6-6"];
pub const CHEVRON_UP: &[&str] = &["m6 15 6-6 6 6"];
pub const CHEVRON_RIGHT: &[&str] = &["m9 5 7 7-7 7"];
pub const CHEVRON_LEFT: &[&str] = &["m15 5-7 7 7 7"];
pub const COPY: &[&str] = &["M11 9h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2z", "M5 15V5a2 2 0 0 1 2-2h10"];
pub const DOTS: &[&str] = &["M4 12a1 1 0 1 0 2 0a1 1 0 1 0-2 0", "M11 12a1 1 0 1 0 2 0a1 1 0 1 0-2 0", "M18 12a1 1 0 1 0 2 0a1 1 0 1 0-2 0"];
pub const FULLSCREEN: &[&str] = &["M4 8V4m0 0h4M4 4l5 5m11-1V4m0 0h-4m4 0l-5 5M4 16v4m0 0h4m-4 0l5-5m11 5l-5-5m5 5v-4m0 4h-4"];
pub const EXIT_FULLSCREEN: &[&str] = &["M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"];
pub const FLOAT: &[&str] = &["M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z", "M13 12h5a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z"];
pub const WARNING: &[&str] = &["M12 3 2 20h20L12 3z", "M12 10v4M12 17h.01"];
pub const PERSON: &[&str] = &["M8 8a4 4 0 1 0 8 0a4 4 0 1 0-8 0", "M4 21a8 8 0 0 1 16 0"];
pub const HASH: &[&str] = &["M5 9h15M4 15h15M10 3 8 21M16 3l-2 18"];
pub const ARROW: &[&str] = &["M5 12h14M13 6l6 6-6 6"];
pub const STAR: &str = "m12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9L12 3z";
pub const OPEN: &[&str] = &["M14 4h6v6M20 4l-9 9M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"];
pub const CHECK: &[&str] = &["M5 12l5 5L20 7"];
pub const INFO: &[&str] = &["M12 11v6M12 7h.01"];
