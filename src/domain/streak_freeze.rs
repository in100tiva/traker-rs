//! Política pura de proteção de sequência (streak freeze) por mês local.

use laravel::time::civil::Date;
use serde::Serialize;

/// Cota mensal padrão para usuários gratuitos.
pub const FREE_TIER_QUOTA: i32 = 1;

/// Cota mensal para plano premium.
pub const PREMIUM_TIER_QUOTA: i32 = 3;

/// Resumo calculado da cota mensal de proteção.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FreezeQuota {
    pub total: i32,
    pub used: i32,
    pub remaining: i32,
    pub month_key: String,
}

/// Retorna a cota mensal total para o nível de assinatura (`"premium"` ou `"free"`).
pub fn quota_for(tier: &str) -> i32 {
    if tier.eq_ignore_ascii_case("premium") {
        PREMIUM_TIER_QUOTA
    } else {
        FREE_TIER_QUOTA
    }
}

/// Constrói o resumo completo de cota de freeze para um mês, garantindo `remaining >= 0`.
pub fn quota_summary(tier: &str, month_key: impl Into<String>, used: i32) -> FreezeQuota {
    let total = quota_for(tier);
    FreezeQuota {
        total,
        used,
        remaining: (total - used.max(0)).max(0),
        month_key: month_key.into(),
    }
}

/// Decide se vale oferecer proteção quando há lacuna de 1 dia: requer cota disponível e streak >= 3.
pub fn should_offer_freeze(remaining: i32, streak_before_gap: i32) -> bool {
    remaining > 0 && streak_before_gap >= 3
}

/// Formata a chave mensal `YYYY-MM` usada para contabilizar freezes.
pub fn month_key(date: Date) -> String {
    format!("{:04}-{:02}", date.year(), date.month())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_tiers_and_remaining_never_negative() {
        assert_eq!(quota_for("free"), FREE_TIER_QUOTA);
        assert_eq!(quota_for("premium"), PREMIUM_TIER_QUOTA);
        assert_eq!(quota_for("PREMIUM"), PREMIUM_TIER_QUOTA);

        let q_free = quota_summary("free", "2026-04", 0);
        assert_eq!(q_free.total, FREE_TIER_QUOTA);
        assert_eq!(q_free.remaining, 1);

        let q_prem = quota_summary("premium", "2026-04", 0);
        assert_eq!(q_prem.total, PREMIUM_TIER_QUOTA);
        assert_eq!(q_prem.remaining, 3);

        let q_used_1 = quota_summary("free", "2026-04", 1);
        assert_eq!(q_used_1.remaining, 0);

        let q_used_5 = quota_summary("free", "2026-04", 5);
        assert_eq!(q_used_5.remaining, 0);
    }

    #[test]
    fn should_offer_freeze_policy() {
        assert!(should_offer_freeze(1, 5));
        assert!(should_offer_freeze(1, 3));
        assert!(!should_offer_freeze(1, 2));
        assert!(!should_offer_freeze(0, 30));
    }

    #[test]
    fn month_key_formats_yyyy_mm() {
        let d1: Date = "2026-04-09".parse().expect("data válida");
        let d2: Date = "2026-12-31".parse().expect("data válida");
        assert_eq!(month_key(d1), "2026-04");
        assert_eq!(month_key(d2), "2026-12");
    }
}
