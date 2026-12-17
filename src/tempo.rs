//! Data e hora locais, sem crates.
//!
//! Unix: `localtime_r` da libc. Windows: `GetLocalTime` do kernel32.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub ano: i32,
    pub mes: u32,
    pub dia: u32,
    pub hora: u32,
    pub min: u32,
    pub seg: u32,
}

#[cfg(unix)]
fn local_de(unix: i64) -> Local {
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: i64,
        tm_zone: *const core::ffi::c_char,
    }
    extern "C" {
        fn localtime_r(time: *const i64, result: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: core::ptr::null(),
    };
    // SAFETY: os ponteiros apontam para um i64 e um Tm válidos e exclusivos.
    // O layout de Tm é o de `struct tm` em Linux (glibc/musl, 64 bits) e macOS.
    let ok = unsafe { localtime_r(&unix, &mut tm) };
    if ok.is_null() {
        return utc_de(unix);
    }
    Local {
        ano: tm.tm_year + 1900,
        mes: (tm.tm_mon + 1) as u32,
        dia: tm.tm_mday as u32,
        hora: tm.tm_hour as u32,
        min: tm.tm_min as u32,
        seg: tm.tm_sec as u32,
    }
}

#[cfg(windows)]
fn local_de(_unix: i64) -> Local {
    #[repr(C)]
    struct SystemTime {
        ano: u16,
        mes: u16,
        dia_semana: u16,
        dia: u16,
        hora: u16,
        min: u16,
        seg: u16,
        ms: u16,
    }
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTime);
    }
    let mut st = SystemTime { ano: 1970, mes: 1, dia_semana: 0, dia: 1, hora: 0, min: 0, seg: 0, ms: 0 };
    // SAFETY: ponteiro para um SystemTime válido e exclusivo.
    unsafe { GetLocalTime(&mut st) };
    Local {
        ano: st.ano as i32,
        mes: st.mes as u32,
        dia: st.dia as u32,
        hora: st.hora as u32,
        min: st.min as u32,
        seg: st.seg as u32,
    }
}

#[cfg(not(any(unix, windows)))]
fn local_de(unix: i64) -> Local {
    utc_de(unix)
}

/// Converte segundos Unix em data UTC (calendário gregoriano).
#[cfg_attr(all(unix, not(test)), allow(dead_code))]
#[cfg_attr(windows, allow(dead_code))]
pub fn utc_de(unix: i64) -> Local {
    let dias = unix.div_euclid(86_400);
    let resto = unix.rem_euclid(86_400);
    // algoritmo civil_from_days de Howard Hinnant
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    Local {
        ano: (if m <= 2 { y + 1 } else { y }) as i32,
        mes: m as u32,
        dia: d as u32,
        hora: (resto / 3600) as u32,
        min: (resto % 3600 / 60) as u32,
        seg: (resto % 60) as u32,
    }
}

pub fn agora_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Local {
    pub fn agora() -> Local {
        local_de(agora_unix())
    }

    /// "2026-12-17T14:30:05"
    pub fn iso(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.ano, self.mes, self.dia, self.hora, self.min, self.seg
        )
    }

    /// "2026-12-17T14-30-05", seguro para nome de arquivo no Windows.
    pub fn para_arquivo(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}-{:02}-{:02}",
            self.ano, self.mes, self.dia, self.hora, self.min, self.seg
        )
    }

    /// "2026-12-17"
    pub fn dia_iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.ano, self.mes, self.dia)
    }
}

/// Dias desde 1970-01-01 de uma data "AAAA-MM-DD...".
pub fn dias_de_iso(s: &str) -> Option<i64> {
    if s.len() < 10 {
        return None;
    }
    let y: i64 = s.get(0..4)?.parse().ok()?;
    if s.get(4..5)? != "-" || s.get(7..8)? != "-" {
        return None;
    }
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // days_from_civil de Hinnant
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_conhecido() {
        assert_eq!(utc_de(0).iso(), "1970-01-01T00:00:00");
        assert_eq!(utc_de(1_766_000_000).iso(), "2025-12-17T19:33:20");
        assert_eq!(utc_de(951_782_400).dia_iso(), "2000-02-29");
    }

    #[test]
    fn dias_iso() {
        assert_eq!(dias_de_iso("1970-01-01T00:00:00"), Some(0));
        assert_eq!(dias_de_iso("2000-02-29"), Some(11016));
        assert_eq!(dias_de_iso("2026-12-17T10-00-00").unwrap() - dias_de_iso("2026-11-17").unwrap(), 30);
        assert_eq!(dias_de_iso("lixo"), None);
        assert_eq!(dias_de_iso("2026-13-01"), None);
    }

    #[test]
    fn agora_local_parece_data() {
        let a = Local::agora();
        assert!(a.ano >= 2025 && (1..=12).contains(&a.mes) && (1..=31).contains(&a.dia));
        assert_eq!(a.para_arquivo().len(), 19);
        assert!(!a.para_arquivo().contains(':'));
    }
}
