//! Motor puro de gamificação: XP, níveis não-lineares, títulos identitários e tiers de avatar.

use serde::Serialize;

/// XP base por conclusão de hábito.
pub const BASE_XP_PER_HABIT: i32 = 10;

/// Bônus adicional de XP por dia consecutivo na sequência anterior.
pub const STREAK_BONUS_STEP: i32 = 2;

/// Teto máximo do bônus de streak (atingido após 15 dias consecutivos).
pub const MAX_STREAK_BONUS: i32 = 30;

const BASE_GAP: f64 = 100.0;
const GROWTH: f64 = 1.4;
const DEFAULT_MAX_LEVEL: usize = 40;

/// Títulos identitários ordenados por nível mínimo.
pub const IDENTITY_TITLES: [(usize, &str); 10] = [
    (1, "Aprendiz"),
    (3, "Iniciante"),
    (5, "Em construção"),
    (8, "Constante"),
    (12, "Disciplinado"),
    (16, "Mente Calma"),
    (20, "Maratonista"),
    (25, "Forjado"),
    (30, "Mestre dos Hábitos"),
    (35, "Lenda Viva"),
];

/// Metadados visuais de evolução do avatar por tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvatarTier {
    pub min_level: usize,
    pub emoji: &'static str,
    pub color: &'static str,
    pub style: &'static str,
    pub seed: &'static str,
}

/// Tabela canônica de tiers de avatar alinhada com `frontend/src/lib/gamification.ts`.
pub const AVATAR_TIERS: [AvatarTier; 10] = [
    AvatarTier {
        min_level: 1,
        emoji: "🌱",
        color: "#a3e635",
        style: "thumbs",
        seed: "tier-1-aprendiz",
    },
    AvatarTier {
        min_level: 3,
        emoji: "🌿",
        color: "#65a30d",
        style: "thumbs",
        seed: "tier-2-iniciante",
    },
    AvatarTier {
        min_level: 5,
        emoji: "🌳",
        color: "#22c55e",
        style: "loreleiNeutral",
        seed: "tier-3-construcao",
    },
    AvatarTier {
        min_level: 8,
        emoji: "🌲",
        color: "#16a34a",
        style: "loreleiNeutral",
        seed: "tier-4-constante",
    },
    AvatarTier {
        min_level: 12,
        emoji: "🏔️",
        color: "#0ea5e9",
        style: "loreleiNeutral",
        seed: "tier-5-disciplinado",
    },
    AvatarTier {
        min_level: 16,
        emoji: "⛰️",
        color: "#3b82f6",
        style: "notionistsNeutral",
        seed: "tier-6-mente-calma",
    },
    AvatarTier {
        min_level: 20,
        emoji: "⭐",
        color: "#e8ff3a",
        style: "notionistsNeutral",
        seed: "tier-7-maratonista",
    },
    AvatarTier {
        min_level: 25,
        emoji: "🌟",
        color: "#f59e0b",
        style: "notionistsNeutral",
        seed: "tier-8-forjado",
    },
    AvatarTier {
        min_level: 30,
        emoji: "🔥",
        color: "#f97316",
        style: "notionistsNeutral",
        seed: "tier-9-mestre",
    },
    AvatarTier {
        min_level: 35,
        emoji: "🦅",
        color: "#a855f7",
        style: "notionistsNeutral",
        seed: "tier-10-lenda-viva",
    },
];

/// Estado calculado do nível atual do usuário a partir do total de XP.
///
/// `progress_pct` varia em `0.0..=1.0`, mantendo paridade exata com `gamification.ts` (`pct`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelInfo {
    pub level: usize,
    pub title: String,
    pub avatar_tier: String,
    pub total_xp: i64,
    pub current_level_xp: i64,
    pub next_level_xp: i64,
    pub xp_into_level: i64,
    pub xp_for_next_level: i64,
    pub progress_pct: f64,
}

/// XP concedido para uma marcação dado o streak anterior (`streak_before`).
pub fn xp_for_check(streak_before: i32) -> i32 {
    let bonus = (streak_before.max(0) * STREAK_BONUS_STEP).min(MAX_STREAK_BONUS);
    BASE_XP_PER_HABIT + bonus
}

/// XP concedido ao concluir um hábito dado `streak_after` (streak já incluindo o dia) e `count`.
pub fn xp_for_completion(streak_after: i32, count: i32) -> i32 {
    if count <= 0 {
        return 0;
    }
    let streak_before = (streak_after - 1).max(0);
    xp_for_check(streak_before)
}

/// XP concedido na primeira vez que um marco de sequência é atingido.
pub fn xp_for_milestone(days: i32) -> i32 {
    match days {
        3 => 25,
        7 => 75,
        14 => 150,
        30 => 400,
        60 => 900,
        100 => 1800,
        180 => 3600,
        365 => 8000,
        730 => 20000,
        _ => 0,
    }
}

/// Gera os limiares cumulativos de XP até `max_level` com arredondamento cumulativo a cada nível.
pub fn level_thresholds(max_level: usize) -> Vec<i64> {
    if max_level == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(max_level);
    out.push(0);
    let mut gap = BASE_GAP;
    for lvl in 2..=max_level {
        let prev = out[lvl - 2] as f64;
        out.push((prev + gap).round() as i64);
        gap *= GROWTH;
    }
    out
}

/// Retorna o título identitário correspondente a `level`.
pub fn title_for_level(level: usize) -> &'static str {
    let mut chosen = IDENTITY_TITLES[0].1;
    for &(min_level, title) in &IDENTITY_TITLES {
        if level >= min_level {
            chosen = title;
        }
    }
    chosen
}

/// Retorna os metadados do tier de avatar correspondente a `level`.
pub fn avatar_for_level(level: usize) -> &'static AvatarTier {
    let mut chosen = &AVATAR_TIERS[0];
    for tier in &AVATAR_TIERS {
        if level >= tier.min_level {
            chosen = tier;
        }
    }
    chosen
}

/// Calcula o nível e o progresso completo a partir do XP total acumulado.
pub fn level_from_xp(total_xp: i64) -> LevelInfo {
    let thresholds = level_thresholds(DEFAULT_MAX_LEVEL);
    let mut level = 1;
    for (idx, &threshold) in thresholds.iter().enumerate() {
        if total_xp >= threshold {
            level = idx + 1;
        } else {
            break;
        }
    }

    let current_level_xp = thresholds.get(level - 1).copied().unwrap_or(0);
    let next_level_xp = thresholds.get(level).copied().unwrap_or_else(|| {
        let top = *thresholds.last().unwrap_or(&0) as f64;
        (top + BASE_GAP * GROWTH.powi(level as i32)).round() as i64
    });

    let xp_into_level = (total_xp - current_level_xp).max(0);
    let xp_for_next_level = (next_level_xp - current_level_xp).max(1);
    let progress_pct = (xp_into_level as f64 / xp_for_next_level as f64).clamp(0.0, 1.0);

    LevelInfo {
        level,
        title: title_for_level(level).to_owned(),
        avatar_tier: avatar_for_level(level).seed.to_owned(),
        total_xp,
        current_level_xp,
        next_level_xp,
        xp_into_level,
        xp_for_next_level,
        progress_pct,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn xp_per_completion_and_check_match_cap() {
        assert_eq!(xp_for_check(0), 10);
        assert_eq!(xp_for_check(1), 12);
        assert_eq!(xp_for_check(5), 20);
        assert_eq!(xp_for_check(15), 40);
        assert_eq!(xp_for_check(30), 40);

        // streak_after = streak_before + 1
        assert_eq!(xp_for_completion(1, 1), 10);
        assert_eq!(xp_for_completion(2, 1), 12);
        assert_eq!(xp_for_completion(6, 1), 20);
        assert_eq!(xp_for_completion(16, 1), 40);
        assert_eq!(xp_for_completion(31, 1), 40);
        assert_eq!(xp_for_completion(5, 0), 0);
    }

    #[test]
    fn xp_for_milestone_returns_known_grants() {
        assert_eq!(xp_for_milestone(2), 0);
        assert_eq!(xp_for_milestone(8), 0);
        assert_eq!(xp_for_milestone(3), 25);
        assert_eq!(xp_for_milestone(7), 75);
        assert_eq!(xp_for_milestone(14), 150);
        assert_eq!(xp_for_milestone(30), 400);
        assert_eq!(xp_for_milestone(60), 900);
        assert_eq!(xp_for_milestone(100), 1800);
        assert_eq!(xp_for_milestone(180), 3600);
        assert_eq!(xp_for_milestone(365), 8000);
        assert_eq!(xp_for_milestone(730), 20000);
    }

    #[test]
    fn level_curve_grows_non_linearly_and_matches_cumulative_rounding() {
        let thresholds = level_thresholds(40);
        assert_eq!(thresholds.len(), 40);
        assert_eq!(thresholds[0], 0);
        assert_eq!(thresholds[1], 100);
        assert_eq!(thresholds[2], 240);
        assert_eq!(thresholds[3], 436);
        assert_eq!(thresholds[4], 710);
        assert_eq!(thresholds[5], 1094);

        let gaps: Vec<i64> = thresholds.windows(2).map(|w| w[1] - w[0]).collect();
        for w in gaps.windows(2) {
            assert!(w[1] > w[0]);
        }

        let start = level_from_xp(0);
        assert_eq!(start.level, 1);
        assert_eq!(start.progress_pct, 0.0);
        assert_eq!(start.title, "Aprendiz");
        assert_eq!(start.avatar_tier, "tier-1-aprendiz");

        let t1 = thresholds[1];
        let t2 = thresholds[2];
        let halfway = t1 + (t2 - t1) / 2;
        let info = level_from_xp(halfway);
        assert_eq!(info.level, 2);
        assert!(info.progress_pct > 0.4);
        assert!(info.progress_pct < 0.6);
    }

    #[test]
    fn identity_titles_and_avatars_cover_all_levels() {
        let mut seen = HashSet::new();
        for &(_, title) in &IDENTITY_TITLES {
            assert!(seen.insert(title));
        }

        for level in 1..=40 {
            assert!(!title_for_level(level).is_empty());
        }

        assert_eq!(avatar_for_level(1).emoji, "🌱");
        assert_eq!(avatar_for_level(20).emoji, "⭐");
        assert_eq!(avatar_for_level(35).emoji, "🦅");
        assert_eq!(avatar_for_level(99).emoji, "🦅");
    }

    #[test]
    fn level_info_serializes_to_camel_case_json() {
        let info = level_from_xp(150);
        let json = serde_json::to_string(&info).expect("serializa LevelInfo");
        assert!(json.contains("\"avatarTier\":\"tier-1-aprendiz\""));
        assert!(json.contains("\"totalXp\":150"));
        assert!(json.contains("\"currentLevelXp\":100"));
        assert!(json.contains("\"nextLevelXp\":240"));
        assert!(json.contains("\"xpIntoLevel\":50"));
        assert!(json.contains("\"xpForNextLevel\":140"));
        assert!(json.contains("\"progressPct\":"));
    }
}
