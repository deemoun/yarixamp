//! Fixed stereo graph. The host supplies three clock-aligned buses and optional plug-in I/O.
//! Only the render thread touches filter state. Controls and monitor survive device restarts.
use super::{
    dsp::Processor,
    mixer::*,
    stream::{Radio, yarixamp_radio_prepare, yarixamp_radio_reset},
};
use std::{
    ffi::c_void,
    slice,
    sync::atomic::{
        AtomicBool,
        Ordering::{Acquire, Release},
    },
};

pub(super) struct Monitor {
    enabled: AtomicBool,
    queue: Radio,
}
impl Monitor {
    pub(super) fn new() -> Self {
        let queue = Radio::new(48000, 16384);
        yarixamp_radio_prepare(&queue);
        Self {
            enabled: false.into(),
            queue,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_monitor(mix: &Mix, enable: bool) {
    let tap = &mix.monitor;
    tap.enabled.store(false, Release);
    yarixamp_radio_reset(&tap.queue);
    if enable {
        tap.queue.play();
        tap.enabled.store(true, Release)
    }
}

/// # Safety
/// The single UI reader supplies two disjoint writable planes of n frames.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_monitor_read(
    mix: &Mix,
    left: *mut f32,
    right: *mut f32,
    n: usize,
) -> bool {
    let q = &mix.monitor.queue;
    if n == 0
        || n > 16384
        || left.is_null()
        || right.is_null()
        || left == right
        || q.queued() < n as u64
    {
        return false;
    }
    unsafe {
        q.pull(
            slice::from_raw_parts_mut(left, n),
            slice::from_raw_parts_mut(right, n),
        )
    }
}

pub struct Graph {
    rate: f64,
    render: RenderMix,
    dsp: Processor,
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_graph_new(mix: &Mix, rate: f64) -> *mut Graph {
    let Some(dsp) = Processor::new(rate as u32, 2) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(Graph {
        rate,
        render: RenderMix::new(mix),
        dsp,
    }))
}
/// # Safety
/// Release only once, while rendering is stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_graph_free(graph: *mut Graph) {
    if !graph.is_null() {
        unsafe { drop(Box::from_raw(graph)) }
    }
}
type Plugin = unsafe extern "C" fn(*mut c_void, *mut c_void, u32);
/// # Safety
/// The render thread exclusively owns graph and three stereo buses of n frames.
/// The optional synchronous callback edits bus zero without retaining its buffers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_graph_render(
    graph: &mut Graph,
    mix: &Mix,
    buses: *const [*mut f32; 2],
    n: u32,
    reset: bool,
    plugin: Option<Plugin>,
    context: *mut c_void,
    output: *mut c_void,
) {
    if n == 0 || n > 65536 || buses.is_null() {
        return;
    }
    let frames = n as usize;
    let inputs = unsafe { slice::from_raw_parts(buses, 3) };
    if inputs.iter().flatten().any(|p| p.is_null()) {
        return;
    }
    let [left, right] = inputs[0];
    unsafe {
        yarixamp_sum(
            mix,
            &mut graph.render,
            inputs[0].as_ptr(),
            inputs[1].as_ptr().cast(),
            inputs[2].as_ptr().cast(),
            2,
            frames,
            graph.rate,
        )
    }
    if reset {
        graph.dsp.reset()
    }
    graph.dsp.update(&mix.player.controls);
    for (index, plane) in [left, right].into_iter().enumerate() {
        graph
            .dsp
            .process(index, unsafe { slice::from_raw_parts_mut(plane, frames) });
    }
    if let Some(process) = plugin {
        unsafe { process(context, output, n) }
    }
    if mix.monitor.enabled.load(Acquire) {
        unsafe {
            mix.monitor.queue.push(
                slice::from_raw_parts(left, frames),
                slice::from_raw_parts(right, frames),
            );
        }
    }
    let gain = yarixamp_volume(mix);
    unsafe {
        yarixamp_scale(gain, left, frames);
        yarixamp_scale(gain, right, frames)
    }
}

#[test]
fn monitor_after_plugin_before_master() {
    unsafe extern "C" fn plugin(_: *mut c_void, output: *mut c_void, _: u32) {
        unsafe { *output.cast::<f32>() *= 0.5 }
    }
    unsafe {
        let mix = Box::from_raw(yarixamp_mix_new());
        let mut graph = Box::from_raw(yarixamp_graph_new(&mix, 48000.));
        yarixamp_monitor(&mix, true);
        mix.player.set_preamp(-6.);
        yarixamp_master(&mix, 0.);
        let mut planes = [[0.125f32; 32]; 6];
        let [a, b, c, d, e, f] = planes.each_mut().map(|x| x.as_mut_ptr());
        let buses = [[a, b], [c, d], [e, f]];
        yarixamp_graph_render(
            &mut graph,
            &mix,
            buses.as_ptr(),
            32,
            false,
            Some(plugin),
            std::ptr::null_mut(),
            a.cast(),
        );
        assert_eq!(planes[0], [0.; 32]);
        assert!(yarixamp_monitor_read(&mix, a, b, 32));
        assert!((planes[0][0] - 0.09397).abs() < 0.0001);
        assert_eq!(planes[0][0] * 2., planes[1][0]);
        assert!(!yarixamp_monitor_read(&mix, a, b, 32));
    }
}
