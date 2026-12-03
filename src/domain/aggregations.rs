//! Agregações puras e determinísticas para dashboard, gráficos e resumo diário.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use laravel::time::civil::Date;
use laravel::time::{Dates, ToSpan};
use serde::Serialize;

use super::schedule::{
    ALL_DAYS_SCHEDULE, WEEKDAY_SHORT_LABELS, is_scheduled_on, latest_scheduled_date_at_or_before,
    previous_scheduled_date,
};
use super::streak::{HabitRule, is_day_successful};

/// Célula diária do heatmap anual com contagem e nível de intensidade (`0..=4`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapCell {
    pub date: Date,
    pub count: i32,
    pub level: u8,
}

/// Ponto do histograma semanal por dia da semana (`0 = Dom .. 6 = Sáb`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekdayPoint {
    pub dow: u8,
    pub label: String,
    pub count: i32,
    pub rate: f64,
}

/// Contagem da semana atual (segunda a domingo) vinculada a um hábito.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyCount {
    pub habit_id: u64,
    pub count: i32,
}

/// Contagem histórica agrupada por início de semana ISO (segunda-feira).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyBucket {
    pub week_start: Date,
    pub count: i32,
}

/// Ponto diário da série de tendência de sequência.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreakHistoryPoint {
    pub date: Date,
    pub streak: i32,
}

/// Resumo de pendências do dia (`pending` hábitos restantes de `total` agendados ativos).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingTodaySummary {
    pub pending: usize,
    pub total: usize,
    pub habit_ids: Vec<u64>,
}

fn heatmap_level(count: i32, max_count: i32) -> u8 {
    if count <= 0 {
        return 0;
    }
    if max_count <= 1 {
        return 4;
    }
    let ratio = f64::from(count) / f64::from(max_count);
    if ratio <= 0.25 {
        1
    } else if ratio <= 0.50 {
        2
    } else if ratio <= 0.75 {
        3
    } else {
        4
    }
}

/// Gera exatamente 365 células de heatmap terminando em `today` (da mais antiga para a mais recente).
pub fn build_heatmap_12_months(counts_by_date: &HashMap<Date, i32>, today: Date) -> Vec<HeatmapCell> {
    let start = today.checked_sub(364.days()).unwrap_or(today);
    let mut cells = Vec::with_capacity(365);

    let mut max_count = 0;
    for offset in 0..365_i64 {
        let Ok(date) = start.checked_add(offset.days()) else {
            break;
        };
        let count = counts_by_date.get(&date).copied().unwrap_or(0).max(0);
        if count > max_count {
            max_count = count;
        }
        cells.push((date, count));
    }

    cells
        .into_iter()
        .map(|(date, count)| HeatmapCell {
            date,
            count,
            level: heatmap_level(count, max_count),
        })
        .collect()
}

/// Calcula a taxa de conclusão (`0.0..=1.0`) na janela de `window_days` dias terminando em `today`.
///
/// Respeita a máscara `schedule` e ignora dias a partir de `paused_at` (hábito pausado não penaliza taxa).
pub fn completion_rate(
    completed_or_frozen_dates: &BTreeSet<Date>,
    schedule: i32,
    paused_at: Option<Date>,
    today: Date,
    window_days: i32,
) -> f64 {
    let effective_schedule = schedule & ALL_DAYS_SCHEDULE;
    if window_days <= 0 || effective_schedule == 0 {
        return 0.0;
    }

    let mut scheduled = 0_i32;
    let mut marked = 0_i32;

    for offset in 0..i64::from(window_days) {
        let Ok(date) = today.checked_sub(offset.days()) else {
            break;
        };
        if paused_at.is_some_and(|paused| date >= paused) {
            continue;
        }
        if is_scheduled_on(effective_schedule, date) {
            scheduled += 1;
            if completed_or_frozen_dates.contains(&date) {
                marked += 1;
            }
        }
    }

    if scheduled == 0 {
        0.0
    } else {
        f64::from(marked) / f64::from(scheduled)
    }
}

/// Agrupa marcações por dia da semana (`0 = Dom .. 6 = Sáb`) com contagem e taxa estimada no período.
pub fn weekday_histogram(dates: &[Date], today: Date) -> Vec<WeekdayPoint> {
    let mut counts = [0_i32; 7];
    let mut first: Option<Date> = None;

    for &date in dates {
        let dow = date.weekday().to_sunday_zero_offset() as usize;
        counts[dow] += 1;
        first = Some(first.map_or(date, |current| current.min(date)));
    }

    let total_days = first.map_or(0, |start| (start.diff_in_days(&today) + 1).max(1));
    let occurrences = if total_days > 0 {
        (total_days as f64 / 7.0).round().max(1.0)
    } else {
        1.0
    };

    (0..7_u8)
        .map(|dow| {
            let count = counts[dow as usize];
            let rate = if total_days == 0 {
                0.0
            } else {
                (f64::from(count) / occurrences).min(1.0)
            };
            WeekdayPoint {
                dow,
                label: WEEKDAY_SHORT_LABELS[dow as usize].to_owned(),
                count,
                rate,
            }
        })
        .collect()
}

/// Calcula o valor da sequência ao fim de cada um dos últimos `days` dias terminando em `today`.
pub fn streak_history(
    completed_or_frozen_dates: &BTreeSet<Date>,
    schedule: i32,
    today: Date,
    days: usize,
) -> Vec<StreakHistoryPoint> {
    if days == 0 {
        return Vec::new();
    }

    let effective_schedule = schedule & ALL_DAYS_SCHEDULE;
    let mut out = Vec::with_capacity(days);

    for offset in (0..days as i64).rev() {
        let date = today.checked_sub(offset.days()).unwrap_or(today);
        let streak = if effective_schedule == 0
            || (is_scheduled_on(effective_schedule, date) && !completed_or_frozen_dates.contains(&date))
        {
            0
        } else {
            let mut cursor = latest_scheduled_date_at_or_before(date, effective_schedule);
            let mut run = 0;
            while completed_or_frozen_dates.contains(&cursor) {
                run += 1;
                let prev = previous_scheduled_date(cursor, effective_schedule);
                if prev >= cursor {
                    break;
                }
                cursor = prev;
            }
            run
        };
        out.push(StreakHistoryPoint { date, streak });
    }

    out
}

fn monday_of_week(date: Date) -> Date {
    let offset = i64::from(date.weekday().to_monday_zero_offset());
    date.checked_sub(offset.days()).unwrap_or(date)
}

/// Conta quantos dias foram concluídos na semana (segunda a domingo) que contém `today`.
pub fn weekly_count(completed_or_frozen_dates: &BTreeSet<Date>, today: Date) -> i32 {
    let week_start = monday_of_week(today);
    let week_end = week_start.checked_add(6.days()).unwrap_or(today);
    completed_or_frozen_dates.range(week_start..=week_end).count() as i32
}

/// Calcula `WeeklyCount` da semana de `today` para uma coleção de hábitos `(habit_id, dates)`.
pub fn weekly_counts(habits: &[(u64, &BTreeSet<Date>)], today: Date) -> Vec<WeeklyCount> {
    habits
        .iter()
        .map(|&(habit_id, dates)| WeeklyCount {
            habit_id,
            count: weekly_count(dates, today),
        })
        .collect()
}

/// Agrupa datas por semana ISO (segunda-feira) retornando até `weeks` semanas mais recentes em ordem cronológica.
pub fn weekly_buckets(completed_or_frozen_dates: &BTreeSet<Date>, weeks: usize) -> Vec<WeeklyBucket> {
    if weeks == 0 {
        return Vec::new();
    }
    let mut by_week: BTreeMap<Date, i32> = BTreeMap::new();
    for &date in completed_or_frozen_dates {
        *by_week.entry(monday_of_week(date)).or_insert(0) += 1;
    }

    let mut out: Vec<WeeklyBucket> = by_week
        .into_iter()
        .rev()
        .take(weeks)
        .map(|(week_start, count)| WeeklyBucket { week_start, count })
        .collect();
    out.reverse();
    out
}

/// Indica se o hábito está pendente hoje: ativo, não arquivado, não pausado, agendado hoje e sem sucesso ainda.
pub fn is_pending_today(
    rule: &HabitRule,
    is_archived: bool,
    today_count: i32,
    frozen_today: bool,
    today: Date,
) -> bool {
    if is_archived || rule.paused_at.is_some() {
        return false;
    }
    if !is_scheduled_on(rule.schedule, today) {
        return false;
    }
    !is_day_successful(rule, today_count, frozen_today)
}

/// Soma quantos hábitos ativos estão agendados hoje (`total`) e quais ainda estão pendentes (`pending`, `habit_ids`).
pub fn pending_today_summary(items: &[(u64, &HabitRule, bool, i32, bool)], today: Date) -> PendingTodaySummary {
    let mut total = 0;
    let mut habit_ids = Vec::new();

    for &(habit_id, rule, is_archived, today_count, frozen_today) in items {
        if is_archived || rule.paused_at.is_some() || !is_scheduled_on(rule.schedule, today) {
            continue;
        }
        total += 1;
        if !is_day_successful(rule, today_count, frozen_today) {
            habit_ids.push(habit_id);
        }
    }

    PendingTodaySummary {
        pending: habit_ids.len(),
        total,
        habit_ids,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        s.parse().expect("data válida")
    }

    fn set(items: &[&str]) -> BTreeSet<Date> {
        items.iter().map(|s| d(s)).collect()
    }

    #[test]
    fn heatmap_12_months_has_365_days_and_scales_levels() {
        let today = d("2026-04-20");
        let mut counts = HashMap::new();
        counts.insert(d("2026-04-17"), 1);
        counts.insert(d("2026-04-18"), 2);
        counts.insert(d("2026-04-19"), 3);
        counts.insert(d("2026-04-20"), 4);

        let cells = build_heatmap_12_months(&counts, today);
        assert_eq!(cells.len(), 365);
        assert_eq!(cells[0].date, d("2025-04-21"));
        assert_eq!(cells[364].date, today);
        assert_eq!(cells[360].level, 0);
        assert_eq!(cells[361].level, 1);
        assert_eq!(cells[362].level, 2);
        assert_eq!(cells[363].level, 3);
        assert_eq!(cells[364].level, 4);
    }

    #[test]
    fn completion_rate_respects_window_schedule_and_paused_at() {
        let dates = set(&["2026-04-14", "2026-04-16", "2026-04-20"]);
        let rate = completion_rate(&dates, ALL_DAYS_SCHEDULE, None, d("2026-04-20"), 7);
        assert!((rate - (3.0 / 7.0)).abs() < 1e-5);

        // Agendamento seg/qua/sex em janela de 7 dias terminando na seg 2026-04-20:
        // dias agendados = ter? não -> ter 14(x), qua 15, qui 16(x), sex 17, sab 18(x), dom 19(x), seg 20 -> 3 agendados
        let mwf_dates = set(&["2026-04-15", "2026-04-17", "2026-04-20"]);
        let mwf_rate = completion_rate(&mwf_dates, 0b0101010, None, d("2026-04-20"), 7);
        assert!((mwf_rate - 1.0).abs() < 1e-9);

        // Pausado em 2026-04-18: só 2026-04-14..=2026-04-17 (4 dias) contam na janela de 7 dias
        let paused_dates = set(&["2026-04-14", "2026-04-15", "2026-04-16", "2026-04-17"]);
        let paused_rate = completion_rate(
            &paused_dates,
            ALL_DAYS_SCHEDULE,
            Some(d("2026-04-18")),
            d("2026-04-20"),
            7,
        );
        assert!((paused_rate - 1.0).abs() < 1e-9);
    }

    #[test]
    fn weekday_histogram_buckets_by_dow() {
        // 2026-04-13 Seg(1), 2026-04-15 Qua(3), 2026-04-20 Seg(1)
        let dates = vec![d("2026-04-13"), d("2026-04-15"), d("2026-04-20")];
        let hist = weekday_histogram(&dates, d("2026-04-20"));
        assert_eq!(hist.len(), 7);
        assert_eq!(hist[0].label, "Dom");
        assert_eq!(hist[0].count, 0);
        assert_eq!(hist[1].label, "Seg");
        assert_eq!(hist[1].count, 2);
        assert_eq!(hist[3].label, "Qua");
        assert_eq!(hist[3].count, 1);
    }

    #[test]
    fn streak_history_returns_n_points_ending_today() {
        let today = d("2026-04-20");
        let dates = set(&["2026-04-19", "2026-04-20"]);
        let hist = streak_history(&dates, ALL_DAYS_SCHEDULE, today, 7);
        assert_eq!(hist.len(), 7);
        assert_eq!(hist[6].date, today);
        assert_eq!(hist[6].streak, 2);
        assert_eq!(hist[5].streak, 1);
        assert_eq!(hist[4].streak, 0);
    }

    #[test]
    fn weekly_count_and_buckets_use_monday_to_sunday() {
        let dates = set(&["2026-04-14", "2026-04-16", "2026-04-20", "2026-04-26"]);
        // Semana de 2026-04-22 (qua): seg 2026-04-20 .. dom 2026-04-26 -> 2 marcações
        assert_eq!(weekly_count(&dates, d("2026-04-22")), 2);
        // Semana de 2026-04-14..16 (seg 2026-04-13 .. dom 2026-04-19) -> 2 marcações
        assert_eq!(weekly_count(&dates, d("2026-04-19")), 2);

        let batch = weekly_counts(&[(10, &dates)], d("2026-04-22"));
        assert_eq!(batch, vec![WeeklyCount { habit_id: 10, count: 2 }]);

        let buckets = weekly_buckets(&dates, 12);
        assert_eq!(
            buckets,
            vec![
                WeeklyBucket {
                    week_start: d("2026-04-13"),
                    count: 2
                },
                WeeklyBucket {
                    week_start: d("2026-04-20"),
                    count: 2
                },
            ]
        );
    }

    #[test]
    fn is_pending_today_ignores_paused_archived_off_day_and_completed() {
        let today = d("2026-04-20"); // segunda (dow 1)
        let dow = today.weekday().to_sunday_zero_offset() as u8;
        let only_today = 1 << dow;
        let excluding_today = ALL_DAYS_SCHEDULE & !only_today;

        let active_pending = HabitRule {
            schedule: only_today,
            ..HabitRule::default()
        };
        let off_day = HabitRule {
            schedule: excluding_today,
            ..HabitRule::default()
        };
        let paused = HabitRule {
            paused_at: Some(today),
            ..HabitRule::default()
        };

        assert!(is_pending_today(&active_pending, false, 0, false, today));
        assert!(!is_pending_today(&active_pending, false, 1, false, today));
        assert!(!is_pending_today(&active_pending, false, 0, true, today));
        assert!(!is_pending_today(&active_pending, true, 0, false, today));
        assert!(!is_pending_today(&off_day, false, 0, false, today));
        assert!(!is_pending_today(&paused, false, 0, false, today));

        let summary = pending_today_summary(
            &[
                (1, &active_pending, false, 0, false),
                (2, &active_pending, false, 1, false),
                (3, &off_day, false, 0, false),
                (4, &paused, false, 0, false),
                (5, &active_pending, true, 0, false),
            ],
            today,
        );
        assert_eq!(
            summary,
            PendingTodaySummary {
                pending: 1,
                total: 2,
                habit_ids: vec![1]
            }
        );
    }

    #[test]
    fn aggregation_structs_serialize_to_camel_case_json() {
        let today = d("2026-04-20");
        let cell = HeatmapCell {
            date: today,
            count: 2,
            level: 4,
        };
        let wc = WeeklyCount { habit_id: 7, count: 3 };
        let sh = StreakHistoryPoint { date: today, streak: 5 };
        let wp = WeekdayPoint {
            dow: 1,
            label: "Seg".to_owned(),
            count: 2,
            rate: 0.5,
        };
        let ps = PendingTodaySummary {
            pending: 1,
            total: 2,
            habit_ids: vec![7],
        };

        let wc_json = serde_json::to_string(&wc).expect("serializa WeeklyCount");
        let ps_json = serde_json::to_string(&ps).expect("serializa PendingTodaySummary");
        let cell_json = serde_json::to_string(&cell).expect("serializa HeatmapCell");
        let sh_json = serde_json::to_string(&sh).expect("serializa StreakHistoryPoint");
        let wp_json = serde_json::to_string(&wp).expect("serializa WeekdayPoint");

        assert!(wc_json.contains("\"habitId\":7"));
        assert!(ps_json.contains("\"habitIds\":[7]"));
        assert!(cell_json.contains("\"date\":\"2026-04-20\""));
        assert!(sh_json.contains("\"streak\":5"));
        assert!(wp_json.contains("\"dow\":1"));
    }

    #[test]
    fn streak_history_handles_custom_schedule_and_empty_schedule() {
        // Seg/Qua/Sex: 2026-04-20 (seg), 2026-04-21 (ter off), 2026-04-22 (qua falhou)
        let dates = set(&["2026-04-17", "2026-04-20"]);
        let hist = streak_history(&dates, 0b0101010, d("2026-04-22"), 3);
        assert_eq!(hist[0].streak, 2); // seg 20
        assert_eq!(hist[1].streak, 2); // ter 21 (não agendado preserva)
        assert_eq!(hist[2].streak, 0); // qua 22 (agendado e falhou)

        let zero = streak_history(&dates, 0, d("2026-04-22"), 2);
        assert_eq!(zero.iter().map(|p| p.streak).collect::<Vec<_>>(), vec![0, 0]);
    }
}
