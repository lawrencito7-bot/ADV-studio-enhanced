//! Medidores y curva de los faders, iguales a los del ADV Studio en Python.

use crate::ffi::{Api, AudioData, Obj};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

pub const PISO: f32 = -100.0;

/// Pico desde la última lectura. Lo escribe el hilo de audio de libobs y lo lee la interfaz.
#[derive(Default)]
pub struct Pico(AtomicU32);

impl Pico {
    fn subir(&self, v: f32) {
        let _ = self.0.try_update(Ordering::Relaxed, Ordering::Relaxed, |a| (v > f32::from_bits(a)).then(|| v.to_bits()));
    }

    /// dB del pico desde la última vez.
    pub fn leer(&self) -> f32 {
        a_db(f32::from_bits(self.0.swap(0, Ordering::Relaxed)))
    }
}

pub fn a_db(v: f32) -> f32 {
    if v > 1e-5 { 20.0 * v.log10() } else { PISO }
}

/// Nivel después del fader.
pub fn tras_fader(db: f32, ganancia: f32) -> f32 {
    if ganancia <= 0.0 || db <= PISO { PISO } else { (db + 20.0 * ganancia.log10()).max(PISO) }
}

/// # Safety
/// Los primeros `canales` punteros de `a` apuntan a `frames` muestras.
unsafe fn pico_de(a: &AudioData, canales: usize) -> f32 {
    a.data[..canales]
        .iter()
        .filter(|p| !p.is_null())
        .flat_map(|p| unsafe { std::slice::from_raw_parts(*p, a.frames as usize) })
        .fold(0.0, |m, v| m.max(v.abs()))
}

unsafe extern "C" fn captura(param: *mut c_void, fuente: Obj, audio: *const AudioData, _: bool) {
    // SAFETY: `Medidor` quita este aviso antes de soltar el `Pico`; libobs da audio válido.
    unsafe {
        let (Some(p), Some(a)) = (param.cast::<(Pico, &'static Api)>().as_ref(), audio.as_ref()) else { return };
        let canales = if (p.1.obs_source_get_speaker_layout)(fuente) >= 2 { 2 } else { 1 };
        p.0.subir(pico_de(a, canales));
    }
}

unsafe extern "C" fn mezcla(param: *mut c_void, _: usize, audio: *const AudioData) {
    // SAFETY: igual que arriba; la mezcla de salida siempre es estéreo (así se inicia el audio).
    unsafe {
        let (Some(p), Some(a)) = (param.cast::<(Pico, &'static Api)>().as_ref(), audio.as_ref()) else { return };
        p.0.subir(pico_de(a, 2));
    }
}

enum De {
    Fuente(Obj),
    Mezcla(usize),
}

/// Un medidor enganchado a una fuente o a una de las mezclas. Se desengancha al soltarlo.
pub struct Medidor {
    de: De,
    pico: Box<(Pico, &'static Api)>,
}

impl Medidor {
    fn param(&self) -> *mut c_void {
        (&raw const *self.pico).cast_mut().cast()
    }

    pub fn de_fuente(api: &'static Api, f: Obj) -> Self {
        let m = Self { de: De::Fuente(f), pico: Box::new((Pico::default(), api)) };
        unsafe { (api.obs_source_add_audio_capture_callback)(f, captura, m.param()) };
        m
    }

    pub fn de_mezcla(api: &'static Api, n: usize) -> Self {
        let m = Self { de: De::Mezcla(n), pico: Box::new((Pico::default(), api)) };
        unsafe { (api.obs_add_raw_audio_callback)(n, std::ptr::null(), mezcla, m.param()) };
        m
    }

    pub fn leer(&self) -> f32 {
        self.pico.0.leer()
    }
}

impl Drop for Medidor {
    fn drop(&mut self) {
        let api = self.pico.1;
        unsafe {
            match self.de {
                De::Fuente(f) => (api.obs_source_remove_audio_capture_callback)(f, captura, self.param()),
                De::Mezcla(n) => (api.obs_remove_raw_audio_callback)(n, mezcla, self.param()),
            }
        }
    }
}

// Curva de la consola X Air entre -60 dB y 0 dB.
const F0: f32 = 0.0625;
const F1: f32 = 0.75;

fn fader_db(f: f32) -> f32 {
    match f {
        f if f <= 0.0 => PISO,
        f if f < 0.0625 => f * 480.0 - 90.0,
        f if f < 0.25 => f * 160.0 - 70.0,
        f if f < 0.5 => f * 80.0 - 50.0,
        f => f * 40.0 - 30.0,
    }
}

fn db_fader(d: f32) -> f32 {
    match d {
        d if d >= -10.0 => ((d + 30.0) / 40.0).min(1.0),
        d if d >= -30.0 => (d + 50.0) / 80.0,
        d if d >= -60.0 => (d + 70.0) / 160.0,
        d => ((d + 90.0) / 480.0).max(0.0),
    }
}

/// Dónde cae un nivel en dB sobre el recorrido del fader (0 abajo, 1 arriba).
pub fn db_a_pos(db: f32) -> f32 {
    ((db_fader(db) - F0) / (F1 - F0)).clamp(0.0, 1.0)
}

pub fn pos_a_vol(p: f32) -> f32 {
    if p <= 0.0 { 0.0 } else { 10f32.powf(fader_db(F0 + p.min(1.0) * (F1 - F0)) / 20.0).min(1.0) }
}

pub fn vol_a_pos(v: f32) -> f32 {
    if v <= 0.001 { 0.0 } else { db_a_pos(20.0 * v.log10()) }
}

pub fn texto_db(v: f32) -> String {
    if v <= 0.001 { "-inf".into() } else { format!("{:+.1} dB", 20.0 * v.log10()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_curva_va_y_vuelve() {
        assert_eq!((pos_a_vol(0.0), pos_a_vol(1.0)), (0.0, 1.0));
        for i in 1..=20 {
            let p = i as f32 / 20.0;
            assert!((vol_a_pos(pos_a_vol(p)) - p).abs() < 0.01, "{p}");
        }
    }

    #[test]
    fn el_medidor_guarda_el_pico_y_se_vacia_al_leer() {
        let (i, d) = ([0.1f32, -0.5, 0.2], [0.0f32; 3]);
        let mut a = AudioData { data: [std::ptr::null(); 8], frames: 3, timestamp: 0 };
        (a.data[0], a.data[1]) = (i.as_ptr(), d.as_ptr());
        let p = Pico::default();
        p.subir(unsafe { pico_de(&a, 2) });
        p.subir(0.1);
        assert!((p.leer() + 6.02).abs() < 0.01);
        assert_eq!(p.leer(), PISO);
    }

    #[test]
    fn silenciado_no_marca_nivel() {
        assert_eq!(tras_fader(-10.0, 0.0), PISO);
        assert!((tras_fader(-10.0, 0.5) + 16.02).abs() < 0.01);
    }
}
