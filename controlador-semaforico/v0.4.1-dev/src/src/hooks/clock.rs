//! Relógio do controlador: época UTC em milissegundos e data e hora civis, sem dependência de calendário externa.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milissegundos desde 1970 (UTC).
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// Data civil (ano, mês, dia) de um número de dias desde 1970-01-01 (algoritmo de Howard Hinnant).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Data e hora locais de uma época em segundos já deslocada para o fuso: (`DD/MM/YYYY`, `HH:MM:SS`).
pub fn frame_date_time(local_epoch: i64) -> (String, String) {
    let days = local_epoch.div_euclid(86_400);
    let secs = local_epoch.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    (
        format!("{day:02}/{month:02}/{year:04}"),
        format!("{:02}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60),
    )
}

/// Dia da semana de uma época local em segundos, 0 = domingo (a ordem de `WeekDays`).
pub fn weekday(local_epoch: i64) -> usize {
    // 1970-01-01 foi uma quinta-feira (4).
    usize::try_from((local_epoch.div_euclid(86_400) + 4).rem_euclid(7)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 1796225706 = 2026-12-02 15:35:06 UTC; no fuso -03:00 vira 12:35:06, como na gravação.
        let (date, time) = frame_date_time(1_796_225_706 - 3 * 3600);
        assert_eq!(date, "02/12/2026");
        assert_eq!(time, "12:35:06");
        assert_eq!(weekday(1_796_225_706 - 3 * 3600), 3);
    }
}
