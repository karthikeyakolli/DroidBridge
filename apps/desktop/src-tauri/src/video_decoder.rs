use std::ffi::{c_void, CString};
use std::path::Path;
use std::sync::Arc;

/// Pinned scrcpy v5.0.1 packet header bit flags observed in scrcpy-server classes.dex & wire stream.
pub const PACKET_FLAG_CONFIG: u64 = 1u64 << 62;
pub const PACKET_FLAG_KEY_FRAME: u64 = 1u64 << 61;
pub const PACKET_PTS_MASK: u64 = 0x1FFF_FFFF_FFFF_FFFF;

pub const VIDEO_FRAME_MAGIC: u32 = 0x4442_5631; // "DBV1" planar YUV420p binary payload

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrcpyVideoStreamHeader {
    pub device_name: String,
    pub codec_id: String,
    pub stream_flags: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrcpyPacketHeader {
    pub is_config: bool,
    pub is_keyframe: bool,
    pub pts_us: u64,
    pub payload_size: u32,
    pub new_dimensions: Option<(u32, u32)>,
}

#[derive(Debug, Clone)]
pub struct DecodedYuvFrame {
    pub width: u32,
    pub height: u32,
    pub non_black: bool,
    /// Compact wire payload: [magic(u32 LE), width(u32 LE), height(u32 LE), seq(u64 LE), Y(w*h), U(w/2*h/2), V(w/2*h/2)]
    pub packet_bytes: Arc<Vec<u8>>,
}

pub fn parse_scrcpy_video_header(buf: &[u8; 80]) -> Result<ScrcpyVideoStreamHeader, String> {
    let raw_name = &buf[0..64];
    let end = raw_name.iter().position(|&b| b == 0).unwrap_or(64);
    let device_name = String::from_utf8_lossy(&raw_name[..end]).trim().to_string();
    let codec_id = String::from_utf8_lossy(&buf[64..68]).to_string();
    let stream_flags = u32::from_be_bytes([buf[68], buf[69], buf[70], buf[71]]);
    let width = u32::from_be_bytes([buf[72], buf[73], buf[74], buf[75]]);
    let height = u32::from_be_bytes([buf[76], buf[77], buf[78], buf[79]]);

    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(format!("Invalid scrcpy video dimensions reported: {width}x{height}"));
    }

    Ok(ScrcpyVideoStreamHeader {
        device_name,
        codec_id,
        stream_flags,
        width,
        height,
    })
}

pub fn parse_scrcpy_packet_header(buf: &[u8; 12]) -> ScrcpyPacketHeader {
    let first_u32 = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
    if first_u32 == 0x8000_0000 {
        let new_w = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let new_h = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);
        if (1..=8192).contains(&new_w) && (1..=8192).contains(&new_h) {
            return ScrcpyPacketHeader {
                is_config: false,
                is_keyframe: false,
                pts_us: 0,
                payload_size: 0,
                new_dimensions: Some((new_w, new_h)),
            };
        }
    }

    let pts_flags = u64::from_be_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ]);
    let payload_size = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);
    ScrcpyPacketHeader {
        is_config: (pts_flags & PACKET_FLAG_CONFIG) != 0,
        is_keyframe: (pts_flags & PACKET_FLAG_KEY_FRAME) != 0,
        pts_us: pts_flags & PACKET_PTS_MASK,
        payload_size,
        new_dimensions: None,
    }
}

pub fn build_ws_accept_key(sec_websocket_key: &str) -> String {
    const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    let mut input = Vec::with_capacity(sec_websocket_key.trim().len() + WS_GUID.len());
    input.extend_from_slice(sec_websocket_key.trim().as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    let digest = sha1_digest(&input);
    base64_encode(&digest)
}

/// Builds the 2–10 byte RFC 6455 FIN + Binary frame header without cloning the payload.
pub fn build_ws_binary_header(payload_len: usize) -> ([u8; 10], usize) {
    let mut hdr = [0u8; 10];
    hdr[0] = 0x82; // FIN + Binary opcode
    if payload_len <= 125 {
        hdr[1] = payload_len as u8;
        (hdr, 2)
    } else if payload_len <= 65535 {
        hdr[1] = 126;
        hdr[2..4].copy_from_slice(&(payload_len as u16).to_be_bytes());
        (hdr, 4)
    } else {
        hdr[1] = 127;
        hdr[2..10].copy_from_slice(&(payload_len as u64).to_be_bytes());
        (hdr, 10)
    }
}

pub fn encode_ws_binary_frame(payload: &[u8]) -> Vec<u8> {
    let (hdr, hdr_len) = build_ws_binary_header(payload.len());
    let mut frame = Vec::with_capacity(hdr_len + payload.len());
    frame.extend_from_slice(&hdr[..hdr_len]);
    frame.extend_from_slice(payload);
    frame
}

fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = if chunk.len() > 1 { chunk[1] as usize } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as usize } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) & 0x3F] as char);
        out.push(TABLE[(n >> 12) & 0x3F] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(n >> 6) & 0x3F] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[n & 0x3F] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(windows)]
mod win_ffmpeg {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryW, SetDllDirectoryW,
    };

    const AV_INPUT_BUFFER_PADDING_SIZE: usize = 64;
    const AV_PIX_FMT_YUV420P: i32 = 0;
    const AV_PIX_FMT_YUVJ420P: i32 = 12;
    const AV_PIX_FMT_NV12: i32 = 23;

    type FnAvMalloc = unsafe extern "C" fn(usize) -> *mut u8;
    type FnAvOptSet = unsafe extern "C" fn(*mut c_void, *const i8, *const i8, i32) -> i32;
    type FnAvPacketAlloc = unsafe extern "C" fn() -> *mut c_void;
    type FnAvPacketFree = unsafe extern "C" fn(*mut *mut c_void);
    type FnAvPacketFromData = unsafe extern "C" fn(*mut c_void, *mut u8, i32) -> i32;
    type FnAvPacketUnref = unsafe extern "C" fn(*mut c_void);
    type FnAvFrameAlloc = unsafe extern "C" fn() -> *mut c_void;
    type FnAvFrameFree = unsafe extern "C" fn(*mut *mut c_void);
    type FnAvFrameUnref = unsafe extern "C" fn(*mut c_void);
    type FnAvCodecFindDecoderByName = unsafe extern "C" fn(*const i8) -> *const c_void;
    type FnAvCodecAllocContext3 = unsafe extern "C" fn(*const c_void) -> *mut c_void;
    type FnAvCodecOpen2 = unsafe extern "C" fn(*mut c_void, *const c_void, *mut *mut c_void) -> i32;
    type FnAvCodecFreeContext = unsafe extern "C" fn(*mut *mut c_void);
    type FnAvCodecFlushBuffers = unsafe extern "C" fn(*mut c_void);
    type FnAvCodecSendPacket = unsafe extern "C" fn(*mut c_void, *const c_void) -> i32;
    type FnAvCodecReceiveFrame = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32;

    fn to_wide_null(path: &Path) -> Vec<u16> {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        wide
    }

    unsafe fn load_sym<T>(module: HMODULE, name: &str) -> Result<T, String> {
        let cname = CString::new(name).map_err(|_| format!("Invalid symbol name `{name}`"))?;
        let proc_ptr = GetProcAddress(module, cname.as_ptr() as *const u8)
            .ok_or_else(|| format!("Missing FFmpeg export `{name}` in bundled DLL"))?;
        Ok(std::mem::transmute_copy(&proc_ptr))
    }

    pub struct FfmpegH264Decoder {
        avutil: HMODULE,
        avcodec: HMODULE,
        ctx: *mut c_void,
        pkt: *mut c_void,
        frame: *mut c_void,
        av_malloc: FnAvMalloc,
        av_packet_free: FnAvPacketFree,
        av_packet_from_data: FnAvPacketFromData,
        av_packet_unref: FnAvPacketUnref,
        av_frame_free: FnAvFrameFree,
        av_frame_unref: FnAvFrameUnref,
        avcodec_free_context: FnAvCodecFreeContext,
        avcodec_flush_buffers: FnAvCodecFlushBuffers,
        avcodec_send_packet: FnAvCodecSendPacket,
        avcodec_receive_frame: FnAvCodecReceiveFrame,
        frame_seq: u64,
    }

    unsafe impl Send for FfmpegH264Decoder {}

    impl Drop for FfmpegH264Decoder {
        fn drop(&mut self) {
            unsafe {
                if !self.frame.is_null() {
                    (self.av_frame_free)(&mut self.frame);
                }
                if !self.pkt.is_null() {
                    (self.av_packet_free)(&mut self.pkt);
                }
                if !self.ctx.is_null() {
                    (self.avcodec_free_context)(&mut self.ctx);
                }
                if !self.avcodec.is_null() {
                    FreeLibrary(self.avcodec);
                }
                if !self.avutil.is_null() {
                    FreeLibrary(self.avutil);
                }
            }
        }
    }

    impl FfmpegH264Decoder {
        pub fn new(scrcpy_dir: &Path, codec_name: &str) -> Result<Self, String> {
            unsafe {
                let dir_w = to_wide_null(scrcpy_dir);
                SetDllDirectoryW(dir_w.as_ptr());

                let avutil_path = to_wide_null(&scrcpy_dir.join("avutil-61.dll"));
                let avcodec_path = to_wide_null(&scrcpy_dir.join("avcodec-63.dll"));

                let avutil = LoadLibraryW(avutil_path.as_ptr());
                if avutil.is_null() {
                    return Err("Failed loading bundled `avutil-61.dll`.".to_string());
                }
                let avcodec = LoadLibraryW(avcodec_path.as_ptr());
                if avcodec.is_null() {
                    FreeLibrary(avutil);
                    return Err("Failed loading bundled `avcodec-63.dll`.".to_string());
                }

                let av_malloc: FnAvMalloc = load_sym(avutil, "av_malloc")?;
                let av_frame_alloc: FnAvFrameAlloc = load_sym(avutil, "av_frame_alloc")?;
                let av_frame_free: FnAvFrameFree = load_sym(avutil, "av_frame_free")?;
                let av_frame_unref: FnAvFrameUnref = load_sym(avutil, "av_frame_unref")?;

                let av_packet_alloc: FnAvPacketAlloc = load_sym(avcodec, "av_packet_alloc")?;
                let av_packet_free: FnAvPacketFree = load_sym(avcodec, "av_packet_free")?;
                let av_packet_from_data: FnAvPacketFromData =
                    load_sym(avcodec, "av_packet_from_data")?;
                let av_packet_unref: FnAvPacketUnref = load_sym(avcodec, "av_packet_unref")?;

                let avcodec_find_decoder_by_name: FnAvCodecFindDecoderByName =
                    load_sym(avcodec, "avcodec_find_decoder_by_name")?;
                let avcodec_alloc_context3: FnAvCodecAllocContext3 =
                    load_sym(avcodec, "avcodec_alloc_context3")?;
                let avcodec_open2: FnAvCodecOpen2 = load_sym(avcodec, "avcodec_open2")?;
                let avcodec_free_context: FnAvCodecFreeContext =
                    load_sym(avcodec, "avcodec_free_context")?;
                let avcodec_flush_buffers: FnAvCodecFlushBuffers =
                    load_sym(avcodec, "avcodec_flush_buffers")?;
                let avcodec_send_packet: FnAvCodecSendPacket =
                    load_sym(avcodec, "avcodec_send_packet")?;
                let avcodec_receive_frame: FnAvCodecReceiveFrame =
                    load_sym(avcodec, "avcodec_receive_frame")?;

                let c_codec = CString::new(codec_name)
                    .map_err(|_| format!("Invalid decoder name `{codec_name}`"))?;
                let codec = avcodec_find_decoder_by_name(c_codec.as_ptr());
                if codec.is_null() {
                    FreeLibrary(avcodec);
                    FreeLibrary(avutil);
                    return Err(format!("Decoder `{codec_name}` unavailable in avcodec-63.dll."));
                }

                let mut ctx = avcodec_alloc_context3(codec);
                if ctx.is_null() {
                    FreeLibrary(avcodec);
                    FreeLibrary(avutil);
                    return Err("avcodec_alloc_context3 failed.".to_string());
                }
                if let Ok(av_opt_set) = load_sym::<FnAvOptSet>(avutil, "av_opt_set") {
                    let _ = av_opt_set(
                        ctx,
                        c"flags".as_ptr().cast(),
                        c"+low_delay".as_ptr().cast(),
                        0,
                    );
                    let _ = av_opt_set(
                        ctx,
                        c"flags2".as_ptr().cast(),
                        c"+fast".as_ptr().cast(),
                        0,
                    );
                }
                if avcodec_open2(ctx, codec, std::ptr::null_mut()) < 0 {
                    avcodec_free_context(&mut ctx);
                    FreeLibrary(avcodec);
                    FreeLibrary(avutil);
                    return Err(format!("avcodec_open2 failed for `{codec_name}`."));
                }

                let mut pkt = av_packet_alloc();
                let mut frame = av_frame_alloc();
                if pkt.is_null() || frame.is_null() {
                    if !frame.is_null() {
                        av_frame_free(&mut frame);
                    }
                    if !pkt.is_null() {
                        av_packet_free(&mut pkt);
                    }
                    avcodec_free_context(&mut ctx);
                    FreeLibrary(avcodec);
                    FreeLibrary(avutil);
                    return Err("Failed allocating AVPacket / AVFrame.".to_string());
                }

                Ok(Self {
                    avutil,
                    avcodec,
                    ctx,
                    pkt,
                    frame,
                    av_malloc,
                    av_packet_free,
                    av_packet_from_data,
                    av_packet_unref,
                    av_frame_free,
                    av_frame_unref,
                    avcodec_free_context,
                    avcodec_flush_buffers,
                    avcodec_send_packet,
                    avcodec_receive_frame,
                    frame_seq: 0,
                })
            }
        }

        pub fn flush(&mut self) {
            unsafe {
                (self.avcodec_flush_buffers)(self.ctx);
            }
        }

        pub fn decode_packet(&mut self, annex_b: &[u8]) -> Result<Vec<DecodedYuvFrame>, String> {
            if annex_b.is_empty() {
                return Ok(Vec::new());
            }
            unsafe {
                let total_alloc = annex_b.len() + AV_INPUT_BUFFER_PADDING_SIZE;
                let buf = (self.av_malloc)(total_alloc);
                if buf.is_null() {
                    return Err("av_malloc returned null for video packet.".to_string());
                }
                std::ptr::copy_nonoverlapping(annex_b.as_ptr(), buf, annex_b.len());
                std::ptr::write_bytes(buf.add(annex_b.len()), 0, AV_INPUT_BUFFER_PADDING_SIZE);

                if (self.av_packet_from_data)(self.pkt, buf, annex_b.len() as i32) < 0 {
                    return Err("av_packet_from_data rejected packet buffer.".to_string());
                }

                let send_ret = (self.avcodec_send_packet)(self.ctx, self.pkt);
                (self.av_packet_unref)(self.pkt);
                if send_ret < 0 && send_ret != -11 {
                    return Err(format!("Video decoder rejected packet (FFmpeg code {send_ret})."));
                }

                let mut out_frames = Vec::new();
                loop {
                    let recv_ret = (self.avcodec_receive_frame)(self.ctx, self.frame);
                    if recv_ret < 0 {
                        break;
                    }

                    // AVFrame layout in FFmpeg 8 (libavutil 61) x86_64:
                    // 0..64: uint8_t* data[8]
                    // 64..96: int linesize[8]
                    // 96..104: uint8_t** extended_data
                    // 104: int width
                    // 108: int height
                    // 112: int nb_samples
                    // 116: int format
                    let base = self.frame as *const u8;
                    let data_ptrs = &*(base as *const [*const u8; 8]);
                    let linesizes = &*(base.add(64) as *const [i32; 8]);
                    let width = *(base.add(104) as *const i32);
                    let height = *(base.add(108) as *const i32);
                    let format = *(base.add(116) as *const i32);

                    if width <= 0
                        || height <= 0
                        || width > 8192
                        || height > 8192
                        || linesizes[0] < width
                        || data_ptrs[0].is_null()
                    {
                        (self.av_frame_unref)(self.frame);
                        return Err(format!(
                            "Decoder produced invalid frame geometry ({width}x{height}, linesize={}).",
                            linesizes[0]
                        ));
                    }

                    let w = width as usize;
                    let h = height as usize;
                    let cw = w / 2;
                    let ch = h / 2;
                    let y_len = w * h;
                    let uv_len = cw * ch;
                    let header_len = 20usize;
                    let total_bytes = header_len + y_len + uv_len + uv_len;

                    self.frame_seq += 1;
                    let mut out = Vec::with_capacity(total_bytes);
                    let base_out: *mut u8 = out.as_mut_ptr();

                    std::ptr::copy_nonoverlapping(
                        VIDEO_FRAME_MAGIC.to_le_bytes().as_ptr(),
                        base_out,
                        4,
                    );
                    std::ptr::copy_nonoverlapping((w as u32).to_le_bytes().as_ptr(), base_out.add(4), 4);
                    std::ptr::copy_nonoverlapping((h as u32).to_le_bytes().as_ptr(), base_out.add(8), 4);
                    std::ptr::copy_nonoverlapping(self.frame_seq.to_le_bytes().as_ptr(), base_out.add(12), 8);

                    // Copy Y plane directly into final frame buffer
                    let y_ptr = base_out.add(header_len);
                    let y_stride = linesizes[0] as usize;
                    for row in 0..h {
                        std::ptr::copy_nonoverlapping(
                            data_ptrs[0].add(row * y_stride),
                            y_ptr.add(row * w),
                            w,
                        );
                    }

                    // Check non-black luminance across 7x7 grid on Y plane
                    let y_dst = std::slice::from_raw_parts(y_ptr, y_len);
                    let mut min_y = 255u8;
                    let mut max_y = 0u8;
                    for gy in 1..=7 {
                        let sy = (h * gy) / 8;
                        for gx in 1..=7 {
                            let sx = (w * gx) / 8;
                            let val = y_dst[sy * w + sx];
                            min_y = min_y.min(val);
                            max_y = max_y.max(val);
                        }
                    }
                    let non_black = (max_y > 24) || (max_y.saturating_sub(min_y) > 10);

                    let u_start = header_len + y_len;
                    let v_start = u_start + uv_len;
                    if (format == AV_PIX_FMT_YUV420P || format == AV_PIX_FMT_YUVJ420P)
                        && !data_ptrs[1].is_null()
                        && !data_ptrs[2].is_null()
                    {
                        let u_stride = linesizes[1] as usize;
                        let v_stride = linesizes[2] as usize;
                        for row in 0..ch {
                            std::ptr::copy_nonoverlapping(
                                data_ptrs[1].add(row * u_stride),
                                base_out.add(u_start + row * cw),
                                cw,
                            );
                            std::ptr::copy_nonoverlapping(
                                data_ptrs[2].add(row * v_stride),
                                base_out.add(v_start + row * cw),
                                cw,
                            );
                        }
                    } else if format == AV_PIX_FMT_NV12 && !data_ptrs[1].is_null() {
                        let uv_stride = linesizes[1] as usize;
                        let u_ptr = base_out.add(u_start);
                        let v_ptr = base_out.add(v_start);
                        for row in 0..ch {
                            let src_row = std::slice::from_raw_parts(
                                data_ptrs[1].add(row * uv_stride),
                                cw * 2,
                            );
                            let dst_off = row * cw;
                            for col in 0..cw {
                                *u_ptr.add(dst_off + col) = src_row[col * 2];
                                *v_ptr.add(dst_off + col) = src_row[col * 2 + 1];
                            }
                        }
                    } else {
                        // Neutral chroma fallback if exotic format appears
                        std::ptr::write_bytes(base_out.add(u_start), 128, uv_len * 2);
                    }
                    out.set_len(total_bytes);

                    (self.av_frame_unref)(self.frame);
                    out_frames.push(DecodedYuvFrame {
                        width: width as u32,
                        height: height as u32,
                        non_black,
                        packet_bytes: Arc::new(out),
                    });
                }

                Ok(out_frames)
            }
        }
    }
}

#[cfg(not(windows))]
mod win_ffmpeg {
    use super::*;
    pub struct FfmpegH264Decoder;
    impl FfmpegH264Decoder {
        pub fn new(_scrcpy_dir: &Path, _codec_name: &str) -> Result<Self, String> {
            Err("Bundled FFmpeg DLL decoding is Windows-only.".to_string())
        }
        pub fn decode_packet(&mut self, _annex_b: &[u8]) -> Result<Vec<DecodedYuvFrame>, String> {
            Ok(Vec::new())
        }
        pub fn flush(&mut self) {}
    }
}

pub use win_ffmpeg::FfmpegH264Decoder;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scrcpy_v5_video_and_packet_headers() {
        let mut hdr = [0u8; 80];
        let name = b"sdk_gphone16k_x86_64";
        hdr[..name.len()].copy_from_slice(name);
        hdr[64..68].copy_from_slice(b"h264");
        hdr[68..72].copy_from_slice(&0x8000_0000u32.to_be_bytes());
        hdr[72..76].copy_from_slice(&576u32.to_be_bytes());
        hdr[76..80].copy_from_slice(&1280u32.to_be_bytes());

        let parsed = parse_scrcpy_video_header(&hdr).unwrap();
        assert_eq!(parsed.device_name, "sdk_gphone16k_x86_64");
        assert_eq!(parsed.codec_id, "h264");
        assert_eq!(parsed.width, 576);
        assert_eq!(parsed.height, 1280);

        let mut cfg_pkt = [0u8; 12];
        cfg_pkt[0..8].copy_from_slice(&PACKET_FLAG_CONFIG.to_be_bytes());
        cfg_pkt[8..12].copy_from_slice(&32u32.to_be_bytes());
        let p1 = parse_scrcpy_packet_header(&cfg_pkt);
        assert!(p1.is_config);
        assert!(!p1.is_keyframe);
        assert_eq!(p1.payload_size, 32);

        let mut key_pkt = [0u8; 12];
        key_pkt[0..8].copy_from_slice(&(PACKET_FLAG_KEY_FRAME | 0x04d7_c499u64).to_be_bytes());
        key_pkt[8..12].copy_from_slice(&38047u32.to_be_bytes());
        let p2 = parse_scrcpy_packet_header(&key_pkt);
        assert!(!p2.is_config);
        assert!(p2.is_keyframe);
        assert_eq!(p2.pts_us, 0x04d7_c499);
        assert_eq!(p2.payload_size, 38047);
        assert_eq!(p2.new_dimensions, None);

        let resize_pkt = [0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x02, 0x40];
        let p3 = parse_scrcpy_packet_header(&resize_pkt);
        assert_eq!(p3.new_dimensions, Some((1280, 576)));
        assert_eq!(p3.payload_size, 0);
    }

    #[test]
    fn builds_rfc6455_websocket_accept_and_binary_frame() {
        assert_eq!(
            build_ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
        let frame = encode_ws_binary_frame(&[1, 2, 3, 4]);
        assert_eq!(frame, vec![0x82, 4, 1, 2, 3, 4]);
        let (hdr, hdr_len) = build_ws_binary_header(4);
        assert_eq!(&hdr[..hdr_len], &[0x82, 4]);
        let (hdr126, hdr126_len) = build_ws_binary_header(1100);
        assert_eq!(hdr126_len, 4);
        assert_eq!(&hdr126[..4], &[0x82, 126, 0x04, 0x4c]);
    }
}
