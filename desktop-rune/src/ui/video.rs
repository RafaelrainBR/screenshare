//! A video tile's frames, handed to Rune's NativeSurface, which uploads them only when the window
//! draws and converts NV12 on the GPU (desktop-native/src/ui/video.rs did the same with I420 planes).
use desktop_native::VideoFrameSnapshot;
use rune::native_surface::{ByteFrame, ColorInfo, Format, Matrix, Transfer};

/// The engine's I420 as NV12: the same luma, U and V interleaved. NV12 needs even sizes, so an odd
/// edge row or column is cropped (one pixel, never seen).
pub fn nv12(frame: &VideoFrameSnapshot) -> Option<ByteFrame> {
    let (width, height) = (frame.width & !1, frame.height & !1);
    if width == 0 || height == 0 {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    let stride = frame.width as usize;
    let chroma_stride = (frame.width as usize).div_ceil(2);
    if frame.y.len() < stride * h || frame.u.len() < chroma_stride * (h / 2) || frame.v.len() < chroma_stride * (h / 2) {
        return None;
    }
    let y = if stride == w { frame.y[..w * h].to_vec() } else { frame.y.chunks(stride).take(h).flat_map(|line| &line[..w]).copied().collect() };
    let mut uv = vec![0; w * h / 2];
    for (row, line) in uv.chunks_exact_mut(w).enumerate() {
        let (u, v) = (&frame.u[row * chroma_stride..][..w / 2], &frame.v[row * chroma_stride..][..w / 2]);
        for ((pair, u), v) in line.chunks_exact_mut(2).zip(u).zip(v) {
            pair[0] = *u;
            pair[1] = *v;
        }
    }
    // libwebrtc's I420 is BT.601 limited range, as the iced shader read it.
    Some(ByteFrame { width, height, format: Format::Nv12Video, color: ColorInfo { matrix: Matrix::Bt601, transfer: Transfer::Srgb }, planes: [y, uv] })
}

pub fn push(tile: &crate::app::Tile, frame: &VideoFrameSnapshot, version: u64) {
    if software_gpu() {
        // Past 1280 wide, every other pixel: a room tile shows less than that, and the software
        // renderer pays for each one.
        let step = if frame.width > 1280 { 2 } else { 1 };
        let (width, height) = (frame.width.div_ceil(step), frame.height.div_ceil(step));
        let spare = tile.pixels.replace(width, height, Vec::new());
        tile.pixels.set(width, height, rgba(frame, step as usize, spare));
    } else if let Some(bytes) = nv12(frame) {
        let _ = tile.surface.push_bytes(bytes, version);
    }
}

/// Only Windows' software renderer (WARP, "Microsoft Basic Render Driver") draws this machine:
/// Rune's NativeSurface loses the GPU device there, so videos go through `Pixels` instead, as RGBA
/// converted on the CPU, which draws everything on that machine anyway.
/// shortcut: a hardware GPU that Rune gives up on after repeated device losses (its software
/// fallback) still takes the NativeSurface path; detect Rune's adapter if that shows up in Sentry.
pub fn software_gpu() -> bool {
    static SOFTWARE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SOFTWARE.get_or_init(|| std::env::var("WGPU_ADAPTER_NAME").is_ok_and(|name| name.contains("Basic Render")) || !hardware_adapter())
}

#[cfg(windows)]
fn hardware_adapter() -> bool {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
    // SAFETY: plain DXGI enumeration; every adapter and its description are owned here.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return true };
    (0..).map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok()).any(|adapter| {
        unsafe { adapter.GetDesc1() }.is_ok_and(|desc| desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 && !(desc.VendorId == 0x1414 && desc.DeviceId == 0x8c))
    })
}

#[cfg(not(windows))]
fn hardware_adapter() -> bool {
    true
}

/// I420 to RGBA with the BT.601 limited-range matrix the NV12 path asks the GPU for.
/// `step` 2 takes every other pixel and row.
pub fn rgba(frame: &VideoFrameSnapshot, step: usize, mut out: Vec<u8>) -> Vec<u8> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let cw = w.div_ceil(2);
    let size = w.div_ceil(step) * h.div_ceil(step) * 4;
    out.clear();
    out.reserve(size);
    if frame.y.len() < w * h || frame.u.len() < cw * h.div_ceil(2) || frame.v.len() < cw * h.div_ceil(2) {
        out.resize(size, 0);
        return out;
    }
    for row in (0..h).step_by(step) {
        let (luma, u, v) = (&frame.y[row * w..][..w], &frame.u[row / 2 * cw..][..cw], &frame.v[row / 2 * cw..][..cw]);
        for (col, y) in luma.iter().enumerate().step_by(step) {
            let c = 298 * (i32::from(*y) - 16);
            let (d, e) = (i32::from(u[col / 2]) - 128, i32::from(v[col / 2]) - 128);
            let clamp = |x: i32| ((x + 128) >> 8).clamp(0, 255) as u8;
            out.extend_from_slice(&[clamp(c + 409 * e), clamp(c - 100 * d - 208 * e), clamp(c + 516 * d), 255]);
        }
    }
    out
}

#[test]
fn i420_converts_to_rgba() {
    let frame = VideoFrameSnapshot { width: 3, height: 1, y: vec![16, 235, 126], u: vec![128, 128], v: vec![128, 240], peer_id: String::new(), track_id: String::new() };
    let rgba = rgba(&frame, 1, Vec::new());
    assert_eq!(rgba.len(), 12);
    assert_eq!(&rgba[..8], &[0, 0, 0, 255, 255, 255, 255, 255], "limited range black and white");
    assert!(rgba[8] > 200 && rgba[9] < 120, "strong V is red: {:?}", &rgba[8..]);
    let short = VideoFrameSnapshot { y: vec![0], ..frame };
    assert_eq!(super::video::rgba(&short, 1, Vec::new()).len(), 12, "a short frame is black, never a panic");
    let half = super::video::rgba(&VideoFrameSnapshot { y: vec![16, 235, 126], ..short }, 2, Vec::new());
    assert_eq!(half, [0, 0, 0, 255, rgba[8], rgba[9], rgba[10], 255], "columns 0 and 2 of the full frame");
}

#[test]
fn odd_frames_crop_to_even_nv12() {
    let frame = VideoFrameSnapshot { width: 3, height: 3, y: (0..9).collect(), u: vec![10, 11, 12, 13], v: vec![20, 21, 22, 23], peer_id: String::new(), track_id: String::new() };
    let nv12 = nv12(&frame).unwrap();
    assert_eq!((nv12.width, nv12.height), (2, 2));
    assert_eq!(nv12.planes[0], [0, 1, 3, 4]);
    assert_eq!(nv12.planes[1], [10, 20]);
    let tiny = VideoFrameSnapshot { width: 1, height: 1, y: vec![0], u: vec![0], v: vec![0], peer_id: String::new(), track_id: String::new() };
    assert!(super::video::nv12(&tiny).is_none(), "a 1×1 frame has nothing to show");
}

#[test]
#[ignore]
fn nv12_cost_1080p() {
    let (w, h) = (1920u32, 1080u32);
    let frame = VideoFrameSnapshot { width: w, height: h, y: vec![1; (w * h) as usize], u: vec![2; (w * h / 4) as usize], v: vec![3; (w * h / 4) as usize], peer_id: String::new(), track_id: String::new() };
    let start = std::time::Instant::now();
    for _ in 0..120 {
        std::hint::black_box(nv12(&frame));
    }
    eprintln!("nv12 1080p: {:?} per frame", start.elapsed() / 120);
}
