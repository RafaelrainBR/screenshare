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

pub fn push(surface: &rune::NativeSurface, frame: &VideoFrameSnapshot, version: u64) {
    if let Some(bytes) = nv12(frame) {
        let _ = surface.push_bytes(bytes, version);
    }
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
