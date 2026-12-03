//! Cálculo puro de sequências (streaks), metas semanais, marcos e slugs de hábitos.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use laravel::time::ToSpan;
use laravel::time::civil::Date;

use super::schedule::{
    ALL_DAYS_SCHEDULE, is_scheduled_on, latest_scheduled_date_at_or_before, next_scheduled_date,
    previous_scheduled_date,
};

/// Marcos oficiais de sequência que disparam celebração e bônus de XP.
pub const MILESTONES: [i32; 9] = [3, 7, 14, 30, 60, 100, 180, 365, 730];

/// Regras puras de um hábito usadas para avaliar sucesso diário e streaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HabitRule {
    pub target_per_week: i32,
    pub target_per_day: i32,
    pub schedule: i32,
    pub is_negative: bool,
    pub paused_at: Option<Date>,
}

impl Default for HabitRule {
    fn default() -> Self {
        Self {
            target_per_week: 7,
            target_per_day: 1,
            schedule: ALL_DAYS_SCHEDULE,
            is_negative: false,
            paused_at: None,
        }
    }
}

fn fold_latin_to_ascii(ch: char) -> Option<char> {
    if ch.is_ascii_alphanumeric() {
        return Some(ch.to_ascii_lowercase());
    }
    // Ignora marcas diacríticas combinantes (NFD) para não quebrar palavras em hífens.
    if ('\u{0300}'..='\u{036F}').contains(&ch) {
        return None;
    }
    let mapped = match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
        _ => return Some('-'),
    };
    Some(mapped)
}

/// Converte o nome de um hábito em slug ASCII em minúsculas, com hífens colapsados e fallback `"habito"`.
pub fn slugify_habit_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut last_dash = true;

    for ch in name.chars() {
        let Some(mapped) = fold_latin_to_ascii(ch) else {
            continue;
        };
        if mapped == '-' {
            if !last_dash {
                out.push('-');
                last_dash = true;
            }
        } else {
            out.push(mapped);
            last_dash = false;
        }
    }

    if out.ends_with('-') {
        out.pop();
    }

    if out.is_empty() { "habito".to_owned() } else { out }
}

/// Avalia se o dia conta como bem-sucedido na regra do Traker.
///
/// Conforme `HabitForm.tsx`, `HabitDetail.tsx`, `TodayView.tsx` e `queries.ts`,
/// no Traker tanto hábitos positivos quanto hábitos negativos (`is_negative`,
/// botão "Dia sem") registram uma linha em `completions` (`count >= 1`) quando
/// o usuário cumpriu/evitou o hábito naquele dia; dias congelados (`frozen`)
/// também preservam a sequência. `target_per_day` serve como meta visual de progresso.
pub fn is_day_successful(rule: &HabitRule, count: i32, frozen: bool) -> bool {
    let _ = (
        rule.target_per_week,
        rule.target_per_day,
        rule.schedule,
        rule.is_negative,
        rule.paused_at,
    );
    frozen || count > 0
}

/// Filtra o mapa de marcações pelas regras do hábito e une com as datas congeladas.
pub fn successful_dates(
    completions: &HashMap<Date, i32>,
    frozen_dates: &BTreeSet<Date>,
    rule: &HabitRule,
) -> BTreeSet<Date> {
    let mut out = BTreeSet::new();
    for (&date, &count) in completions {
        if is_day_successful(rule, count, false) {
            out.insert(date);
        }
    }
    for &date in frozen_dates {
        if is_day_successful(rule, 0, true) {
            out.insert(date);
        }
    }
    out
}

/// Calcula a sequência atual de dias agendados consecutivos até `today` (com janela de graça no próprio dia).
///
/// Quando `paused_at` está definido no passado ou hoje, o cálculo congela na data da pausa
/// para que dias pausados não quebrem a sequência.
pub fn calculate_current_streak(
    completed_or_frozen_dates: &BTreeSet<Date>,
    _target_per_week: i32,
    today: Date,
    schedule: i32,
    paused_at: Option<Date>,
) -> i32 {
    let effective_schedule = schedule & ALL_DAYS_SCHEDULE;
    if effective_schedule == 0 || completed_or_frozen_dates.is_empty() {
        return 0;
    }

    let effective_today = paused_at.map_or(today, |paused| today.min(paused));
    let mut cursor = latest_scheduled_date_at_or_before(effective_today, effective_schedule);

    // Graça até o fim do dia: se hoje é dia agendado e ainda não foi marcado, inicia do dia agendado anterior.
    if cursor == effective_today && !completed_or_frozen_dates.contains(&effective_today) {
        let prev = previous_scheduled_date(cursor, effective_schedule);
        if prev >= cursor || !completed_or_frozen_dates.contains(&prev) {
            return 0;
        }
        cursor = prev;
    }

    let mut streak = 0;
    while completed_or_frozen_dates.contains(&cursor) {
        streak += 1;
        let prev = previous_scheduled_date(cursor, effective_schedule);
        if prev >= cursor {
            break;
        }
        cursor = prev;
    }
    streak
}

/// Calcula a maior sequência histórica de dias agendados consecutivos marcados.
pub fn calculate_longest_streak(dates: &BTreeSet<Date>, _target_per_week: i32, schedule: i32) -> i32 {
    let effective_schedule = schedule & ALL_DAYS_SCHEDULE;
    if effective_schedule == 0 {
        return 0;
    }

    let mut longest = 0;
    let mut current = 0;
    let mut prev_scheduled: Option<Date> = None;

    for &date in dates {
        if !is_scheduled_on(effective_schedule, date) {
            continue;
        }
        if prev_scheduled.is_some_and(|prev| next_scheduled_date(prev, effective_schedule) == date) {
            current += 1;
        } else {
            current = 1;
        }
        if current > longest {
            longest = current;
        }
        prev_scheduled = Some(date);
    }

    longest
}

/// Helper conveniente que calcula a sequência atual diretamente de marcações + freezes + `HabitRule`.
pub fn current_streak_for_habit(
    completions: &HashMap<Date, i32>,
    frozen_dates: &BTreeSet<Date>,
    rule: &HabitRule,
    today: Date,
) -> i32 {
    let dates = successful_dates(completions, frozen_dates, rule);
    calculate_current_streak(&dates, rule.target_per_week, today, rule.schedule, rule.paused_at)
}

/// Helper conveniente que calcula o recorde histórico diretamente de marcações + freezes + `HabitRule`.
pub fn longest_streak_for_habit(
    completions: &HashMap<Date, i32>,
    frozen_dates: &BTreeSet<Date>,
    rule: &HabitRule,
) -> i32 {
    let dates = successful_dates(completions, frozen_dates, rule);
    calculate_longest_streak(&dates, rule.target_per_week, rule.schedule)
}

fn iso_week_monday(date: Date) -> Date {
    let offset = i64::from(date.weekday().to_monday_zero_offset());
    date.checked_sub(offset.days()).unwrap_or(date)
}

/// Número de semanas ISO consecutivas (segunda a domingo) que atingiram `target_per_week`.
///
/// Inclui janela de graça na semana corrente se ela ainda não atingiu a meta, desde que a anterior tenha batido.
pub fn calculate_weekly_goal_streak(dates: &BTreeSet<Date>, target_per_week: i32, today: Date) -> i32 {
    if target_per_week <= 0 || dates.is_empty() {
        return 0;
    }

    let mut counts: BTreeMap<Date, i32> = BTreeMap::new();
    for &date in dates {
        *counts.entry(iso_week_monday(date)).or_insert(0) += 1;
    }

    let this_week = iso_week_monday(today);
    let mut cursor = if counts.get(&this_week).copied().unwrap_or(0) >= target_per_week {
        this_week
    } else {
        let Ok(prev_week) = this_week.checked_sub(7.days()) else {
            return 0;
        };
        if counts.get(&prev_week).copied().unwrap_or(0) < target_per_week {
            return 0;
        }
        prev_week
    };

    let mut streak = 0;
    while counts.get(&cursor).copied().unwrap_or(0) >= target_per_week {
        streak += 1;
        let Ok(prev_week) = cursor.checked_sub(7.days()) else {
            break;
        };
        cursor = prev_week;
    }
    streak
}

/// Retorna o primeiro marco atingido ao avançar de `before` para `after`, se houver.
pub fn newly_reached_milestone(before: i32, after: i32) -> Option<i32> {
    MILESTONES
        .iter()
        .copied()
        .find(|&milestone| before < milestone && after >= milestone)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON_WED_FRI: i32 = 0b0101010;

    fn d(s: &str) -> Date {
        s.parse().expect("data válida")
    }

    fn set(items: &[&str]) -> BTreeSet<Date> {
        items.iter().map(|s| d(s)).collect()
    }

    #[test]
    fn slugify_habit_name_normalizes_and_falls_back() {
        assert_eq!(slugify_habit_name("Meditar"), "meditar");
        assert_eq!(slugify_habit_name("Beber Água! 💧"), "beber-agua");
        assert_eq!(slugify_habit_name("Não fumar (cigarro)"), "nao-fumar-cigarro");
        assert_eq!(
            slugify_habit_name("Café & Programação -- 30min"),
            "cafe-programacao-30min"
        );
        assert_eq!(slugify_habit_name("Éxercício físico"), "exercicio-fisico");
        assert_eq!(slugify_habit_name("A\u{0301}gua"), "agua");
        assert_eq!(slugify_habit_name("🧘‍♂️✨"), "habito");
        assert_eq!(slugify_habit_name("   ---   "), "habito");
        assert_eq!(slugify_habit_name(""), "habito");
    }

    #[test]
    fn is_day_successful_respects_positive_negative_and_freeze() {
        let pos = HabitRule::default();
        assert!(!is_day_successful(&pos, 0, false));
        assert!(is_day_successful(&pos, 1, false));
        assert!(is_day_successful(&pos, 0, true));

        let neg = HabitRule {
            is_negative: true,
            ..HabitRule::default()
        };
        // No Traker, hábito negativo marca "Dia sem" -> count >= 1 indica sucesso no dia.
        assert!(!is_day_successful(&neg, 0, false));
        assert!(is_day_successful(&neg, 1, false));
        assert!(is_day_successful(&neg, 0, true));
    }

    #[test]
    fn calculate_current_streak_daily_and_grace_cases() {
        assert_eq!(calculate_current_streak(&set(&[]), 7, d("2026-04-20"), 127, None), 0);
        assert_eq!(
            calculate_current_streak(&set(&["2026-04-20"]), 7, d("2026-04-20"), 127, None),
            1
        );
        assert_eq!(
            calculate_current_streak(
                &set(&["2026-04-18", "2026-04-19", "2026-04-20"]),
                7,
                d("2026-04-20"),
                127,
                None
            ),
            3
        );
        // Graça: hoje ausente, ontem marcado -> streak de 2
        assert_eq!(
            calculate_current_streak(&set(&["2026-04-18", "2026-04-19"]), 7, d("2026-04-20"), 127, None),
            2
        );
        // Ontem também ausente -> quebrado
        assert_eq!(
            calculate_current_streak(
                &set(&["2026-04-15", "2026-04-16", "2026-04-17"]),
                7,
                d("2026-04-20"),
                127,
                None
            ),
            0
        );
        // Lacuna antes dos 3 últimos dias
        assert_eq!(
            calculate_current_streak(
                &set(&["2026-04-10", "2026-04-18", "2026-04-19", "2026-04-20"]),
                7,
                d("2026-04-20"),
                127,
                None
            ),
            3
        );
    }

    #[test]
    fn calculate_current_streak_respects_schedule() {
        // Segunda marcada, terça (não agendada) sem marca -> 1
        assert_eq!(
            calculate_current_streak(&set(&["2026-04-20"]), 3, d("2026-04-21"), MON_WED_FRI, None),
            1
        );
        // Qua 15, Sex 17, Seg 20 -> 3
        assert_eq!(
            calculate_current_streak(
                &set(&["2026-04-15", "2026-04-17", "2026-04-20"]),
                3,
                d("2026-04-20"),
                MON_WED_FRI,
                None
            ),
            3
        );
        // Faltou qua 15 -> 2
        assert_eq!(
            calculate_current_streak(
                &set(&["2026-04-17", "2026-04-20"]),
                3,
                d("2026-04-20"),
                MON_WED_FRI,
                None
            ),
            2
        );
        // Bônus em dia não agendado (ter 21) não quebra nem soma além dos agendados
        assert_eq!(
            calculate_current_streak(
                &set(&["2026-04-20", "2026-04-21"]),
                3,
                d("2026-04-22"),
                MON_WED_FRI,
                None
            ),
            1
        );
    }

    #[test]
    fn calculate_current_streak_preserves_streak_when_paused() {
        let dates = set(&["2026-04-12", "2026-04-13", "2026-04-14"]);
        // Pausado em 2026-04-15; avaliando 5 dias depois -> preserva streak de 3.
        assert_eq!(
            calculate_current_streak(&dates, 7, d("2026-04-20"), 127, Some(d("2026-04-15"))),
            3
        );
        // Se também marcou no dia da pausa (2026-04-15) -> 4.
        let with_pause_day = set(&["2026-04-12", "2026-04-13", "2026-04-14", "2026-04-15"]);
        assert_eq!(
            calculate_current_streak(&with_pause_day, 7, d("2026-04-20"), 127, Some(d("2026-04-15"))),
            4
        );
        // Se já estava quebrado antes da pausa -> 0.
        assert_eq!(
            calculate_current_streak(
                &set(&["2026-04-10", "2026-04-11"]),
                7,
                d("2026-04-20"),
                127,
                Some(d("2026-04-15"))
            ),
            0
        );
    }

    #[test]
    fn current_streak_helper_integrates_completions_and_freezes() {
        let mut completions = HashMap::new();
        completions.insert(d("2026-04-17"), 1);
        completions.insert(d("2026-04-18"), 2);
        completions.insert(d("2026-04-20"), 1);

        let mut frozen = BTreeSet::new();
        frozen.insert(d("2026-04-19"));

        let rule = HabitRule::default();
        assert_eq!(
            current_streak_for_habit(&completions, &frozen, &rule, d("2026-04-20")),
            4
        );
        assert_eq!(longest_streak_for_habit(&completions, &frozen, &rule), 4);
    }

    #[test]
    fn calculate_longest_streak_daily_and_scheduled() {
        assert_eq!(calculate_longest_streak(&set(&[]), 7, 127), 0);
        assert_eq!(calculate_longest_streak(&set(&["2026-01-01"]), 7, 127), 1);

        let multi = set(&[
            "2026-01-01",
            "2026-01-02",
            "2026-01-03",
            "2026-01-10",
            "2026-01-11",
            "2026-02-01",
            "2026-02-02",
            "2026-02-03",
            "2026-02-04",
            "2026-02-05",
        ]);
        assert_eq!(calculate_longest_streak(&multi, 7, 127), 5);

        let month_boundary = set(&["2026-01-30", "2026-01-31", "2026-02-01", "2026-02-02"]);
        assert_eq!(calculate_longest_streak(&month_boundary, 7, 127), 4);

        let scheduled = set(&[
            "2026-04-06",
            "2026-04-08",
            "2026-04-10",
            "2026-04-15",
            "2026-04-17",
            "2026-04-20",
        ]);
        assert_eq!(calculate_longest_streak(&scheduled, 3, MON_WED_FRI), 3);

        // Bônus em terça não aumenta recorde
        assert_eq!(
            calculate_longest_streak(&set(&["2026-04-20", "2026-04-21"]), 3, MON_WED_FRI),
            1
        );
    }

    #[test]
    fn calculate_weekly_goal_streak_cases() {
        assert_eq!(calculate_weekly_goal_streak(&set(&[]), 3, d("2026-04-20")), 0);
        assert_eq!(
            calculate_weekly_goal_streak(&set(&["2026-04-20", "2026-04-22", "2026-04-24"]), 3, d("2026-04-20")),
            1
        );
        assert_eq!(
            calculate_weekly_goal_streak(
                &set(&[
                    "2026-04-06",
                    "2026-04-07",
                    "2026-04-08",
                    "2026-04-13",
                    "2026-04-14",
                    "2026-04-15",
                    "2026-04-20",
                    "2026-04-21",
                    "2026-04-22",
                ]),
                3,
                d("2026-04-20")
            ),
            3
        );
        // Graça na semana atual
        assert_eq!(
            calculate_weekly_goal_streak(
                &set(&["2026-04-13", "2026-04-14", "2026-04-15", "2026-04-20"]),
                3,
                d("2026-04-20")
            ),
            1
        );
        // Semana do meio falhou -> só 1
        assert_eq!(
            calculate_weekly_goal_streak(
                &set(&[
                    "2026-04-06",
                    "2026-04-07",
                    "2026-04-08",
                    "2026-04-13",
                    "2026-04-14",
                    "2026-04-20",
                    "2026-04-21",
                    "2026-04-22",
                ]),
                3,
                d("2026-04-20")
            ),
            1
        );
        // target = 7 com apenas 3 marcações
        assert_eq!(
            calculate_weekly_goal_streak(&set(&["2026-04-20", "2026-04-21", "2026-04-22"]), 7, d("2026-04-20")),
            0
        );
    }

    #[test]
    fn newly_reached_milestone_detects_crossings() {
        assert_eq!(newly_reached_milestone(6, 7), Some(7));
        assert_eq!(newly_reached_milestone(0, 3), Some(3));
        assert_eq!(newly_reached_milestone(29, 30), Some(30));
        assert_eq!(newly_reached_milestone(7, 8), None);
        assert_eq!(newly_reached_milestone(31, 40), None);
        assert_eq!(newly_reached_milestone(10, 5), None);
    }
}
