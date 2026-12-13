//! Hand ports of `cms_ee` functions the translator could not draft: the
//! per-frame DVD/BGM streaming driver and its helpers.

use super::vl_b::{call, call32, positive};
use crate::guest::Guest;
use crate::rt::{self, sx, Mem};
use sor_ps2::Ps2F32;

// ---- globals ----
/// How the game reads its files: 0 and 1 the disc, 2 one image on the
/// host, 3 single files on the host.
const MEDIA: u32 = 0x0052_4660;
/// Bit per load queue level that has a read in flight.
const LOAD_BUSY: u32 = 0x0052_4662;
const DVD_MAIN_FLAG: u32 = 0x0052_4667;
const RPC_SEMA: u32 = 0x0052_4668;
const RPC_CLIENT: u32 = 0x0052_6960;
const RPC_CMD: u32 = 0x30000;
const SEND_DATA_CNT: u32 = 0x004b_1ce4;
const SEND_DATA_STACK: u32 = 0x0052_4920;
const SEND_DATA_SIZE: u32 = 16;
const IOP_BUF_ADDR: u32 = 0x0052_4670;
const IOP_BUF_SIZE: u32 = 0x0052_4690;
/// Per channel `{ state, size, addr }` of the block the IOP wants next.
const IOP_REQ: u32 = 0x0052_48c0;
const IOP_REQ_SIZE: u32 = 4;
const IOP_REQ_ADDR: u32 = 8;
const IOP_REQ_STOPPED: u32 = 2;
const TOC_TBL: u32 = 0x0052_4180;
const BGM_STREAMS: u32 = 0x0052_49a0;
const BGM_STREAM_SIZE: u32 = 0x15c;
const BGM_STREAM_NUM: u32 = 6;
const LOAD_STREAMS: u32 = 0x0052_51d0;
const LOAD_STREAM_SIZE: u32 = 0x88;
const MOVIE_STREAM: u32 = 0x0052_52e0;
const LOAD_QUE: u32 = 0x0052_5490;
const LOAD_QUE_SIZE: u32 = 52;
const LOAD_QUE_LEVELS: u32 = 4;
const LOAD_QUE_SLOTS: u8 = 12;
const FREE_HANDLE_CNT: u32 = 0x004b_1d00;
const FREE_HANDLES: u32 = 0x0052_5dd0;
const LOAD_REQS: u32 = 0x0052_5e00;
const LOAD_REQ_SIZE: u32 = 12;
const FREE_REQ_CNT: u32 = 0x004b_1d04;
const FREE_REQS: u32 = 0x0052_6880;
const CMS_EE: u32 = 0x0052_3f00;
const PATH_BUF: u32 = 0x0052_6990;
const STR_VERSION: u32 = 0x004a_02b8; // ";1"
const STR_HOST: u32 = 0x004a_02c0; // "host0:"
const STR_BACKSLASH: u32 = 0x004a_02c8; // "\\"
const FMT_SEEK_ERROR: u32 = 0x004a_0260;
const FMT_READ_ERROR: u32 = 0x004a_0280;

// ---- classCMS_EE ----
const EE_IMAGE_FILE_SIZE: u32 = 36;
const EE_FILE_PATH: u32 = 0x240;
const EE_INFO_TBL: u32 = 0x280;
const EE_IMAGE_PATH: u32 = 0x2c0;

// ---- CMS_EE_SEND_DATA ----
const SD_CH: u32 = 0x0;
const SD_CMD: u32 = 0x1;
const SD_PARAM: u32 = 0x2;
const SD_ARG0: u32 = 0x4;
const SD_ARG1: u32 = 0x8;
const SD_ARG2: u32 = 0xc;

// ---- IOP commands ----
const IOP_PLAY: u8 = 5;
const IOP_LAST_BLOCK: u8 = 6;
const IOP_PAUSE: u8 = 7;
const IOP_PITCH: u8 = 10;
const IOP_BLOCK_SENT: u8 = 11;
const IOP_VOLUME: u8 = 12;
const IOP_RESET: u8 = 13;

// ---- CMS_BGM_STREAM (the load streams share the first fields) ----
const ST_PLAYING: u32 = 0x1;
const ST_REQ: u32 = 0x4;
const ST_CH: u32 = 0x8;
const ST_KIND: u32 = 0x9;
const ST_STATUS: u32 = 0xa;
const ST_STATE: u32 = 0xc;
const ST_STEP: u32 = 0xd;
const ST_E: u32 = 0xe;
const ST_END_CNT: u32 = 0xf;
const ST_BANK: u32 = 0x10;
const ST_LOAD_SECT: u32 = 0x14;
const ST_BUF: u32 = 0x18;
const ST_DATA: u32 = 0x1c;
const ST_SIZE: u32 = 0x20;
const ST_FILE_NO: u32 = 0x24;
const ST_NAME: u32 = 0x28;
const ST_CMD: u32 = 0x88;
const ST_CMD_READ: u32 = 0x98;
const ST_CMD_NUM: u32 = 0x9a;
const ST_FLAG: u32 = 0x9b;
const ST_CMD_MODE: u32 = 0x9c;
const ST_CMD_PITCH: u32 = 0x9e;
const ST_CMD_FADE: u32 = 0xa0;
const ST_CMD_FILE_NO: u32 = 0xa4;
const ST_CMD_VOL_L: u32 = 0xa8;
const ST_CMD_VOL_R: u32 = 0xac;
const ST_DMA: u32 = 0xb0;
const ST_DMA_ADDR: u32 = 0xb4;
const ST_DMA_SIZE: u32 = 0xb8;
const ST_DMA_MODE: u32 = 0xbc;
const ST_DMA_ID: u32 = 0xc0;
const ST_BLOCK_ALIGN: u32 = 0xc4;
const ST_SAMPLES: u32 = 0xc8;
const ST_RATE: u32 = 0xcc;
const ST_PITCH: u32 = 0xd0;
const ST_PITCH_SENT: u32 = 0xd2;
const ST_D4: u32 = 0xd4;
const ST_MODE: u32 = 0xd8;
const ST_PCM: u32 = 0xdc;
const ST_PCM_SIZE: u32 = 0xe0;
const ST_PCM_FILL: u32 = 0xe4;
const ST_READ_PTR: u32 = 0xe8;
const ST_READ_END: u32 = 0xec;
const ST_READ_SECT: u32 = 0xf8;
const ST_READING: u32 = 0x100;
const ST_READ_TOTAL: u32 = 0x104;
const ST_READ_STATE: u32 = 0x108;
const ST_PCM_SIDE: u32 = 0x109;
const ST_NEXT_SECT: u32 = 0x10a;
const ST_DECODED: u32 = 0x138;
const ST_LOOP_START: u32 = 0x13c;
const ST_LOOP_END: u32 = 0x140;
const ST_TOTAL: u32 = 0x144;
const ST_LOOP_PRED0: u32 = 0x148;
const ST_LOOP_PRED1: u32 = 0x14a;
const ST_DEC0: u32 = 0x14c;
const ST_DEC1: u32 = 0x150;
const ST_DEC2: u32 = 0x154;
const ST_DEC3: u32 = 0x158;

// Stream flags, states and statuses.
const FLAG_STOP: u8 = 0x40;
const FLAG_PLAY: u8 = 0x80;
const MODE_NO_LOOP_OFF: u16 = 0xdfff;
const MODE_STEREO: u16 = 0x1000;
const STATUS_ENDING: u16 = 0x10;
const KIND_ON_MEMORY: u8 = 3;
/// Half of the PCM double buffer.
const PCM_SIDE_SIZE: u32 = 0x8000;

// ---- stream header ----
const HD_CHANNELS: u32 = 0x4;
const HD_FORMAT: u32 = 0x6;
const HD_LOOP_START: u32 = 0x10;
const HD_LOOP_END: u32 = 0x14;
const HD_LOOP_PRED0: u32 = 0x18;
const HD_LOOP_PRED1: u32 = 0x1a;
const HD_SAMPLES: u32 = 0x1c;
const HD_RATE: u32 = 0x20;

// ---- CMS_LOAD_HANDLE ----
const LH_REQ: u32 = 0x2;
const LH_REQ_NUM: u32 = 0x3;
const LH_REQ_IDX: u32 = 0x4;
const LH_LSN: u32 = 0x24;
const LH_FD: u32 = 0x28;
const LH_NAME: u32 = 0x2c;
const LH_BANK: u32 = 0x88;
const LH_FILE: u32 = 0x8c;
const LH_FILE_SIZE: u32 = 0x90;
const LH_MODE: u32 = 0xb0;
const REQ_DONE: i8 = 3;
const REQ_STOP: u8 = 0x80;

// ---- CMS_LOAD_REQ ----
const LR_ADR: u32 = 0x0;
const LR_SECT: u32 = 0x4;
const LR_SIZE: u32 = 0x8;

// ---- CMS_LOAD_QUE_CONTROL ----
const LQ_STAT: u32 = 0x0;
const LQ_NUM: u32 = 0x1;
const LQ_READ: u32 = 0x2;
const LQ_WRITE: u32 = 0x3;
const LQ_HANDLE: u32 = 0x4;

// ---- callees ----
const FN_WAIT_SEMA: u32 = 0x10ed20;
const FN_SIGNAL_SEMA: u32 = 0x10ed00;
const FN_SIF_DMA_STAT: u32 = 0x10f080;
const FN_SIF_SET_DMA: u32 = 0x10f0a0;
const FN_FLUSH_CACHE: u32 = 0x10f5d8;
const FN_SIF_CALL_RPC: u32 = 0x112c28;
const FN_OPEN: u32 = 0x114068;
const FN_CLOSE: u32 = 0x1142f8;
const FN_LSEEK: u32 = 0x114470;
const FN_READ: u32 = 0x1146b0;
const FN_CMS_ENTER: u32 = 0x118da0;
const FN_CMS_LEAVE: u32 = 0x118df0;
const FN_CD_SEARCH_FILE: u32 = 0x120190;
const FN_CD_SYNC: u32 = 0x1203a0;
const FN_CD_READ: u32 = 0x120dd8;
const FN_CD_GET_ERROR: u32 = 0x121078;
const FN_PRINTF: u32 = 0x126f60;
const FN_STRCAT: u32 = 0x127468;
const FN_STRCPY: u32 = 0x127870;
const FN_ON_MEMORY_STREAM: u32 = 0x27caf0;
const FN_BGM_COMMAND: u32 = 0x27dc20;
const FN_STR_DECODE: u32 = 0x27ec30;
const FN_READ_SECT: u32 = 0x27f330;
const FN_SEARCH_SECT: u32 = 0x27f510;
const FN_STR_LOAD_QUE_MAIN: u32 = 0x27f710;
const FN_STR_SET_LOAD_REQ_DATA: u32 = 0x281140;
const FN_GET_LOAD_HANDLE: u32 = 0x2812e0;
const FN_MOVIE_STREAM: u32 = 0x30e6d0;

fn arg32(int: &[u64], i: usize) -> u32 {
    int.get(i).copied().unwrap_or(0) as u32
}

/// Whether a callee's `int` result is negative, as the original's test of
/// the whole 64-bit register sees it.
fn negative(ret: u64) -> bool {
    (ret as i64) < 0
}

// ---- the send data stack and the IOP server ----

/// `Cms_PulSendData`: takes a send data block off the stack.
///
/// # Panics
///
/// When the stack is empty, where the original executes `break`.
fn pul_send_data(m: &mut Mem<'_>) -> u32 {
    call(m, FN_CMS_ENTER, &[]);
    let cnt = m.r_u32(SEND_DATA_CNT).wrapping_sub(1);
    m.w_u32(SEND_DATA_CNT, cnt);
    assert!(
        (cnt as i32) >= 0,
        "Cms_PulSendData: break, the send data stack is empty"
    );
    let cnt = m.r_u32(SEND_DATA_CNT);
    let data = m.r_u32(SEND_DATA_STACK.wrapping_add(cnt << 2));
    call(m, FN_CMS_LEAVE, &[]);
    data
}

/// `Cms_PushSendData`: gives a send data block back.
fn push_send_data(m: &mut Mem<'_>, data: u32) {
    call(m, FN_CMS_ENTER, &[]);
    let cnt = m.r_u32(SEND_DATA_CNT);
    m.w_u32(SEND_DATA_STACK.wrapping_add(cnt << 2), data);
    let cnt = m.r_u32(SEND_DATA_CNT);
    m.w_u32(SEND_DATA_CNT, cnt.wrapping_add(1));
    call(m, FN_CMS_LEAVE, &[]);
}

/// `Cms_CallRpcIOPServer(0x30000, data, 16)`: sends the block to the IOP
/// sound server, trying up to five times.
fn call_rpc_iop_server(m: &mut Mem<'_>, data: u32) {
    let sema = m.r_u32(RPC_SEMA);
    call(m, FN_WAIT_SEMA, &[sema]);
    for _ in 0..5 {
        let failed = call(
            m,
            FN_SIF_CALL_RPC,
            &[RPC_CLIENT, RPC_CMD, 0, data, SEND_DATA_SIZE, 0, 0, 0, 0],
        );
        if failed == 0 {
            break;
        }
    }
    let sema = m.r_u32(RPC_SEMA);
    call(m, FN_SIGNAL_SEMA, &[sema]);
}

/// Sends one command with a 32-bit argument to the IOP server.
fn send_command(m: &mut Mem<'_>, ch: u8, cmd: u8, arg0: Option<u32>) {
    let data = pul_send_data(m);
    m.w_u8(data.wrapping_add(SD_CH), ch);
    m.w_u8(data.wrapping_add(SD_CMD), cmd);
    if let Some(arg0) = arg0 {
        m.w_u32(data.wrapping_add(SD_ARG0), arg0);
    }
    call_rpc_iop_server(m, data);
    push_send_data(m, data);
}

// ---- pieces the on-memory and the DVD stream state machines share ----

/// `Cms_BgmGetCommand`: the next queued command of a stream, 0 for none.
fn bgm_get_command(m: &mut Mem<'_>, stream: u32) -> u8 {
    let mut cmd = 0;
    call(m, FN_CMS_ENTER, &[]);
    let num = m.r_u8(stream.wrapping_add(ST_CMD_NUM));
    if num != 0 {
        m.w_u8(stream.wrapping_add(ST_CMD_NUM), num - 1);
        let read = m.r_u8(stream.wrapping_add(ST_CMD_READ));
        cmd = m.r_u8(stream.wrapping_add(u32::from(read)).wrapping_add(ST_CMD));
        let read = read.wrapping_add(1);
        m.w_u8(stream.wrapping_add(ST_CMD_READ), read);
        if read >= 16 {
            m.w_u8(stream.wrapping_add(ST_CMD_READ), 0);
        }
    }
    call(m, FN_CMS_LEAVE, &[]);
    cmd
}

/// Drops queued commands up to a start command (1). Whether one was found.
fn take_start_command(m: &mut Mem<'_>, stream: u32) -> bool {
    loop {
        m.step();
        match bgm_get_command(m, stream) {
            1 => return true,
            0 => return false,
            _ => {}
        }
    }
}

/// The state of a load request: 1 while there is none or it is pending,
/// -1 once it was stopped, 0 when it is done.
fn req_status(m: &mut Mem<'_>, req: u32) -> i32 {
    if req == 0 {
        return 1;
    }
    let state = m.r_i8(req.wrapping_add(LH_REQ));
    if state < 0 {
        -1
    } else {
        i32::from(state != REQ_DONE)
    }
}

/// `Cms_ReleaseLoadHandle`: gives a finished load handle of `owner` back
/// to the free pool.
fn release_load_handle(m: &mut Mem<'_>, owner: u32, req: u32) {
    if m.r_i8(req.wrapping_add(LH_REQ)) == REQ_DONE {
        m.w_u32(owner.wrapping_add(ST_REQ), 0);
        m.w_u8(req.wrapping_add(LH_REQ), 0);
        let cnt = m.r_u32(FREE_HANDLE_CNT);
        m.w_u32(FREE_HANDLES.wrapping_add(cnt << 2), req);
        let cnt = m.r_u32(FREE_HANDLE_CNT);
        m.w_u32(FREE_HANDLE_CNT, cnt.wrapping_add(1));
    }
}

/// Takes the format, length and loop points from the stream header.
fn read_header(m: &mut Mem<'_>, stream: u32, header: u32) {
    let channels = m.r_u16(header.wrapping_add(HD_CHANNELS));
    let mode = m.r_u16(stream.wrapping_add(ST_MODE));
    m.w_u16(
        stream.wrapping_add(ST_MODE),
        mode | (channels.wrapping_sub(1) << 12),
    );
    let format = m.r_u16(header.wrapping_add(HD_FORMAT));
    let mode = m.r_u16(stream.wrapping_add(ST_MODE));
    m.w_u16(stream.wrapping_add(ST_MODE), mode | (format << 14));
    let samples = m.r_u32(header.wrapping_add(HD_SAMPLES));
    m.w_u32(stream.wrapping_add(ST_SAMPLES), samples);
    let rate = m.r_u32(header.wrapping_add(HD_RATE));
    m.w_u32(stream.wrapping_add(ST_RATE), rate);
    m.w_u32(stream.wrapping_add(ST_DECODED), 0);
    let loop_start = m.r_u32(header.wrapping_add(HD_LOOP_START));
    m.w_u32(stream.wrapping_add(ST_LOOP_START), loop_start);
    let loop_end = m.r_u32(header.wrapping_add(HD_LOOP_END));
    m.w_u32(stream.wrapping_add(ST_LOOP_END), loop_end);
    let pred0 = m.r_u16(header.wrapping_add(HD_LOOP_PRED0));
    m.w_u16(stream.wrapping_add(ST_LOOP_PRED0), pred0);
    let pred1 = m.r_u16(header.wrapping_add(HD_LOOP_PRED1));
    m.w_u16(stream.wrapping_add(ST_LOOP_PRED1), pred1);
}

/// A stream without a loop start loops from its beginning.
fn default_loop_start(m: &mut Mem<'_>, stream: u32) {
    if m.r_u32(stream.wrapping_add(ST_LOOP_START)) == u32::MAX {
        m.w_u32(stream.wrapping_add(ST_LOOP_START), 0);
        m.w_u16(stream.wrapping_add(ST_LOOP_PRED0), 0);
        m.w_u16(stream.wrapping_add(ST_LOOP_PRED1), 0);
    }
}

/// Clears the decoder's position.
fn reset_decoder(m: &mut Mem<'_>, stream: u32) {
    m.w_u16(stream.wrapping_add(ST_NEXT_SECT), 0);
    m.w_u32(stream.wrapping_add(ST_DECODED), 0);
    m.w_u32(stream.wrapping_add(ST_DEC0), 0);
    m.w_u32(stream.wrapping_add(ST_DEC1), 0);
    m.w_u32(stream.wrapping_add(ST_DEC2), 0);
    m.w_u32(stream.wrapping_add(ST_DEC3), 0);
}

/// Sends the first decoded block to the channel's IOP buffer.
fn send_first_block(m: &mut Mem<'_>, stream: u32, ch: u32) {
    let pcm = m.r_u32(stream.wrapping_add(ST_PCM));
    m.w_u32(stream.wrapping_add(ST_DMA), pcm);
    let addr = m.r_u32(IOP_BUF_ADDR.wrapping_add(ch << 2));
    m.w_u32(stream.wrapping_add(ST_DMA_ADDR), addr);
    let half = m.r_i32(IOP_BUF_SIZE.wrapping_add(ch << 2)) / 2;
    m.w_i32(stream.wrapping_add(ST_DMA_SIZE), half);
    m.w_u32(stream.wrapping_add(ST_DMA_MODE), 0);
    let half = m.r_i32(IOP_BUF_SIZE.wrapping_add(ch << 2)) / 2;
    let pcm = m.r_u32(stream.wrapping_add(ST_PCM));
    call(
        m,
        FN_FLUSH_CACHE,
        &[pcm, pcm.wrapping_add(half as u32 & !1)],
    );
    let id = call32(m, FN_SIF_SET_DMA, &[stream.wrapping_add(ST_DMA), 1]);
    m.w_u32(stream.wrapping_add(ST_DMA_ID), id);
}

/// Whether the DMA transfer of the stream's last block has finished.
fn dma_done(m: &mut Mem<'_>, stream: u32) -> bool {
    let id = m.r_u32(stream.wrapping_add(ST_DMA_ID));
    negative(call(m, FN_SIF_DMA_STAT, &[id]))
}

/// Runs the queued commands and, once a play command came, starts the
/// channel on the IOP and decodes the second block.
fn start_playing(m: &mut Mem<'_>, stream: u32, ch: u32) {
    if negative(call(m, FN_BGM_COMMAND, &[stream])) {
        return;
    }
    if m.r_u8(stream.wrapping_add(ST_FLAG)) & FLAG_PLAY == 0 {
        return;
    }
    m.w_u16(stream.wrapping_add(ST_STATUS), 4);
    m.w_u8(stream.wrapping_add(ST_STATE), 4);
    m.w_u8(stream.wrapping_add(ST_STEP), 0);
    m.w_u8(stream.wrapping_add(ST_E), 0);
    m.w_u8(stream.wrapping_add(ST_END_CNT), 0);
    m.w_u8(stream.wrapping_add(ST_PCM_SIDE), 1);
    m.w_u32(stream.wrapping_add(ST_PCM_FILL), 0);
    m.w_u8(stream.wrapping_add(ST_STEP), 1);
    let data = pul_send_data(m);
    m.w_u8(data.wrapping_add(SD_CH), ch as u8);
    m.w_u8(data.wrapping_add(SD_CMD), IOP_PLAY);
    let rate = m.r_u32(stream.wrapping_add(ST_RATE));
    m.w_u16(data.wrapping_add(SD_PARAM), rate as u16);
    let size = m.r_u32(stream.wrapping_add(ST_DMA_SIZE));
    m.w_u32(data.wrapping_add(SD_ARG0), size);
    call_rpc_iop_server(m, data);
    m.w_u8(data.wrapping_add(SD_CH), ch as u8);
    m.w_u8(data.wrapping_add(SD_CMD), IOP_PITCH);
    let pitch = m.r_u16(stream.wrapping_add(ST_PITCH));
    m.w_u32(data.wrapping_add(SD_ARG0), u32::from(pitch));
    call_rpc_iop_server(m, data);
    push_send_data(m, data);
    let size = m.r_u32(stream.wrapping_add(ST_PCM_SIZE));
    call(m, FN_STR_DECODE, &[stream, size >> 2]);
}

/// The decode step of a playing stream: fills the free half of the PCM
/// buffer. Returns `false` when the half is not full yet and the stream
/// is done for this frame.
fn decode_block(m: &mut Mem<'_>, stream: u32) -> bool {
    if m.r_u8(stream.wrapping_add(ST_STEP)) != 1 {
        return true;
    }
    let size = m.r_u32(stream.wrapping_add(ST_PCM_SIZE));
    let ret = call(m, FN_STR_DECODE, &[stream, size >> 2]);
    if ret == 0 {
        return true;
    }
    if positive(ret) {
        if m.r_u32(stream.wrapping_add(ST_PCM_SIZE)) != m.r_u32(stream.wrapping_add(ST_PCM_FILL))
            && m.r_i16(stream.wrapping_add(ST_NEXT_SECT)) >= 0
        {
            return false;
        }
    } else {
        // The stream's end: this is its last block.
        let ends = m.r_u8(stream.wrapping_add(ST_END_CNT));
        m.w_u8(stream.wrapping_add(ST_END_CNT), ends.wrapping_add(1));
        m.w_u16(stream.wrapping_add(ST_STATUS), STATUS_ENDING);
    }
    m.w_u8(stream.wrapping_add(ST_STEP), 2);
    let side = u32::from(m.r_u8(stream.wrapping_add(ST_PCM_SIDE)));
    let pcm = m.r_u32(stream.wrapping_add(ST_PCM));
    let block = pcm.wrapping_add((side << 15) & !1);
    call(
        m,
        FN_FLUSH_CACHE,
        &[block, block.wrapping_add(PCM_SIDE_SIZE)],
    );
    true
}

/// Sends the decoded half of the PCM buffer to where the IOP asked for
/// it and switches halves.
fn send_block(m: &mut Mem<'_>, stream: u32, ch: u32, iop_req: u32) {
    if m.r_u8(stream.wrapping_add(ST_END_CNT)) != 0 {
        let fill = m.r_u32(stream.wrapping_add(ST_PCM_FILL));
        send_command(m, ch as u8, IOP_LAST_BLOCK, Some((fill & 0x7fff_ffff) << 2));
    }
    let side = u32::from(m.r_u8(stream.wrapping_add(ST_PCM_SIDE)));
    let pcm = m.r_u32(stream.wrapping_add(ST_PCM));
    m.w_u32(stream.wrapping_add(ST_DMA), pcm.wrapping_add(side << 15));
    let addr = m.r_u32(iop_req.wrapping_add(IOP_REQ_ADDR));
    m.w_u32(stream.wrapping_add(ST_DMA_ADDR), addr);
    let size = m.r_u32(iop_req.wrapping_add(IOP_REQ_SIZE));
    m.w_u32(stream.wrapping_add(ST_DMA_SIZE), size);
    m.w_u32(stream.wrapping_add(ST_DMA_MODE), 0);
    let id = call32(m, FN_SIF_SET_DMA, &[stream.wrapping_add(ST_DMA), 1]);
    m.w_u32(stream.wrapping_add(ST_DMA_ID), id);
    m.w_u8(stream.wrapping_add(ST_STEP), 0);
    m.w_u32(stream.wrapping_add(ST_PCM_FILL), 0);
    let side = m.r_u8(stream.wrapping_add(ST_PCM_SIDE));
    m.w_u8(stream.wrapping_add(ST_PCM_SIDE), side ^ 1);
}

/// After a block arrived on the IOP: decode the next one, or wait for the
/// IOP to finish when that was the last.
fn next_block(m: &mut Mem<'_>, stream: u32) {
    if m.r_u16(stream.wrapping_add(ST_STATUS)) == STATUS_ENDING {
        m.w_u8(stream.wrapping_add(ST_STATE), 9);
        m.w_u8(stream.wrapping_add(ST_STEP), 0);
    } else {
        m.w_u8(stream.wrapping_add(ST_STEP), 1);
    }
}

/// Puts the stream back to idle.
fn set_idle(m: &mut Mem<'_>, stream: u32) {
    m.w_u16(stream.wrapping_add(ST_STATUS), 0);
    m.w_u8(stream.wrapping_add(ST_STATE), 0);
    m.w_u8(stream.wrapping_add(ST_STEP), 0);
    m.w_u8(stream.wrapping_add(ST_FLAG), 0);
}

/// The IOP stopped the channel: idle the stream and silence the channel.
fn stop_stream(m: &mut Mem<'_>, stream: u32, ch: u32) {
    set_idle(m, stream);
    send_command(m, ch as u8, IOP_LAST_BLOCK, Some(u32::MAX));
}

/// State 7, stopping: cancel the load request and silence the channel,
/// then wait for the request to go away.
fn stopping(m: &mut Mem<'_>, stream: u32, ch: u32) {
    if m.r_u8(stream.wrapping_add(ST_STEP)) == 0 {
        m.w_u8(stream.wrapping_add(ST_STEP), 1);
        let req = m.r_u32(stream.wrapping_add(ST_REQ));
        if req != 0 {
            let state = m.r_u8(req.wrapping_add(LH_REQ));
            m.w_u8(req.wrapping_add(LH_REQ), state | REQ_STOP);
        }
        send_command(m, ch as u8, IOP_LAST_BLOCK, Some(u32::MAX));
    } else {
        let req = m.r_u32(stream.wrapping_add(ST_REQ));
        if req_status(m, req) != 0 {
            set_idle(m, stream);
        }
    }
}

/// Tells the IOP the pitch when it changed.
fn pitch_changed(m: &mut Mem<'_>, stream: u32) -> bool {
    m.r_u16(stream.wrapping_add(ST_PITCH)) != m.r_u16(stream.wrapping_add(ST_PITCH_SENT))
}

fn send_pitch(m: &mut Mem<'_>, stream: u32, data: u32) {
    let ch = m.r_u8(stream.wrapping_add(ST_CH));
    m.w_u8(data.wrapping_add(SD_CH), ch);
    m.w_u8(data.wrapping_add(SD_CMD), IOP_PITCH);
    let pitch = m.r_u16(stream.wrapping_add(ST_PITCH));
    m.w_u32(data.wrapping_add(SD_ARG0), u32::from(pitch));
    call_rpc_iop_server(m, data);
    push_send_data(m, data);
}

// ---- Cms_OnMemoryStream ----

/// `Cms_OnMemoryStream__FP14CMS_BGM_STREAM` at `0x27caf0` (3124 bytes), decomp `cms_ee/27caf0_Cms_OnMemoryStream.cpp`.
///
/// One frame of a BGM stream whose data is all in memory: waits for the
/// start command, reads the header, sends the first block, starts the
/// channel and then keeps the IOP fed from a double buffer.
pub fn Cms_OnMemoryStream_27caf0(g: &mut dyn Guest, p0: u32) {
    let r = run_27caf0(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_27caf0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    on_memory_stream(m, arg32(int, 0));
    (0, Ps2F32::ZERO)
}

fn on_memory_stream(m: &mut Mem<'_>, stream: u32) {
    let state = m.r_u8(stream.wrapping_add(ST_STATE));
    let ch = u32::from(m.r_u8(stream.wrapping_add(ST_CH)));
    let iop_req = IOP_REQ + ch * 12;
    match state {
        0 | 2 | 3 => {
            if state == 0 {
                if !take_start_command(m, stream) {
                    return;
                }
                let file_no = m.r_u32(stream.wrapping_add(ST_CMD_FILE_NO));
                m.w_u32(stream.wrapping_add(ST_FILE_NO), file_no);
                m.w_u8(stream.wrapping_add(ST_STATE), 2);
                m.w_u8(stream.wrapping_add(ST_STEP), 0);
            }
            if state != 3 {
                m.w_u8(stream.wrapping_add(ST_STATE), 3);
                m.w_u16(stream.wrapping_add(ST_STATUS), 1);
                m.w_u16(stream.wrapping_add(ST_MODE), 0);
                m.w_u16(stream.wrapping_add(ST_PITCH), 0);
                m.w_u16(stream.wrapping_add(ST_PITCH_SENT), 0);
            }
            on_memory_start(m, stream, ch);
        }
        4 => {
            if negative(call(m, FN_BGM_COMMAND, &[stream])) {
                return;
            }
            if pitch_changed(m, stream) {
                let data = pul_send_data(m);
                let pitch = m.r_u16(stream.wrapping_add(ST_PITCH));
                m.w_u16(stream.wrapping_add(ST_PITCH_SENT), pitch);
                send_pitch(m, stream, data);
            }
            if m.r_u32(iop_req) == IOP_REQ_STOPPED {
                stop_stream(m, stream, ch);
                return;
            }
            if !decode_block(m, stream) {
                return;
            }
            if m.r_u8(stream.wrapping_add(ST_STEP)) == 2
                && m.r_i32(iop_req.wrapping_add(IOP_REQ_SIZE)) > 0
            {
                send_block(m, stream, ch, iop_req);
            }
            if m.r_u8(stream.wrapping_add(ST_STEP)) != 0 {
                return;
            }
            if !dma_done(m, stream) {
                return;
            }
            next_block(m, stream);
            send_command(m, ch as u8, IOP_BLOCK_SENT, None);
        }
        7 => stopping(m, stream, ch),
        9 => {
            if m.r_u32(iop_req) == IOP_REQ_STOPPED {
                stop_stream(m, stream, ch);
            }
        }
        _ => {}
    }
}

/// State 3 of an on-memory stream: from the header to the play command.
fn on_memory_start(m: &mut Mem<'_>, stream: u32, ch: u32) {
    let step = m.r_u8(stream.wrapping_add(ST_STEP));
    if step > 3 {
        return;
    }
    if step == 0 {
        m.w_u8(stream.wrapping_add(ST_STEP), 1);
        let header = m.r_u32(stream.wrapping_add(ST_BUF));
        read_header(m, stream, header);
        let samples = m.r_u32(stream.wrapping_add(ST_SAMPLES));
        let channels = u32::from(m.r_u16(header.wrapping_add(HD_CHANNELS)));
        let buf = m.r_u32(stream.wrapping_add(ST_BUF));
        m.w_u32(
            stream.wrapping_add(ST_DATA),
            buf.wrapping_add(channels.wrapping_mul(samples << 1) & !1),
        );
        if negative(call(m, FN_BGM_COMMAND, &[stream])) {
            return;
        }
        default_loop_start(m, stream);
        if m.r_u32(stream.wrapping_add(ST_LOOP_END)) == u32::MAX {
            let samples = m.r_u32(stream.wrapping_add(ST_SAMPLES));
            m.w_u32(stream.wrapping_add(ST_LOOP_END), samples & !1);
        }
        let total = m.r_u32(header.wrapping_add(HD_SAMPLES));
        m.w_u32(stream.wrapping_add(ST_TOTAL), total);
        m.w_u32(stream.wrapping_add(ST_READ_TOTAL), u32::MAX);
        m.w_u8(stream.wrapping_add(ST_PCM_SIDE), 0);
        m.w_u32(stream.wrapping_add(ST_D4), 0x80);
        m.w_u32(stream.wrapping_add(ST_PCM_FILL), 0);
        m.w_u8(stream.wrapping_add(ST_READ_STATE), 0);
        let buf = m.r_u32(stream.wrapping_add(ST_BUF));
        m.w_u32(stream.wrapping_add(ST_READ_PTR), buf);
        reset_decoder(m, stream);
        call(m, FN_STR_DECODE, &[stream, 0]);
    }
    if step <= 1 {
        let step = m.r_u8(stream.wrapping_add(ST_STEP));
        m.w_u8(stream.wrapping_add(ST_STEP), step.wrapping_add(1));
        send_first_block(m, stream, ch);
    }
    if step <= 2 {
        if !dma_done(m, stream) {
            return;
        }
        let step = m.r_u8(stream.wrapping_add(ST_STEP));
        m.w_u8(stream.wrapping_add(ST_STEP), step.wrapping_add(1));
    }
    start_playing(m, stream, ch);
}

// ---- Cms_BgmCommand ----

/// `Cms_BgmCommand__FP14CMS_BGM_STREAM` at `0x27dc20` (1192 bytes), decomp `cms_ee/27dc20_Cms_BgmCommand.cpp`.
///
/// Runs the stream's queued commands. Returns -1 once a stop command was
/// taken, else 0.
pub fn Cms_BgmCommand_27dc20(g: &mut dyn Guest, p0: u32) -> i32 {
    let r = run_27dc20(g, &[sx(p0)], &[]);
    r.0 as i32
}

pub(super) fn run_27dc20(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let ret = bgm_command(m, arg32(int, 0));
    (ret as i64 as u64, Ps2F32::ZERO)
}

/// A volume in 0..1 as the IOP's 16-bit volume for the stream's rate.
fn iop_volume(m: &mut Mem<'_>, stream: u32, volume: Ps2F32) -> u16 {
    let rate = m.r_u32(stream.wrapping_add(ST_RATE));
    (volume * rt::f32_from_u32(rate >> 11)).to_i32() as u16
}

fn bgm_command(m: &mut Mem<'_>, stream: u32) -> i32 {
    loop {
        m.step();
        let cmd = bgm_get_command(m, stream);
        match cmd {
            0 => return 0,
            2 => {
                let flag = m.r_u8(stream.wrapping_add(ST_FLAG));
                m.w_u8(stream.wrapping_add(ST_FLAG), flag | FLAG_PLAY);
            }
            3 => {
                let flag = m.r_u8(stream.wrapping_add(ST_FLAG));
                m.w_u8(stream.wrapping_add(ST_FLAG), flag | FLAG_STOP);
                return -1;
            }
            4 => {
                let mode = m.r_u16(stream.wrapping_add(ST_MODE));
                let add = m.r_u16(stream.wrapping_add(ST_CMD_MODE));
                m.w_u16(stream.wrapping_add(ST_MODE), mode | add);
                m.w_u16(stream.wrapping_add(ST_CMD_MODE), 0);
            }
            5 => {
                let pitch = m.r_u16(stream.wrapping_add(ST_CMD_PITCH));
                m.w_u16(stream.wrapping_add(ST_PITCH), pitch);
            }
            6 | 7 => {
                let data = pul_send_data(m);
                let ch = m.r_u8(stream.wrapping_add(ST_CH));
                m.w_u8(data.wrapping_add(SD_CH), ch);
                m.w_u8(data.wrapping_add(SD_CMD), IOP_PAUSE);
                m.w_u16(data.wrapping_add(SD_PARAM), u16::from(cmd == 6));
                call_rpc_iop_server(m, data);
                push_send_data(m, data);
            }
            8 => {
                let right = m.r_f32(stream.wrapping_add(ST_CMD_VOL_R));
                let left = m.r_f32(stream.wrapping_add(ST_CMD_VOL_L));
                let fade = m.r_u16(stream.wrapping_add(ST_CMD_FADE));
                let data = pul_send_data(m);
                let ch = m.r_u8(stream.wrapping_add(ST_CH));
                m.w_u8(data.wrapping_add(SD_CH), ch);
                m.w_u8(data.wrapping_add(SD_CMD), IOP_VOLUME);
                m.w_u32(data.wrapping_add(SD_ARG0), u32::from(fade));
                // A left volume of zero would mean "keep" to the IOP.
                let left = match iop_volume(m, stream, left) {
                    0 => 1,
                    v => v,
                };
                m.w_u32(data.wrapping_add(SD_ARG1), u32::from(left));
                let right = iop_volume(m, stream, right);
                m.w_u32(data.wrapping_add(SD_ARG2), u32::from(right));
                m.w_u16(data.wrapping_add(SD_PARAM), 0);
                call_rpc_iop_server(m, data);
                push_send_data(m, data);
            }
            _ => {}
        }
    }
}

// ---- CmsStrLoadQueMain ----

/// `CmsStrLoadQueMain__Fv` at `0x27f710` (1636 bytes), decomp `cms_ee/27f710_CmsStrLoadQueMain.cpp`.
///
/// Advances the head request of each of the four load queues: find the
/// file, read its sectors, wait for the drive, hand the request slots back.
/// Returns the last drive or file result.
pub fn CmsStrLoadQueMain_27f710(g: &mut dyn Guest) -> i32 {
    let r = run_27f710(g, &[], &[]);
    r.0 as i32
}

pub(super) fn run_27f710(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let ret = str_load_que_main(m);
    (ret, Ps2F32::ZERO)
}

/// Whether the load request was told to stop.
fn req_stopped(m: &mut Mem<'_>, handle: u32) -> bool {
    m.r_u8(handle.wrapping_add(LH_REQ)) & REQ_STOP != 0
}

/// The handle's current (last) request slot.
fn current_req(m: &mut Mem<'_>, handle: u32) -> u32 {
    let num = u32::from(m.r_u8(handle.wrapping_add(LH_REQ_NUM)));
    let idx = u32::from(m.r_u16(handle.wrapping_add(num << 1).wrapping_add(LH_REQ_IDX - 2)));
    LOAD_REQS + idx * LOAD_REQ_SIZE
}

/// Gives the handle's last request slot back to the free list.
fn free_last_req(m: &mut Mem<'_>, handle: u32) {
    let num = m.r_u8(handle.wrapping_add(LH_REQ_NUM)).wrapping_sub(1);
    m.w_u8(handle.wrapping_add(LH_REQ_NUM), num);
    let idx = m.r_u16(
        handle
            .wrapping_add(u32::from(num) << 1)
            .wrapping_add(LH_REQ_IDX),
    );
    let cnt = m.r_u32(FREE_REQ_CNT);
    m.w_u8(FREE_REQS.wrapping_add(cnt), idx as u8);
    let cnt = m.r_u32(FREE_REQ_CNT);
    m.w_u32(FREE_REQ_CNT, cnt.wrapping_add(1));
}

/// Marks the queue level as no longer reading.
fn clear_busy(m: &mut Mem<'_>, level: u32) {
    let busy = m.r_u16(LOAD_BUSY);
    m.w_u16(LOAD_BUSY, busy & !(1u16 << level));
}

/// Moves the queue's read position on.
fn advance_que(m: &mut Mem<'_>, ctrl: u32) {
    let read = m.r_u8(ctrl + LQ_READ).wrapping_add(1);
    m.w_u8(ctrl + LQ_READ, read);
    if read >= LOAD_QUE_SLOTS {
        m.w_u8(ctrl + LQ_READ, 0);
    }
}

fn is_disc(media: u8) -> bool {
    media == 0 || media == 1
}

fn bump_stat(m: &mut Mem<'_>, ctrl: u32, by: i8) {
    let stat = m.r_u8(ctrl + LQ_STAT);
    m.w_u8(ctrl + LQ_STAT, stat.wrapping_add_signed(by));
}

/// One step of a queue's head request. `ret` is the function's result so
/// far (callee results stay 64 bits wide, as in the original's register).
/// Returns whether the request was stopped and must be dropped.
fn load_que_step(m: &mut Mem<'_>, level: u32, ctrl: u32, handle: u32, ret: &mut u64) -> bool {
    // A failed open on the host drops the request too, but only after the
    // step has run on as far as it gets.
    let mut open_failed = false;
    let stopped = load_que_states(m, level, ctrl, handle, ret, &mut open_failed);
    stopped || open_failed
}

fn load_que_states(
    m: &mut Mem<'_>,
    level: u32,
    ctrl: u32,
    handle: u32,
    ret: &mut u64,
    open_failed: &mut bool,
) -> bool {
    let mut stat = m.r_u8(ctrl + LQ_STAT);
    if stat > 4 {
        return false;
    }
    if stat == 0 {
        let num = m.r_u8(ctrl + LQ_NUM);
        if num == 0 {
            return false;
        }
        if req_stopped(m, handle) {
            return true;
        }
        if m.r_u16(LOAD_BUSY) != 0 {
            return false;
        }
        m.w_u8(ctrl + LQ_STAT, 1);
        let num = m.r_u8(ctrl + LQ_NUM);
        m.w_u8(ctrl + LQ_NUM, num.wrapping_sub(1));
        stat = 1;
    }
    if stat == 1 {
        // Find the file.
        if req_stopped(m, handle) {
            return true;
        }
        if m.r_u8(handle.wrapping_add(LH_REQ)) == 0 {
            return false;
        }
        m.w_u16(LOAD_BUSY, 1u16 << level);
        let req = current_req(m, handle);
        if m.r_i32(handle.wrapping_add(LH_LSN)) < 0 && is_disc(m.r_u8(MEDIA)) {
            let found = call(
                m,
                FN_CD_SEARCH_FILE,
                &[handle.wrapping_add(LH_FILE), handle.wrapping_add(LH_NAME)],
            );
            if found == 0 {
                return false;
            }
            if m.r_u32(req + LR_SIZE) == 0 {
                let bytes = m.r_u32(handle.wrapping_add(LH_FILE_SIZE));
                m.w_u32(req + LR_SIZE, bytes.wrapping_add(2047) >> 11);
            }
            let lsn = m.r_u32(handle.wrapping_add(LH_FILE));
            m.w_u32(handle.wrapping_add(LH_LSN), lsn);
        }
        bump_stat(m, ctrl, 1);
        stat = 2;
    }
    if stat == 2 {
        // Start the read.
        if req_stopped(m, handle) {
            return true;
        }
        let req = current_req(m, handle);
        let media = m.r_u8(MEDIA);
        if is_disc(media) {
            let lsn = m.r_u32(handle.wrapping_add(LH_LSN));
            let sect = m.r_u32(req + LR_SECT);
            let size = m.r_u32(req + LR_SIZE);
            let adr = m.r_u32(req + LR_ADR);
            *ret = call(
                m,
                FN_CD_READ,
                &[
                    lsn.wrapping_add(sect),
                    size,
                    adr,
                    handle.wrapping_add(LH_MODE),
                ],
            );
            if *ret == 0 {
                *ret = call(m, FN_CD_GET_ERROR, &[]);
                return false;
            }
        } else if media == 2 {
            // The image file on the host. Every step is retried for ever.
            loop {
                m.step();
                let bank = u32::from(m.r_u8(handle.wrapping_add(LH_BANK)));
                let fd = call(m, FN_OPEN, &[CMS_EE + (bank << 6) + EE_IMAGE_PATH, 1]);
                m.w_u32(handle.wrapping_add(LH_FD), fd as u32);
                if !negative(fd) {
                    break;
                }
            }
            loop {
                m.step();
                let lsn = m.r_u32(handle.wrapping_add(LH_LSN));
                let sect = m.r_u32(req + LR_SECT);
                let fd = m.r_u32(handle.wrapping_add(LH_FD));
                let pos = call(m, FN_LSEEK, &[fd, lsn.wrapping_add(sect) << 11, 0]);
                if !negative(pos) {
                    break;
                }
            }
            let len = m.r_u32(req + LR_SIZE) << 11;
            loop {
                m.step();
                let fd = m.r_u32(handle.wrapping_add(LH_FD));
                let adr = m.r_u32(req + LR_ADR);
                *ret = call(m, FN_READ, &[fd, adr, len]);
                if !negative(*ret) {
                    break;
                }
            }
        } else {
            // A file of its own on the host.
            loop {
                let mut retry = 0;
                while retry < 5 {
                    m.step();
                    let fd = call(m, FN_OPEN, &[handle.wrapping_add(LH_NAME), 1]);
                    m.w_u32(handle.wrapping_add(LH_FD), fd as u32);
                    if negative(fd) {
                        *open_failed = true;
                    } else if *ret != 0x10004 {
                        break;
                    }
                    retry += 1;
                }
                if retry != 5 {
                    break;
                }
            }
            if m.r_u32(req + LR_SIZE) == 0 {
                let fd = m.r_u32(handle.wrapping_add(LH_FD));
                let bytes = call32(m, FN_LSEEK, &[fd, 0, 2]) as i32;
                let fd = m.r_u32(handle.wrapping_add(LH_FD));
                *ret = call(m, FN_LSEEK, &[fd, 0, 0]);
                if negative(*ret) {
                    call(m, FN_PRINTF, &[FMT_SEEK_ERROR, *ret as u32]);
                    return false;
                }
                m.w_i32(req + LR_SIZE, bytes.wrapping_add(2047) / 2048);
            }
            let len = m.r_u32(req + LR_SIZE) << 11;
            let sect = m.r_u32(req + LR_SECT);
            let fd = m.r_u32(handle.wrapping_add(LH_FD));
            *ret = call(m, FN_LSEEK, &[fd, sect << 11, 0]);
            if negative(*ret) {
                call(m, FN_PRINTF, &[FMT_SEEK_ERROR, *ret as u32]);
                return false;
            }
            let adr = m.r_u32(req + LR_ADR);
            let fd = m.r_u32(handle.wrapping_add(LH_FD));
            *ret = call(m, FN_READ, &[fd, adr, len]);
            if sx(len) != *ret && negative(*ret) {
                call(m, FN_PRINTF, &[FMT_READ_ERROR, *ret as u32]);
                return false;
            }
        }
        bump_stat(m, ctrl, 1);
        stat = 3;
    }
    if stat == 3 {
        return load_que_wait(m, level, ctrl, handle, ret);
    }
    advance_que(m, ctrl);
    m.w_u8(ctrl + LQ_STAT, 0);
    false
}

/// Queue state 3: wait for the read, then free the request slot. When that
/// was the handle's last slot the request is done and the queue moves on.
fn load_que_wait(m: &mut Mem<'_>, level: u32, ctrl: u32, handle: u32, ret: &mut u64) -> bool {
    if is_disc(m.r_u8(MEDIA)) {
        if call(m, FN_CD_SYNC, &[1]) != 0 {
            return false;
        }
        *ret = call(m, FN_CD_GET_ERROR, &[]);
        if *ret != 0 {
            // Read the sectors again.
            bump_stat(m, ctrl, -1);
            return false;
        }
    } else {
        let fd = m.r_u32(handle.wrapping_add(LH_FD));
        if (fd as i32) >= 0 {
            call(m, FN_CLOSE, &[fd]);
        }
    }
    if req_stopped(m, handle) {
        return true;
    }
    free_last_req(m, handle);
    if m.r_u8(handle.wrapping_add(LH_REQ_NUM)) != 0 {
        bump_stat(m, ctrl, -1);
        return false;
    }
    bump_stat(m, ctrl, 1);
    m.w_i8(handle.wrapping_add(LH_REQ), REQ_DONE);
    clear_busy(m, level);
    advance_que(m, ctrl);
    m.w_u8(ctrl + LQ_STAT, 0);
    false
}

fn str_load_que_main(m: &mut Mem<'_>) -> u64 {
    let mut ret: u64 = 0;
    for level in 0..LOAD_QUE_LEVELS {
        let ctrl = LOAD_QUE + level * LOAD_QUE_SIZE;
        let read = m.r_u8(ctrl + LQ_READ);
        if read == m.r_u8(ctrl + LQ_WRITE) {
            continue;
        }
        let handle = m.r_u32(ctrl + LQ_HANDLE + (u32::from(read) << 2));
        if !load_que_step(m, level, ctrl, handle, &mut ret) {
            continue;
        }
        // The request was stopped: free its slots and the handle.
        while m.r_u8(handle.wrapping_add(LH_REQ_NUM)) != 0 {
            m.step();
            free_last_req(m, handle);
        }
        clear_busy(m, level);
        m.w_u8(ctrl + LQ_STAT, 0);
        m.w_i8(handle.wrapping_add(LH_REQ), -1);
        advance_que(m, ctrl);
        let cnt = m.r_u32(FREE_HANDLE_CNT);
        m.w_u32(FREE_HANDLES.wrapping_add(cnt << 2), handle);
        let cnt = m.r_u32(FREE_HANDLE_CNT);
        m.w_u32(FREE_HANDLE_CNT, cnt.wrapping_add(1));
    }
    ret
}

// ---- Cms_DvdMain ----

/// `Cms_DvdMain__Fv` at `0x27fd80` (4728 bytes), decomp `cms_ee/27fd80_Cms_DvdMain.cpp`.
///
/// The per-frame streaming driver: the two file load streams, the movie
/// stream, the six BGM streams, then the load queues.
pub fn Cms_DvdMain_27fd80(g: &mut dyn Guest) {
    let r = run_27fd80(g, &[], &[]);
    let _ = r;
}

pub(super) fn run_27fd80(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    dvd_main(m);
    (0, Ps2F32::ZERO)
}

/// The size in sectors of a file on the host.
fn host_file_sectors(m: &mut Mem<'_>, name: u32) -> i32 {
    let fd = call32(m, FN_OPEN, &[name, 1]);
    let bytes = call32(m, FN_LSEEK, &[fd, 0, 2]) as i32;
    call(m, FN_CLOSE, &[fd]);
    bytes.wrapping_add(2047) / 2048
}

/// The size in sectors of file `file_no` in the stream's image bank.
fn toc_sectors(m: &mut Mem<'_>, stream: u32, file_no: u32) -> u32 {
    let bank = u32::from(m.r_u8(stream.wrapping_add(ST_BANK)));
    let toc = m.r_u32(TOC_TBL + (bank << 2));
    m.r_u32((file_no << 3).wrapping_add(toc).wrapping_add(4))
}

fn dvd_main(m: &mut Mem<'_>) {
    // The original uses its loop counter for the sector count of a load
    // step as well, so a stream that queues a read also ends (or, with a
    // negative count, derails) this loop. Kept as it is.
    let mut cnt: i32 = 0;
    while cnt < 2 {
        m.step();
        let load = LOAD_STREAMS.wrapping_add((cnt as u32).wrapping_mul(LOAD_STREAM_SIZE));
        load_stream(m, load, &mut cnt);
        cnt = cnt.wrapping_add(1);
    }
    call(m, FN_MOVIE_STREAM, &[MOVIE_STREAM]);
    for ch in 0..BGM_STREAM_NUM {
        let stream = BGM_STREAMS + ch * BGM_STREAM_SIZE;
        if m.r_u8(stream + ST_KIND) == KIND_ON_MEMORY {
            call(m, FN_ON_MEMORY_STREAM, &[stream]);
        } else {
            dvd_stream(m, stream, ch);
        }
    }
    call(m, FN_STR_LOAD_QUE_MAIN, &[]);
    m.w_u8(DVD_MAIN_FLAG, 0);
}

/// One frame of a file load stream: size the file, then queue it in reads
/// of at most 512 sectors.
fn load_stream(m: &mut Mem<'_>, load: u32, cnt: &mut i32) {
    let mut state = m.r_u8(load.wrapping_add(ST_STATE));
    if state == 1 {
        m.w_u8(load.wrapping_add(ST_STATE), 2);
        m.w_u16(load.wrapping_add(ST_STATUS), 4);
        m.w_u32(load.wrapping_add(ST_LOAD_SECT), 0);
        let file_no = m.r_u32(load.wrapping_add(ST_FILE_NO));
        if (file_no as i32) < 0 {
            let sectors = host_file_sectors(m, load.wrapping_add(ST_NAME));
            m.w_i32(load.wrapping_add(ST_SIZE), sectors);
            if m.r_u32(load.wrapping_add(ST_SIZE)) == 0 {
                m.w_u8(load.wrapping_add(ST_STATE), 6);
                return;
            }
        } else {
            let sectors = toc_sectors(m, load, file_no);
            m.w_u32(load.wrapping_add(ST_SIZE), sectors);
        }
        state = 2;
    }
    if state == 2 {
        let file_no = m.r_u32(load.wrapping_add(ST_FILE_NO));
        if (file_no as i32) < 0 {
            call(
                m,
                FN_GET_LOAD_HANDLE,
                &[2, load, u32::MAX, load.wrapping_add(ST_NAME), 0],
            );
        } else {
            let bank = u32::from(m.r_u8(load.wrapping_add(ST_BANK)));
            call(m, FN_GET_LOAD_HANDLE, &[2, load, file_no, 0, bank]);
        }
        let done = m.r_u32(load.wrapping_add(ST_LOAD_SECT));
        *cnt = m.r_u32(load.wrapping_add(ST_SIZE)).wrapping_sub(done) as i32;
        if *cnt >= 640 {
            *cnt = 512;
        }
        let buf = m.r_u32(load.wrapping_add(ST_BUF));
        let req = m.r_u32(load.wrapping_add(ST_REQ));
        let set = call(
            m,
            FN_STR_SET_LOAD_REQ_DATA,
            &[
                req,
                buf.wrapping_add(done << 11),
                done,
                *cnt as u32 & 0xffff,
            ],
        );
        if set != 0 {
            let req = m.r_u32(load.wrapping_add(ST_REQ));
            m.w_u8(req.wrapping_add(LH_REQ), 1);
        }
        m.w_u8(load.wrapping_add(ST_STATE), 4);
        let done = m.r_u32(load.wrapping_add(ST_LOAD_SECT));
        m.w_u32(
            load.wrapping_add(ST_LOAD_SECT),
            done.wrapping_add(*cnt as u32),
        );
        state = 4;
    }
    if state == 4 {
        let req = m.r_u32(load.wrapping_add(ST_REQ));
        if req_status(m, req) != 0 {
            return;
        }
        release_load_handle(m, load, req);
        if m.r_u32(load.wrapping_add(ST_LOAD_SECT)) < m.r_u32(load.wrapping_add(ST_SIZE)) {
            m.w_u8(load.wrapping_add(ST_STATE), 2);
            m.w_u8(load.wrapping_add(ST_STEP), 0);
        } else {
            m.w_u16(load.wrapping_add(ST_STATUS), 0);
            m.w_u8(load.wrapping_add(ST_STATE), 0);
            m.w_u8(load.wrapping_add(ST_STEP), 0);
        }
    } else if state == 6 {
        m.w_u16(load.wrapping_add(ST_STATUS), 0);
        m.w_u8(load.wrapping_add(ST_STATE), 0);
        m.w_u8(load.wrapping_add(ST_STEP), 0);
    }
}

/// Queues the read of up to `sectors` more sectors of the stream; notes
/// how many bytes are on their way. `after_read` is whether the count
/// comes from the read (the playing state) or from the search.
fn read_ahead(m: &mut Mem<'_>, stream: u32, sectors: u32, after_read: bool) {
    let mut found = call(m, FN_SEARCH_SECT, &[stream, sectors]);
    if found != 0 {
        let read = call(m, FN_READ_SECT, &[stream, found as u32]);
        if after_read {
            found = read;
        }
    }
    m.w_u32(stream.wrapping_add(ST_READING), (found as u32) << 11);
}

/// The bytes that were on their way have arrived.
fn read_arrived(m: &mut Mem<'_>, stream: u32) {
    let reading = m.r_u32(stream.wrapping_add(ST_READING));
    let total = m.r_u32(stream.wrapping_add(ST_READ_TOTAL));
    m.w_u32(
        stream.wrapping_add(ST_READ_TOTAL),
        total.wrapping_add(reading),
    );
    m.w_u32(stream.wrapping_add(ST_READING), 0);
}

/// One frame of a BGM stream read from the disc.
fn dvd_stream(m: &mut Mem<'_>, stream: u32, ch: u32) {
    let state = m.r_u8(stream.wrapping_add(ST_STATE));
    let iop_req = IOP_REQ + ch * 12;
    match state {
        0 | 2 | 3 => {
            if state == 0 {
                if !take_start_command(m, stream) {
                    return;
                }
                let file_no = m.r_u32(stream.wrapping_add(ST_CMD_FILE_NO));
                m.w_u32(stream.wrapping_add(ST_FILE_NO), file_no);
                m.w_u8(stream.wrapping_add(ST_STATE), 2);
                m.w_u8(stream.wrapping_add(ST_STEP), 0);
            }
            if state != 3 {
                m.w_u8(stream.wrapping_add(ST_PLAYING), 1);
                m.w_u8(stream.wrapping_add(ST_STATE), 3);
                m.w_u16(stream.wrapping_add(ST_STATUS), 1);
                m.w_u16(stream.wrapping_add(ST_MODE), 0);
                m.w_u16(stream.wrapping_add(ST_BLOCK_ALIGN), 0);
                m.w_u16(stream.wrapping_add(ST_PITCH), 0);
                m.w_u16(stream.wrapping_add(ST_PITCH_SENT), 0);
                m.w_u32(stream.wrapping_add(ST_READ_TOTAL), 0);
            }
            dvd_stream_start(m, stream, ch);
        }
        4 => {
            if negative(call(m, FN_BGM_COMMAND, &[stream])) {
                return;
            }
            if pitch_changed(m, stream) {
                let pitch = m.r_u16(stream.wrapping_add(ST_PITCH));
                m.w_u16(stream.wrapping_add(ST_PITCH_SENT), pitch);
                let data = pul_send_data(m);
                send_pitch(m, stream, data);
            }
            if m.r_u32(iop_req) == IOP_REQ_STOPPED {
                stop_stream(m, stream, ch);
                return;
            }
            if !decode_block(m, stream) {
                return;
            }
            if m.r_u8(stream.wrapping_add(ST_STEP)) == 2
                && m.r_i32(iop_req + IOP_REQ_SIZE) > 0
                && m.r_u32(stream.wrapping_add(ST_DMA_ADDR)) != m.r_u32(iop_req + IOP_REQ_ADDR)
            {
                send_block(m, stream, ch, iop_req);
            }
            if m.r_u8(stream.wrapping_add(ST_STEP)) == 0 && dma_done(m, stream) {
                next_block(m, stream);
                let size = m.r_u32(stream.wrapping_add(ST_DMA_SIZE));
                send_command(m, ch as u8, IOP_BLOCK_SENT, Some(size));
            }
            let read_state = m.r_i8(stream.wrapping_add(ST_READ_STATE));
            if read_state > 0 {
                // The decoder wants more data.
                m.w_i8(stream.wrapping_add(ST_READ_STATE), -1);
                let size = m.r_u32(stream.wrapping_add(ST_SIZE));
                let sect = m.r_u32(stream.wrapping_add(ST_READ_SECT));
                read_ahead(m, stream, (size >> 11).wrapping_sub(sect), true);
            } else if read_state < 0 {
                let req = m.r_u32(stream.wrapping_add(ST_REQ));
                if req_status(m, req) == 0 {
                    read_arrived(m, stream);
                    let req = m.r_u32(stream.wrapping_add(ST_REQ));
                    release_load_handle(m, stream, req);
                    m.w_u8(stream.wrapping_add(ST_READ_STATE), 0);
                    let ptr = m.r_u32(stream.wrapping_add(ST_READ_PTR));
                    m.w_u32(stream.wrapping_add(ST_READ_END), ptr);
                }
            } else if m.r_u8(stream.wrapping_add(ST_FLAG)) & FLAG_STOP != 0 {
                m.w_u8(stream.wrapping_add(ST_STATE), 7);
                m.w_u8(stream.wrapping_add(ST_STEP), 0);
            }
        }
        7 => stopping(m, stream, ch),
        9 => {
            if m.r_u32(iop_req) == IOP_REQ_STOPPED {
                stop_stream(m, stream, ch);
            }
        }
        _ => {}
    }
}

/// State 3 of a disc stream: read the head of the file, take the header,
/// decode and send the first block, wait for the play command.
fn dvd_stream_start(m: &mut Mem<'_>, stream: u32, ch: u32) {
    let step = m.r_u8(stream.wrapping_add(ST_STEP));
    match step {
        0 => {
            m.w_u8(stream.wrapping_add(ST_STEP), 1);
            let buf = m.r_u32(stream.wrapping_add(ST_BUF));
            m.w_u32(stream.wrapping_add(ST_READ_PTR), buf);
            m.w_u8(stream.wrapping_add(ST_PCM_SIDE), 0);
            m.w_u32(stream.wrapping_add(ST_D4), 0x80);
            m.w_u32(stream.wrapping_add(ST_PCM_FILL), 0);
            m.w_u8(stream.wrapping_add(ST_READ_STATE), 0);
            let buf = m.r_u32(stream.wrapping_add(ST_BUF));
            m.w_u32(stream.wrapping_add(ST_READ_PTR), buf);
            reset_decoder(m, stream);
            let file_no = m.r_u32(stream.wrapping_add(ST_FILE_NO));
            let sectors = if (file_no as i32) < 0 {
                let sectors = host_file_sectors(m, stream.wrapping_add(ST_NAME));
                if sectors == 0 {
                    set_idle(m, stream);
                    return;
                }
                sectors as u32
            } else {
                toc_sectors(m, stream, file_no)
            };
            let room = m.r_u32(stream.wrapping_add(ST_SIZE)) >> 11;
            read_ahead(m, stream, sectors.min(room), false);
        }
        1 => {
            let req = m.r_u32(stream.wrapping_add(ST_REQ));
            let status = req_status(m, req);
            if status < 0 {
                release_load_handle(m, stream, req);
                m.w_u8(stream.wrapping_add(ST_STATE), 7);
                m.w_u8(stream.wrapping_add(ST_STEP), 0);
                return;
            }
            if status != 0 {
                return;
            }
            release_load_handle(m, stream, req);
            let step = m.r_u8(stream.wrapping_add(ST_STEP));
            m.w_u8(stream.wrapping_add(ST_STEP), step.wrapping_add(1));
            read_arrived(m, stream);
            let header = m.r_u32(stream.wrapping_add(ST_BUF));
            read_header(m, stream, header);
            let stereo = m.r_u16(stream.wrapping_add(ST_MODE)) & MODE_STEREO != 0;
            m.w_u16(
                stream.wrapping_add(ST_BLOCK_ALIGN),
                if stereo { 4 } else { 2 },
            );
            if negative(call(m, FN_BGM_COMMAND, &[stream])) {
                return;
            }
            default_loop_start(m, stream);
            if m.r_u32(stream.wrapping_add(ST_LOOP_END)) == u32::MAX {
                let mode = m.r_u16(stream.wrapping_add(ST_MODE));
                m.w_u16(stream.wrapping_add(ST_MODE), mode & MODE_NO_LOOP_OFF);
                let samples = m.r_u32(stream.wrapping_add(ST_SAMPLES));
                m.w_u32(stream.wrapping_add(ST_LOOP_END), samples & !1);
            }
            let total = m.r_u32(header.wrapping_add(HD_SAMPLES));
            m.w_u32(stream.wrapping_add(ST_TOTAL), total);
        }
        2 => {
            if m.r_u8(stream.wrapping_add(ST_FLAG)) & FLAG_STOP != 0 {
                m.w_u8(stream.wrapping_add(ST_STATE), 7);
                m.w_u8(stream.wrapping_add(ST_STEP), 0);
                return;
            }
            let ptr = m.r_u32(stream.wrapping_add(ST_READ_PTR));
            m.w_u32(stream.wrapping_add(ST_READ_END), ptr);
            let step = m.r_u8(stream.wrapping_add(ST_STEP));
            m.w_u8(stream.wrapping_add(ST_STEP), step.wrapping_add(1));
            call(m, FN_STR_DECODE, &[stream, 0]);
        }
        3..=5 => {
            if step == 3 {
                m.w_u8(stream.wrapping_add(ST_STEP), 4);
                send_first_block(m, stream, ch);
            }
            if step <= 4 {
                if !dma_done(m, stream) {
                    return;
                }
                let step = m.r_u8(stream.wrapping_add(ST_STEP));
                m.w_u8(stream.wrapping_add(ST_STEP), step.wrapping_add(1));
            }
            start_playing(m, stream, ch);
        }
        _ => {}
    }
}

// ---- classCMS_EE::Cms_ImageRegist ----

/// `Cms_ImageRegist__11classCMS_EEFUcPcPUiPPc` at `0x2815b0` (384 bytes), decomp `cms_ee/2815b0_Cms_ImageRegist.cpp`.
///
/// Registers the image file of a bank: its tables, and its path for the
/// medium in use (looked up on the disc when that is the medium).
pub fn Cms_ImageRegist_2815b0(g: &mut dyn Guest, p0: u32, p1: u8, p2: u32, p3: u32, p4: u32) {
    let r = run_2815b0(g, &[sx(p0), p1 as u64, sx(p2), sx(p3), sx(p4)], &[]);
    let _ = r;
}

pub(super) fn run_2815b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    image_regist(
        m,
        arg32(int, 0),
        arg32(int, 1) as u8,
        arg32(int, 2),
        arg32(int, 3),
        arg32(int, 4),
    );
    (0, Ps2F32::ZERO)
}

fn image_regist(
    m: &mut Mem<'_>,
    this: u32,
    bank: u8,
    image_path: u32,
    info_tbl: u32,
    file_path: u32,
) {
    let bank = u32::from(bank);
    let media = m.r_u8(MEDIA);
    let slot = (bank << 2).wrapping_add(this);
    m.w_u32(slot.wrapping_add(EE_INFO_TBL), info_tbl);
    m.w_u32(slot.wrapping_add(EE_FILE_PATH), file_path);
    let bank_path = this.wrapping_add(bank << 6).wrapping_add(EE_IMAGE_PATH);
    match media {
        0 | 1 => {
            call(m, FN_STRCPY, &[PATH_BUF, image_path]);
            call(m, FN_STRCAT, &[PATH_BUF, STR_VERSION]);
            call(m, FN_STRCPY, &[bank_path, PATH_BUF]);
            let file = this.wrapping_add(bank * EE_IMAGE_FILE_SIZE);
            // Until the disc gives the file.
            while call(m, FN_CD_SEARCH_FILE, &[file, PATH_BUF]) == 0 {
                m.step();
            }
        }
        2 => {
            call(m, FN_STRCPY, &[PATH_BUF, STR_HOST]);
            call(m, FN_STRCAT, &[PATH_BUF, image_path]);
            call(m, FN_STRCPY, &[bank_path, PATH_BUF]);
        }
        3 => {
            call(m, FN_STRCPY, &[PATH_BUF, STR_HOST]);
            call(m, FN_STRCAT, &[PATH_BUF, image_path]);
            call(m, FN_STRCAT, &[PATH_BUF, STR_BACKSLASH]);
            call(m, FN_STRCPY, &[bank_path, PATH_BUF]);
        }
        _ => {}
    }
}

// ---- Cms_SysReset ----

/// `Cms_SysReset__Fiiii` at `0x281730` (308 bytes), decomp `cms_ee/281730_Cms_SysReset.cpp`.
///
/// Sends the reset command with its three arguments to the IOP server.
pub fn Cms_SysReset_281730(g: &mut dyn Guest, p0: i32, p1: i32, p2: i32, p3: i32) {
    let r = run_281730(
        g,
        &[
            p0 as i64 as u64,
            p1 as i64 as u64,
            p2 as i64 as u64,
            p3 as i64 as u64,
        ],
        &[],
    );
    let _ = r;
}

pub(super) fn run_281730(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    sys_reset(
        m,
        arg32(int, 0),
        arg32(int, 1),
        arg32(int, 2),
        arg32(int, 3),
    );
    (0, Ps2F32::ZERO)
}

fn sys_reset(m: &mut Mem<'_>, mode: u32, arg0: u32, arg1: u32, arg2: u32) {
    let data = pul_send_data(m);
    m.w_u8(data.wrapping_add(SD_CH), 0);
    m.w_u8(data.wrapping_add(SD_CMD), IOP_RESET);
    m.w_u32(data.wrapping_add(SD_ARG0), mode);
    m.w_u16(data.wrapping_add(SD_PARAM), arg0 as u16);
    m.w_u32(data.wrapping_add(SD_ARG1), arg1);
    m.w_u32(data.wrapping_add(SD_ARG2), arg2);
    call_rpc_iop_server(m, data);
    push_send_data(m, data);
}
