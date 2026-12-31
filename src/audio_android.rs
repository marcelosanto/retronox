//! Áudio Android via AAudio (FFI direto na libaaudio, API 26+):
//! sem Java/Kotlin/JNI. Estéreo i16 a 44,1 kHz, escrita
//! não-bloqueante; se a fila encher, descarta o excesso.

use std::ffi::{c_int, c_void};

#[link(name = "aaudio")]
extern "C" {
    fn AAudio_createStreamBuilder(builder: *mut *mut c_void) -> c_int;
    fn AAudioStreamBuilder_setSampleRate(builder: *mut c_void, rate: i32);
    fn AAudioStreamBuilder_setChannelCount(builder: *mut c_void, count: i32);
    fn AAudioStreamBuilder_setFormat(builder: *mut c_void, format: i32);
    fn AAudioStreamBuilder_setPerformanceMode(builder: *mut c_void, mode: i32);
    fn AAudioStreamBuilder_setBufferCapacityInFrames(builder: *mut c_void, frames: i32);
    fn AAudioStreamBuilder_openStream(builder: *mut c_void, stream: *mut *mut c_void) -> c_int;
    fn AAudioStreamBuilder_delete(builder: *mut c_void) -> c_int;
    fn AAudioStream_requestStart(stream: *mut c_void) -> c_int;
    fn AAudioStream_requestStop(stream: *mut c_void) -> c_int;
    fn AAudioStream_close(stream: *mut c_void) -> c_int;
    fn AAudioStream_write(stream: *mut c_void, buffer: *const c_void, frames: i32, timeout_ns: i64) -> i32;
}

pub struct Saida {
    stream: *mut c_void,
    pendente: Vec<i16>,
    latencia_ms: u16,
}
// AAudioStream é thread-safe pra write/close.
unsafe impl Send for Saida {}

impl Saida {
    pub fn abrir(latencia_ms: u16) -> Option<Self> {
        unsafe {
            let mut builder: *mut c_void = std::ptr::null_mut();
            if AAudio_createStreamBuilder(&mut builder) != 0 || builder.is_null() {
                return None;
            }
            AAudioStreamBuilder_setSampleRate(builder, 44_100);
            AAudioStreamBuilder_setChannelCount(builder, 2);
            AAudioStreamBuilder_setFormat(builder, 1); // AAUDIO_FORMAT_PCM_I16
            AAudioStreamBuilder_setPerformanceMode(builder, 12); // LOW_LATENCY
            AAudioStreamBuilder_setBufferCapacityInFrames(builder, (44_100 * i32::from(latencia_ms.max(10)) / 1000).max(256));
            let mut stream: *mut c_void = std::ptr::null_mut();
            let ok = AAudioStreamBuilder_openStream(builder, &mut stream) == 0
                && !stream.is_null();
            AAudioStreamBuilder_delete(builder);
            if !ok {
                return None;
            }
            if AAudioStream_requestStart(stream) != 0 {
                AAudioStream_close(stream);
                return None;
            }
            Some(Self { stream, latencia_ms, pendente: Vec::with_capacity(3200) })
        }
    }

    pub fn definir_latencia(&mut self, latencia_ms: u16) {
        if latencia_ms != self.latencia_ms {
            if let Some(nova) = Self::abrir(latencia_ms) {
                *self = nova;
            }
        }
    }
    pub fn escrever(&mut self, amostras: &[i16]) -> bool {
        let stream = self.stream;
        crate::sincronia::enviar(&mut self.pendente, amostras, |pcm| unsafe {
            if pcm.is_empty() { return 0; }
            AAudioStream_write(stream, pcm.as_ptr().cast(), (pcm.len()/2) as i32, 0)
        })
    }
}

impl Drop for Saida {
    fn drop(&mut self) {
        unsafe {
            AAudioStream_requestStop(self.stream);
            AAudioStream_close(self.stream);
        }
    }
}
