//! GPU time of a drawn frame for the performance overlay, from timestamp
//! queries: one written just before the render thread starts a frame
//! (`Renderer::execute`) and one after its display read-out
//! (`Renderer::present`). Both go in on the same queue as the renderer's own
//! work, so the span is how long the GPU took over the frame. When the GPU
//! is the bottleneck that is its busy time; when the CPU is, the span also
//! holds the gaps the GPU spent waiting for work (an upper bound).
//!
//! Needs `Features::TIMESTAMP_QUERY`; without it [`GpuTimer::new`] gives
//! `None` and the overlay shows the render thread's time alone. Results come
//! back a frame or two late through buffer mapping, never by waiting.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Frames that can be in flight at once; a frame that finds every slot
/// busy is not timed.
const SLOTS: u32 = 8;
/// Each slot's place in the resolve buffer (resolves must start on
/// `QUERY_RESOLVE_BUFFER_ALIGNMENT`).
const STRIDE: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;

struct Slot {
    readback: wgpu::Buffer,
    busy: Arc<AtomicBool>,
}

pub struct GpuTimer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    slots: Vec<Slot>,
    next: u32,
    /// Nanoseconds per timestamp tick.
    period: f32,
    done: Arc<Mutex<Vec<Duration>>>,
}

impl GpuTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<GpuTimer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("gpu timer"),
            ty: wgpu::QueryType::Timestamp,
            count: SLOTS * 2,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu timer resolve"),
            size: u64::from(SLOTS) * STRIDE,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let slots = (0..SLOTS)
            .map(|_| Slot {
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gpu timer readback"),
                    size: 16,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                busy: Arc::new(AtomicBool::new(false)),
            })
            .collect();
        Some(GpuTimer {
            device: device.clone(),
            queue: queue.clone(),
            set,
            resolve,
            slots,
            next: 0,
            period: queue.get_timestamp_period(),
            done: Arc::new(Mutex::new(Vec::new())),
        })
    }

    /// Writes the start timestamp; gives the slot to pass to [`end`].
    pub fn begin(&mut self) -> Option<u32> {
        let i = self.next;
        if self.slots[i as usize].busy.swap(true, Ordering::AcqRel) {
            return None;
        }
        self.next = (self.next + 1) % SLOTS;
        self.stamp(2 * i, None);
        Some(i)
    }

    /// Writes the end timestamp and asks for the pair back.
    pub fn end(&mut self, slot: u32) {
        self.stamp(2 * slot + 1, Some(slot));
        let s = &self.slots[slot as usize];
        let buf = s.readback.clone();
        let busy = Arc::clone(&s.busy);
        let done = Arc::clone(&self.done);
        let period = self.period;
        s.readback.map_async(wgpu::MapMode::Read, .., move |r| {
            if r.is_ok() {
                let t = match buf.slice(..).get_mapped_range() {
                    Ok(data) => {
                        let a = u64::from_le_bytes(data[0..8].try_into().unwrap_or_default());
                        let b = u64::from_le_bytes(data[8..16].try_into().unwrap_or_default());
                        b.saturating_sub(a)
                    }
                    Err(_) => 0,
                };
                buf.unmap();
                let ns = t as f64 * f64::from(period);
                // A pair from a reset or a lost device can be nonsense.
                if ns > 0.0 && ns < 1e9 {
                    done.lock().unwrap_or_else(|e| e.into_inner()).push(Duration::from_nanos(ns as u64));
                }
            }
            busy.store(false, Ordering::Release);
        });
        let _ = self.device.poll(wgpu::PollType::Poll);
    }

    /// Timings that came back since the last call.
    pub fn take(&self) -> Vec<Duration> {
        std::mem::take(&mut *self.done.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// An empty compute pass that writes timestamp `index`; with `resolve`,
    /// also copies the slot's pair to its readback buffer.
    fn stamp(&self, index: u32, resolve: Option<u32>) {
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("gpu timer") });
        {
            let _pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gpu timer"),
                timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                    query_set: &self.set,
                    beginning_of_pass_write_index: Some(index),
                    end_of_pass_write_index: None,
                }),
            });
        }
        if let Some(slot) = resolve {
            let off = u64::from(slot) * STRIDE;
            enc.resolve_query_set(&self.set, 2 * slot..2 * slot + 2, &self.resolve, off);
            enc.copy_buffer_to_buffer(&self.resolve, off, &self.slots[slot as usize].readback, 0, 16);
        }
        self.queue.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Times a few empty frames on whatever adapter the machine has (a
    /// software one in CI). Skipped when there is none or it has no
    /// timestamps.
    #[test]
    fn times_frames_without_waiting() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else { return };
        if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        }))
        .expect("device");
        let mut t = GpuTimer::new(&device, &queue).expect("timer");
        let mut got = Vec::new();
        for _ in 0..20 {
            if let Some(s) = t.begin() {
                t.end(s);
            }
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            got.extend(t.take());
        }
        assert!(!got.is_empty(), "no GPU timings came back");
    }
}
