//! Cuánto trabaja la PC: procesador y memoria, del equipo y del programa. Solo en Windows.

/// Lo último que se midió, en % (la memoria del programa, en MB).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Uso {
    pub cpu: f64,
    pub cpu_programa: f64,
    pub memoria: f64,
    pub mb_programa: f64,
}

/// Tiempos acumulados, en la misma unidad: desocupado, total (todos los núcleos) y del programa.
#[derive(Debug, Clone, Copy, Default)]
struct Tiempos {
    libre: u64,
    total: u64,
    programa: u64,
}

#[derive(Default)]
pub struct Equipo {
    antes: Option<Tiempos>,
}

/// (% ocupado del equipo, % que usa el programa) entre dos medidas.
fn ocupado(a: Tiempos, b: Tiempos) -> Option<(f64, f64)> {
    let total = b.total.checked_sub(a.total).filter(|t| *t > 0)? as f64;
    let parte = |n: u64| (100. * n as f64 / total).clamp(0., 100.);
    Some((100. - parte(b.libre.saturating_sub(a.libre)), parte(b.programa.saturating_sub(a.programa))))
}

impl Equipo {
    /// Se llama una vez por segundo; la primera todavía no dice nada.
    pub fn medir(&mut self) -> Option<Uso> {
        let ahora = tiempos()?;
        let (cpu, cpu_programa) = ocupado(self.antes.replace(ahora)?, ahora)?;
        let (memoria, mb_programa) = memoria();
        Some(Uso { cpu, cpu_programa, memoria, mb_programa })
    }
}

#[cfg(any(windows, feature = "revisar-windows"))]
fn tiempos() -> Option<Tiempos> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
    let n = |f: FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    let c = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut libre, mut nucleo, mut usuario, mut nace, mut muere, mut pn, mut pu) = (c, c, c, c, c, c, c);
    // SAFETY: todos los punteros son a variables locales.
    let bien = unsafe {
        GetSystemTimes(&mut libre, &mut nucleo, &mut usuario) != 0
            && GetProcessTimes(GetCurrentProcess(), &mut nace, &mut muere, &mut pn, &mut pu) != 0
    };
    // El tiempo del núcleo ya incluye el desocupado.
    bien.then(|| Tiempos { libre: n(libre), total: n(nucleo) + n(usuario), programa: n(pn) + n(pu) })
}

#[cfg(any(windows, feature = "revisar-windows"))]
fn memoria() -> (f64, f64) {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: son estructuras de números; cada una lleva su tamaño, como pide Windows.
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        let mut p: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        p.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut p, p.cb);
        (f64::from(m.dwMemoryLoad), p.WorkingSetSize as f64 / 1_048_576.)
    }
}

#[cfg(not(any(windows, feature = "revisar-windows")))]
fn tiempos() -> Option<Tiempos> {
    None
}

#[cfg(not(any(windows, feature = "revisar-windows")))]
fn memoria() -> (f64, f64) {
    (0., 0.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saca_el_porcentaje_entre_dos_medidas() {
        let a = Tiempos { libre: 100, total: 1000, programa: 10 };
        assert_eq!(ocupado(a, Tiempos { libre: 400, total: 1400, programa: 50 }), Some((25., 10.)));
        assert_eq!(ocupado(a, a), None, "sin tiempo entre medidas no se divide entre cero");
    }
}
