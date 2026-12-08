//! Datas em pt-BR: a hora curta da lista ("08:59", "qui", "27/11",
//! "04/12/2025") e a data completa da leitura e da citação. As funções
//! recebem o fuso em segundos para dar o mesmo resultado em qualquer
//! máquina; `local_offset` lê o fuso do sistema.

use chrono::{DateTime, Datelike, FixedOffset, Local, Offset, Timelike};

const WEEKDAYS_SHORT: [&str; 7] = ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"];
const WEEKDAYS: [&str; 7] =
    ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"];
const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

/// O fuso do sistema agora, em segundos a leste de UTC.
pub fn local_offset() -> i32 {
    Local::now().offset().fix().local_minus_utc()
}

/// A hora da lista: hoje só a hora, nos últimos 6 dias o dia da semana,
/// neste ano dia/mês, antes disso a data inteira. Data desconhecida: "".
pub fn format_list_time(ts: i64, now: i64, offset: i32) -> String {
    let (Some(when), Some(today)) = (to_local(ts, offset), to_local(now, offset)) else {
        return String::new();
    };
    let days_ago = (today.date_naive() - when.date_naive()).num_days();
    match days_ago {
        ..=0 if when.date_naive() == today.date_naive() => clock(&when),
        1..=6 => WEEKDAYS_SHORT[when.weekday().num_days_from_monday() as usize].to_string(),
        _ if when.year() == today.year() => format!("{:02}/{:02}", when.day(), when.month()),
        _ => format!("{:02}/{:02}/{}", when.day(), when.month(), when.year()),
    }
}

/// "sexta-feira, 4 de dezembro de 2026 08:59". Data desconhecida: "".
pub fn format_full_date(ts: i64, offset: i32) -> String {
    let Some(when) = to_local(ts, offset) else { return String::new() };
    format!(
        "{}, {} de {} de {} {}",
        WEEKDAYS[when.weekday().num_days_from_monday() as usize],
        when.day(),
        MONTHS[when.month0() as usize],
        when.year(),
        clock(&when)
    )
}

/// "08:59", para "atualizado às".
pub fn format_clock(ts: i64, offset: i32) -> String {
    to_local(ts, offset).map(|when| clock(&when)).unwrap_or_default()
}

fn clock(when: &DateTime<FixedOffset>) -> String {
    format!("{:02}:{:02}", when.hour(), when.minute())
}

/// O instante no fuso dado. Data zero (desconhecida): `None`.
fn to_local(ts: i64, offset: i32) -> Option<DateTime<FixedOffset>> {
    if ts == 0 {
        return None;
    }
    let zone = FixedOffset::east_opt(offset)?;
    DateTime::from_timestamp(ts, 0).map(|utc| utc.with_timezone(&zone))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRT: i32 = -3 * 3600;
    /// Sexta, 4 de dezembro de 2026, 12:00 em Brasília.
    const NOW: i64 = 1_796_396_400;

    #[test]
    fn same_day_shows_the_time() {
        assert_eq!(format_list_time(1_796_385_540, NOW, BRT), "08:59");
    }

    #[test]
    fn yesterday_late_night_is_by_local_day() {
        // 02:30 UTC do dia 4 ainda é quinta, 23:30, em Brasília.
        assert_eq!(format_list_time(1_796_351_400, NOW, BRT), "qui");
    }

    #[test]
    fn last_six_days_show_the_weekday() {
        assert_eq!(format_list_time(1_795_957_200, NOW, BRT), "dom");
        assert_eq!(format_list_time(1_795_870_800, NOW, BRT), "sáb");
    }

    #[test]
    fn a_week_ago_and_this_year_show_day_and_month() {
        assert_eq!(format_list_time(1_795_784_400, NOW, BRT), "27/11");
        assert_eq!(format_list_time(1_767_272_400, NOW, BRT), "01/01");
    }

    #[test]
    fn other_years_show_the_full_date() {
        assert_eq!(format_list_time(1_764_853_200, NOW, BRT), "04/12/2025");
    }

    #[test]
    fn unknown_date_is_empty() {
        assert_eq!(format_list_time(0, NOW, BRT), "");
        assert_eq!(format_full_date(0, BRT), "");
    }

    #[test]
    fn a_little_in_the_future_still_shows_the_time() {
        // Relógio do remetente adiantado: mesma data, mostra a hora.
        assert_eq!(format_list_time(NOW + 600, NOW, BRT), "12:10");
    }

    #[test]
    fn full_date_in_portuguese() {
        assert_eq!(format_full_date(1_796_385_540, BRT), "sexta-feira, 4 de dezembro de 2026 08:59");
        assert_eq!(format_full_date(1_767_272_400, BRT), "quinta-feira, 1 de janeiro de 2026 10:00");
    }

    #[test]
    fn clock_is_hours_and_minutes() {
        assert_eq!(format_clock(1_796_385_540, BRT), "08:59");
    }
}
