//! Regras puras de agendamento por máscara de bits (7 bits: bit 0 = domingo .. bit 6 = sábado).

use laravel::time::civil::Date;

/// Todos os dias da semana ativos (`0b1111111`).
pub const ALL_DAYS_SCHEDULE: i32 = 127;

/// Dias úteis (segunda a sexta: `0b0111110`, bits 1..=5).
pub const WEEKDAYS_SCHEDULE: i32 = 62;

/// Fins de semana (domingo e sábado: `0b1000001`, bits 0 e 6).
pub const WEEKENDS_SCHEDULE: i32 = 65;

/// Rótulos curtos em português para os dias da semana (`0 = Dom .. 6 = Sáb`).
pub const WEEKDAY_SHORT_LABELS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

/// Normaliza uma máscara bruta para um agendamento válido de 7 bits (fallback em `ALL_DAYS_SCHEDULE`).
pub fn parse_schedule(raw: i32) -> i32 {
    if raw <= 0 {
        return ALL_DAYS_SCHEDULE;
    }
    let masked = raw & ALL_DAYS_SCHEDULE;
    if masked == 0 { ALL_DAYS_SCHEDULE } else { masked }
}

/// Verifica se o dia da semana (`0 = domingo .. 6 = sábado`) está ativo na máscara.
pub fn is_scheduled_on_weekday(schedule: i32, dow_sun0: u8) -> bool {
    if dow_sun0 >= 7 {
        return false;
    }
    (schedule & (1 << dow_sun0)) != 0
}

/// Verifica se uma data civil está agendada na máscara.
pub fn is_scheduled_on(schedule: i32, date: Date) -> bool {
    let dow = date.weekday().to_sunday_zero_offset() as u8;
    is_scheduled_on_weekday(schedule, dow)
}

/// Conta quantos dias da semana estão ativos na máscara.
pub fn count_scheduled_days(schedule: i32) -> usize {
    (schedule & ALL_DAYS_SCHEDULE).count_ones() as usize
}

/// Liga ou desliga o bit de um dia da semana (`0..=6`) na máscara.
pub fn set_dow_in_schedule(schedule: i32, dow_sun0: u8, on: bool) -> i32 {
    if dow_sun0 >= 7 {
        return schedule;
    }
    let mask = 1 << dow_sun0;
    if on { schedule | mask } else { schedule & !mask }
}

/// Inverte o bit de um dia da semana (`0..=6`) na máscara.
pub fn toggle_dow_in_schedule(schedule: i32, dow_sun0: u8) -> i32 {
    if dow_sun0 >= 7 {
        return schedule;
    }
    schedule ^ (1 << dow_sun0)
}

/// Retorna a lista ordenada de índices (`0 = domingo .. 6 = sábado`) ativos na máscara.
pub fn scheduled_days_in_week(schedule: i32) -> Vec<u8> {
    (0..7_u8)
        .filter(|&dow| is_scheduled_on_weekday(schedule, dow))
        .collect()
}

/// Retorna um rótulo legível em pt-BR para a máscara de agendamento.
pub fn schedule_label(schedule: i32) -> String {
    let masked = schedule & ALL_DAYS_SCHEDULE;
    if masked == ALL_DAYS_SCHEDULE {
        return "Todos os dias".to_owned();
    }
    if masked == WEEKDAYS_SCHEDULE {
        return "Seg a Sex".to_owned();
    }
    if masked == WEEKENDS_SCHEDULE {
        return "Sábado e domingo".to_owned();
    }
    scheduled_days_in_week(masked)
        .into_iter()
        .map(|dow| WEEKDAY_SHORT_LABELS[dow as usize])
        .collect::<Vec<_>>()
        .join(", ")
}

/// Encontra a data agendada estritamente anterior a `date`.
pub fn previous_scheduled_date(date: Date, schedule: i32) -> Date {
    let effective = parse_schedule(schedule);
    let mut cursor = date;
    for _ in 0..7 {
        let Ok(prev) = cursor.yesterday() else {
            return cursor;
        };
        cursor = prev;
        if is_scheduled_on(effective, cursor) {
            return cursor;
        }
    }
    cursor
}

/// Encontra a próxima data agendada estritamente posterior a `date`.
pub fn next_scheduled_date(date: Date, schedule: i32) -> Date {
    let effective = parse_schedule(schedule);
    let mut cursor = date;
    for _ in 0..7 {
        let Ok(next) = cursor.tomorrow() else {
            return cursor;
        };
        cursor = next;
        if is_scheduled_on(effective, cursor) {
            return cursor;
        }
    }
    cursor
}

/// Retorna `date` se estiver agendada, ou a data agendada imediatamente anterior.
pub fn latest_scheduled_date_at_or_before(date: Date, schedule: i32) -> Date {
    let effective = parse_schedule(schedule);
    if is_scheduled_on(effective, date) {
        date
    } else {
        previous_scheduled_date(date, effective)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON_WED_FRI: i32 = 0b0101010; // 42 -> seg, qua, sex

    fn d(s: &str) -> Date {
        s.parse().expect("data válida")
    }

    #[test]
    fn constants_match_bitmask_contract() {
        assert_eq!(ALL_DAYS_SCHEDULE, 127);
        assert_eq!(WEEKDAYS_SCHEDULE, 62);
        assert_eq!(WEEKENDS_SCHEDULE, 65);
        assert_eq!(count_scheduled_days(ALL_DAYS_SCHEDULE), 7);
        assert_eq!(count_scheduled_days(WEEKDAYS_SCHEDULE), 5);
        assert_eq!(count_scheduled_days(WEEKENDS_SCHEDULE), 2);
    }

    #[test]
    fn parse_schedule_sanitizes_invalid_values() {
        assert_eq!(parse_schedule(0), ALL_DAYS_SCHEDULE);
        assert_eq!(parse_schedule(-5), ALL_DAYS_SCHEDULE);
        assert_eq!(parse_schedule(128), ALL_DAYS_SCHEDULE);
        assert_eq!(parse_schedule(MON_WED_FRI), MON_WED_FRI);
        assert_eq!(parse_schedule(WEEKDAYS_SCHEDULE), WEEKDAYS_SCHEDULE);
        assert_eq!(parse_schedule(255), ALL_DAYS_SCHEDULE);
    }

    #[test]
    fn is_scheduled_on_weekday_mon_wed_fri() {
        assert!(!is_scheduled_on_weekday(MON_WED_FRI, 0)); // Dom
        assert!(is_scheduled_on_weekday(MON_WED_FRI, 1)); // Seg
        assert!(!is_scheduled_on_weekday(MON_WED_FRI, 2)); // Ter
        assert!(is_scheduled_on_weekday(MON_WED_FRI, 3)); // Qua
        assert!(is_scheduled_on_weekday(MON_WED_FRI, 5)); // Sex
        assert!(!is_scheduled_on_weekday(MON_WED_FRI, 6)); // Sáb
        assert!(!is_scheduled_on_weekday(ALL_DAYS_SCHEDULE, 7)); // fora da faixa
    }

    #[test]
    fn is_scheduled_on_accepts_date() {
        // 2026-04-20 é segunda-feira (dow 1)
        assert!(is_scheduled_on(MON_WED_FRI, d("2026-04-20")));
        assert!(!is_scheduled_on(MON_WED_FRI, d("2026-04-21")));
    }

    #[test]
    fn scheduled_days_in_week_returns_expected_dows() {
        assert_eq!(scheduled_days_in_week(MON_WED_FRI), vec![1, 3, 5]);
        assert_eq!(scheduled_days_in_week(WEEKENDS_SCHEDULE), vec![0, 6]);
        assert_eq!(scheduled_days_in_week(WEEKDAYS_SCHEDULE), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn set_and_toggle_dow_mutate_bits() {
        let added = set_dow_in_schedule(MON_WED_FRI, 2, true);
        assert!(is_scheduled_on_weekday(added, 2));
        let removed = set_dow_in_schedule(MON_WED_FRI, 1, false);
        assert!(!is_scheduled_on_weekday(removed, 1));

        let flipped = toggle_dow_in_schedule(MON_WED_FRI, 1);
        assert!(!is_scheduled_on_weekday(flipped, 1));
        let back = toggle_dow_in_schedule(flipped, 1);
        assert!(is_scheduled_on_weekday(back, 1));
    }

    #[test]
    fn schedule_label_formats_known_and_custom_patterns() {
        assert_eq!(schedule_label(ALL_DAYS_SCHEDULE), "Todos os dias");
        assert_eq!(schedule_label(WEEKDAYS_SCHEDULE), "Seg a Sex");
        assert_eq!(schedule_label(WEEKENDS_SCHEDULE), "Sábado e domingo");
        assert_eq!(schedule_label(MON_WED_FRI), "Seg, Qua, Sex");
    }

    #[test]
    fn next_and_previous_scheduled_dates() {
        let fri = d("2026-04-17"); // sexta
        let next = next_scheduled_date(fri, MON_WED_FRI);
        assert_eq!(next, d("2026-04-20"));
        assert_eq!(next.weekday().to_sunday_zero_offset(), 1);

        let mon = d("2026-04-20"); // segunda
        let prev = previous_scheduled_date(mon, MON_WED_FRI);
        assert_eq!(prev, d("2026-04-17"));
        assert_eq!(prev.weekday().to_sunday_zero_offset(), 5);
    }

    #[test]
    fn latest_scheduled_date_at_or_before_handles_off_days() {
        let mon = d("2026-04-20");
        let tue = d("2026-04-21");
        assert_eq!(latest_scheduled_date_at_or_before(mon, MON_WED_FRI), mon);
        assert_eq!(latest_scheduled_date_at_or_before(tue, MON_WED_FRI), mon);
    }
}
