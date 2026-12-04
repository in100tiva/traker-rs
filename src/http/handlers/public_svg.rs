use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use sha2::{Digest, Sha256};

use crate::domain::aggregations;
use crate::http::handlers::dto::{compute_habit_stats, user_today};
use crate::models::{Completion, Freeze, Habit, User};

const CACHE_CONTROL: &str = "public, max-age=300, stale-while-revalidate=600";

#[laravel::query]
pub struct SvgThemeQuery {
    pub theme: Option<String>,
}

struct SvgPalette {
    bg: &'static str,
    surface: &'static str,
    border: &'static str,
    ink: &'static str,
    muted: &'static str,
    accent: &'static str,
    levels: [&'static str; 5],
}

fn palette(theme: Option<&str>) -> SvgPalette {
    let is_light = theme.map(str::trim).is_some_and(|t| t.eq_ignore_ascii_case("light"));

    if is_light {
        SvgPalette {
            bg: "#e7e7e5",
            surface: "#f3f3f1",
            border: "#c9cbc8",
            ink: "#0f1113",
            muted: "#5f656a",
            accent: "#c8523b",
            levels: ["#dadad6", "#e8b4a8", "#dd8976", "#cf6751", "#c8523b"],
        }
    } else {
        SvgPalette {
            bg: "#0f1113",
            surface: "#171a1e",
            border: "#2a2f36",
            ink: "#e7e7e5",
            muted: "#8c9296",
            accent: "#c8523b",
            levels: ["#1f242b", "#4f2722", "#7a362b", "#a64534", "#c8523b"],
        }
    }
}

pub async fn heatmap(
    Params(username): Params<String>,
    Query(query): Query<SvgThemeQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(user) = User::query()
        .filter(User::username.eq(&username))
        .first()
        .await?
        .filter(|u| u.is_public_profile)
    else {
        laravel::abort!(404);
    };

    let today = user_today(&user);
    let public_habits = Habit::query()
        .filter(Habit::user_id.eq(user.id))
        .filter(Habit::is_public.eq(true))
        .filter(Habit::archived_at.is_null())
        .get()
        .await?;

    let public_ids: HashSet<u64> = public_habits.iter().map(|h| h.id).collect();
    let completions = Completion::query()
        .filter(Completion::user_id.eq(user.id))
        .get()
        .await?;

    let mut counts_by_date: HashMap<Date, i32> = HashMap::new();
    let mut total_checks = 0i32;
    for c in completions {
        if c.count > 0
            && public_ids.contains(&c.habit_id)
            && let Ok(date) = c.date.parse::<Date>()
        {
            *counts_by_date.entry(date).or_insert(0) += 1;
            total_checks += 1;
        }
    }

    let cells = aggregations::build_heatmap_12_months(&counts_by_date, today);
    let pal = palette(query.theme.as_deref());
    let display_handle = format!("@{}", user.username.as_deref().unwrap_or(&user.name));
    let escaped_handle = escape_xml(&display_handle);

    let width = 684;
    let height = 148;
    let cell_size = 10;
    let gap = 2;
    let offset_x = 18;
    let offset_y = 44;

    let mut rects = String::new();
    for (idx, cell) in cells.iter().enumerate() {
        let week = idx / 7;
        let row = idx % 7;
        let x = offset_x + week * (cell_size + gap);
        let y = offset_y + row * (cell_size + gap);
        let fill = pal.levels[usize::from(cell.level).min(4)];
        let _ = writeln!(
            rects,
            r#"<rect x="{x}" y="{y}" width="{cell_size}" height="{cell_size}" rx="2" fill="{fill}"><title>{}: {}</title></rect>"#,
            cell.date, cell.count
        );
    }

    let habits_label = if public_habits.len() == 1 {
        "1 hábito público".to_owned()
    } else {
        format!("{} hábitos públicos", public_habits.len())
    };

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-label="Heatmap de {escaped_handle}">
  <rect x="0.5" y="0.5" width="{bw}" height="{bh}" rx="10" fill="{bg}" stroke="{border}"/>
  <text x="18" y="27" font-family="ui-sans-serif, system-ui, -apple-system, sans-serif" font-size="14" font-weight="700" fill="{ink}">{escaped_handle}</text>
  <text x="666" y="27" text-anchor="end" font-family="ui-monospace, SFMono-Regular, monospace" font-size="11" fill="{muted}">{habits_label} · {total_checks} marcações (12m)</text>
  {rects}
</svg>"##,
        bw = width - 1,
        bh = height - 1,
        bg = pal.bg,
        border = pal.border,
        ink = pal.ink,
        muted = pal.muted,
    );

    svg_response(&request, svg)
}

pub async fn habit(
    Params((username, slug_svg)): Params<(String, String)>,
    Query(query): Query<SvgThemeQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(slug) = slug_svg.strip_suffix(".svg") else {
        laravel::abort!(404);
    };

    let Some(user) = User::query()
        .filter(User::username.eq(&username))
        .first()
        .await?
        .filter(|u| u.is_public_profile)
    else {
        laravel::abort!(404);
    };

    let Some(habit) = Habit::query()
        .filter(Habit::user_id.eq(user.id))
        .filter(Habit::slug.eq(slug))
        .filter(Habit::is_public.eq(true))
        .filter(Habit::archived_at.is_null())
        .first()
        .await?
    else {
        laravel::abort!(404);
    };

    let today = user_today(&user);
    let completions = Completion::query()
        .filter(Completion::habit_id.eq(habit.id))
        .get()
        .await?;
    let freezes = Freeze::query().filter(Freeze::habit_id.eq(habit.id)).get().await?;

    let comp_refs: Vec<&Completion> = completions.iter().collect();
    let freeze_refs: Vec<&Freeze> = freezes.iter().collect();
    let (stats, idx) = compute_habit_stats(&habit, &comp_refs, &freeze_refs, today);

    let pal = palette(query.theme.as_deref());
    let title_raw = match habit.emoji.as_deref().filter(|e| !e.trim().is_empty()) {
        Some(emoji) => format!("{} {}", emoji.trim(), habit.name),
        None => habit.name.clone(),
    };
    let escaped_title = escape_xml(&title_raw);
    let escaped_user = escape_xml(user.username.as_deref().unwrap_or(&user.name));
    let accent = sanitize_hex_color(&habit.color).unwrap_or(pal.accent);
    let rate_pct = (stats.completion_rate_30d * 100.0).round() as i32;

    let mut mini_bars = String::new();
    let bar_days = 14usize;
    for i in 0..bar_days {
        let day = today.minus(((bar_days - 1 - i) as i64).days());
        let done = idx.successful.contains(&day);
        let fill = if done { accent } else { pal.levels[0] };
        let x = 20 + i * 16;
        let _ = writeln!(
            mini_bars,
            r#"<rect x="{x}" y="94" width="12" height="14" rx="3" fill="{fill}"><title>{day}</title></rect>"#
        );
    }

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="420" height="126" viewBox="0 0 420 126" role="img" aria-label="{escaped_title}">
  <rect x="0.5" y="0.5" width="419" height="125" rx="10" fill="{bg}" stroke="{border}"/>
  <rect x="20" y="16" width="4" height="22" rx="2" fill="{accent}"/>
  <text x="32" y="32" font-family="ui-sans-serif, system-ui, -apple-system, sans-serif" font-size="15" font-weight="700" fill="{ink}">{escaped_title}</text>
  <text x="400" y="32" text-anchor="end" font-family="ui-monospace, SFMono-Regular, monospace" font-size="11" fill="{muted}">@{escaped_user}</text>
  <rect x="20" y="50" width="120" height="32" rx="6" fill="{surface}"/>
  <text x="30" y="70" font-family="ui-sans-serif, system-ui, sans-serif" font-size="13" font-weight="700" fill="{accent}">🔥 {current}d atual</text>
  <rect x="150" y="50" width="120" height="32" rx="6" fill="{surface}"/>
  <text x="160" y="70" font-family="ui-sans-serif, system-ui, sans-serif" font-size="12" font-weight="600" fill="{ink}">Recorde: {longest}d</text>
  <rect x="280" y="50" width="120" height="32" rx="6" fill="{surface}"/>
  <text x="290" y="70" font-family="ui-sans-serif, system-ui, sans-serif" font-size="12" font-weight="600" fill="{ink}">30d: {rate_pct}%</text>
  {mini_bars}
  <text x="400" y="105" text-anchor="end" font-family="ui-monospace, SFMono-Regular, monospace" font-size="10" fill="{muted}">últimos 14 dias</text>
</svg>"##,
        bg = pal.bg,
        surface = pal.surface,
        border = pal.border,
        ink = pal.ink,
        muted = pal.muted,
        current = stats.current_streak,
        longest = stats.longest_streak,
    );

    svg_response(&request, svg)
}

fn svg_response(request: &Request, svg: String) -> laravel::Result<Response> {
    let hash16 = &hex::encode(Sha256::digest(svg.as_bytes()))[..16];
    let etag = format!("\"{hash16}\"");

    if let Some(if_none_match) = request.header("if-none-match")
        && etag_matches(if_none_match, hash16)
    {
        return Ok((StatusCode::NOT_MODIFIED, "")
            .with_headers([
                ("etag", etag.as_str()),
                ("cache-control", CACHE_CONTROL),
                ("x-content-type-options", "nosniff"),
            ])
            .into_response());
    }

    Ok(svg
        .with_headers([
            ("content-type", "image/svg+xml; charset=utf-8"),
            ("cache-control", CACHE_CONTROL),
            ("etag", etag.as_str()),
            ("x-content-type-options", "nosniff"),
        ])
        .into_response())
}

fn etag_matches(header: &str, hash16: &str) -> bool {
    header.split(',').any(|candidate| {
        let trimmed = candidate.trim();
        if trimmed == "*" {
            return true;
        }
        let without_weak = trimmed
            .strip_prefix("W/")
            .or_else(|| trimmed.strip_prefix("w/"))
            .unwrap_or(trimmed)
            .trim();
        let unquoted = without_weak.trim_matches('"');
        unquoted == hash16
    })
}

fn escape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn sanitize_hex_color(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let hex_part = trimmed.strip_prefix('#')?;
    if (hex_part.len() == 6 || hex_part.len() == 3) && hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(trimmed)
    } else {
        None
    }
}
