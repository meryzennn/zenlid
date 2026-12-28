use super::*;
use crate::{
    dashboard::{CONTROLS, Dashboard, LIST_TOP, ROW, SLIDE, TIMELINE},
    runtime::unix_now,
};
use std::sync::Arc;
use zenlid_core::{
    Freshness, LimitAlertKind, LimitWindow, Meter, Notice, SessionNotice,
    tokens::{Totals, compact_number},
};

fn window_name(window: &LimitWindow) -> String {
    match window {
        LimitWindow::FiveHour => "5-hour".into(),
        LimitWindow::Weekly => "Weekly".into(),
        LimitWindow::WeeklyScoped { model, surface } => format!(
            "Weekly · {} {}",
            model.as_deref().unwrap_or_default(),
            surface.as_deref().unwrap_or_default()
        ),
    }
}
fn remaining(reset: Option<i64>, now: i64) -> String {
    let Some(end) = reset else {
        return String::new();
    };
    if end <= now {
        return "Checking…".into();
    }
    let minutes = (end - now + 59) / 60;
    match minutes {
        0..=59 => format!("Resets in {minutes}m"),
        60..=1439 => format!("Resets {}h {}m", minutes / 60, minutes % 60),
        _ => format!("Resets {}d {}h", minutes / 1440, minutes / 60 % 24),
    }
}
fn local_reset(reset: i64) -> Option<String> {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx},
    };
    let ticks = u64::try_from(reset.checked_add(11_644_473_600)?)
        .ok()?
        .checked_mul(10_000_000)?;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // SAFETY: Each output is a distinct initialized value. Windows supplies the current zone.
    unsafe {
        FileTimeToSystemTime(&file, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut local).ok()?;
    }
    let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][local.wDayOfWeek as usize];
    Some(format!("{day} {:02}:{:02}", local.wHour, local.wMinute))
}
fn percent(m: Option<&Meter>, now: i64) -> Option<(String, u32)> {
    let meter = m?;
    let color = match meter.freshness(now) {
        Freshness::Expired | Freshness::Checking => return None,
        Freshness::Stale => MUTED,
        Freshness::Fresh if meter.used_percent >= 90.0 => 0xff5a4f,
        Freshness::Fresh if meter.used_percent >= 70.0 => ACCENT,
        Freshness::Fresh => WHITE,
    };
    Some((format!("{}%", meter.used_percent.floor() as u8), color))
}
fn announcement(d: &Dashboard, notice: &Notice) -> (String, String) {
    match notice {
        Notice::Session(SessionNotice::Permission { session, tool }) => {
            let label = d.label(*session);
            let title = if *tool == Some(ClaudeTool::AskUserQuestion) {
                "Needs an answer"
            } else {
                "Needs permission"
            };
            (
                format!("{title} · {label}"),
                format!("{} · 1 of {}", request_label(*tool), d.snapshot.waiting),
            )
        }
        Notice::Session(SessionNotice::Done { session, seconds }) => (
            format!("Done · {}", d.label(*session)),
            format!("Claude Code · {}m {:02}s", seconds / 60, seconds % 60),
        ),
        Notice::Session(SessionNotice::Failed { session }) => (
            format!("Stopped · {}", d.label(*session)),
            d.sessions
                .failure(*session)
                .unwrap_or("Claude error")
                .into(),
        ),
        Notice::Limit(a) => {
            let action = match a.kind {
                LimitAlertKind::Reached(p) => format!("at {p}%"),
                LimitAlertKind::Reset => "reset".into(),
            };
            (
                format!("{} limit {action}", window_name(&a.window)),
                remaining(d.meter(&a.window).and_then(|m| m.resets_at), unix_now()),
            )
        }
    }
}
fn timecode(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Renderer {
    pub(super) fn live(&mut self, v: &View<'_>, d: &Dashboard) {
        if self.artwork.as_ref().is_some_and(|(old, _)| {
            d.audio
                .artwork
                .as_ref()
                .is_none_or(|a| !Arc::ptr_eq(a, old))
        }) {
            self.artwork = None;
        }
        if v.mode == NotchMode::Compact {
            self.live_compact(v, d);
            return;
        }
        if v.mode == NotchMode::Notice {
            if let Some(n) = &d.notice {
                let (title, detail) = announcement(d, n);
                self.draw_ring_with_style(32.0, 36.0, 2.0, ACCENT, SURFACE, 2.5);
                self.draw_text_with_format(
                    [58.0, 12.0, 406.0, 37.0],
                    &title,
                    self.ink(WHITE),
                    &self.notice_heading,
                    1.0,
                );
                let detail = if matches!(n, Notice::Session(SessionNotice::Permission { .. })) {
                    format!("{detail} · Answer in Claude")
                } else {
                    detail
                };
                self.text([58.0, 38.0, 410.0, 62.0], &detail, MUTED, false);
                self.centered_text([408.0, 14.0, 469.0, 58.0], "Review", ACCENT, false);
            }
            return;
        }
        let footer = panel_footer_top(v.mode);
        let title = if !d.page_enabled(v.page) {
            "Zenlid".into()
        } else if v.page == Page::Music {
            "Music".into()
        } else {
            format!(
                "Agents  {}{}",
                d.rows.len(),
                if d.snapshot.overflow { "+" } else { "" }
            )
        };
        self.text([18.0, 10.0, 180.0, 41.0], &title, WHITE, true);
        self.text(
            [218.0, 16.0, 388.0, 40.0],
            &format!("{}   {}", v.clock.date, v.clock.time),
            MUTED,
            false,
        );
        if d.page_enabled(Page::Music) && !d.audio.app.is_empty() {
            self.bars(d, 491.0, 26.0);
        }
        let left = v.content_left as f32 * 96.0 / v.dpi as f32;
        // SAFETY: This clip is nested inside the active draw batch and popped before the footer.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([0.0, 45.0, 540.0, footer]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        if let Some((from, start)) = d.slide {
            let t = (v.now.saturating_duration_since(start).as_secs_f32() / SLIDE.as_secs_f32())
                .min(1.0);
            let dir = if d.tabs().next() == Some(from) {
                1.0
            } else {
                -1.0
            };
            let dx = 540.0 * dir * (1.0 - t).powi(3);
            self.shift_content(left + dx - 540.0 * dir);
            self.live_body(v, d, from);
            self.shift_content(left + dx);
        }
        self.live_body(v, d, v.page);
        self.shift_content(left);
        // SAFETY: Balances the body clip above on the same device context.
        unsafe {
            self.target.PopAxisAlignedClip();
        }
        if d.paused.is_none()
            && let Some(n) = &d.notice
        {
            let (title, detail) = announcement(d, n);
            self.card([18.0, 46.0, 522.0, 78.0], 9.0, SURFACE);
            self.text([28.0, 52.0, 273.0, 76.0], &title, ACCENT, false);
            self.text([278.0, 52.0, 512.0, 76.0], &detail, WHITE, false);
        }
        if d.tabs().count() > 1 {
            self.centered_text([16.0, footer, 52.0, footer + 36.0], "‹", WHITE, true);
            self.centered_text([488.0, footer, 524.0, footer + 36.0], "›", WHITE, true);
        }
        for (i, p) in d.tabs().enumerate() {
            let x = 182.0 + i as f32 * 88.0;
            let (label, c) = if p == Page::Music {
                ("Music", MUSIC)
            } else {
                ("Agents", ACCENT)
            };
            let bounds = [x, footer, x + 88.0, footer + 36.0];
            if p == v.page {
                self.card(bounds, 12.0, SURFACE);
            }
            self.centered_text(bounds, label, if p == v.page { c } else { MUTED }, false);
        }
        self.card([377.0, footer + 9.0, 378.0, footer + 27.0], 0.0, SURFACE);
        self.centered_text(
            [392.0, footer, 478.0, footer + 36.0],
            "⚙  Settings",
            WHITE,
            false,
        );
    }
    fn live_compact(&mut self, v: &View<'_>, d: &Dashboard) {
        let (id, f) = d.frame(v.now);
        if !d.audio.app.is_empty() && d.page_enabled(Page::Music) && d.paused.is_none() {
            self.cover(d, 12.0, 5.0, 22.0);
            self.bars(d, 41.0, 16.0);
            let m = &d.audio;
            self.text(
                [69.0, 7.0, 236.0, 29.0],
                if m.title.is_empty() { &m.app } else { &m.title },
                WHITE,
                false,
            );
        } else {
            let project = id
                .filter(|_| d.config.agents.show_project_names)
                .and_then(|n| d.sessions.project(n));
            self.text(
                [16.0, 7.0, 236.0, 29.0],
                project.unwrap_or(&v.clock.time),
                WHITE,
                false,
            );
        }
        if d.paused.is_some()
            || !d.status.is_empty()
            || !d.page_enabled(Page::Agents)
            || !d.connected
        {
            let label = if d.paused.is_some() {
                "Paused"
            } else if !d.status.is_empty() {
                d.status
            } else if !d.page_enabled(Page::Agents) {
                "Settings"
            } else if d.config.claude.enabled {
                "Connect Claude in Settings"
            } else {
                "Idle"
            };
            self.text([246.0, 7.0, 427.0, 28.0], label, MUTED, false);
            return;
        }
        let count = d.working_rows().count();
        if count >= 3 {
            self.card_alpha([254.0, 9.0, 422.0, 30.0], 7.0, SURFACE, 0.52);
        }
        if count >= 2 {
            self.card_alpha([250.0, 6.0, 426.0, 28.0], 7.0, SURFACE, 0.78);
        }
        let y = f.shift;
        let inset = 92.0 * (1.0 - f.scale);
        self.card_alpha(
            [
                246.0 + inset,
                4.0 + y,
                430.0 - inset,
                4.0 + y + 22.0 * f.scale,
            ],
            7.0,
            CARD,
            f.face_alpha,
        );
        let row = id.and_then(|i| d.row(i));
        let meter = match d.config.claude.right_side.as_str() {
            "weekly" => Some(("Week", LimitWindow::Weekly)),
            "five_hour" => Some(("5h", LimitWindow::FiveHour)),
            _ => None,
        };
        let (label, ink) = if row.is_some_and(|r| r.status == ClaudeStatus::Waiting) {
            ("Claude · Needs you".into(), ACCENT)
        } else if let Some((text, color)) = meter.and_then(|(name, w)| {
            percent(d.meter(&w), unix_now()).map(|(p, c)| (format!("Claude · {name} {p}"), c))
        }) {
            (text, color)
        } else if let Some(r) = row {
            let (status, c) = claude_status(r);
            (format!("Claude · {status}"), c)
        } else {
            ("Claude · Idle".into(), MUTED)
        };
        let pos = d.working_rows().position(|r| Some(r.number) == id);
        let index = if d.pin == id && id.is_some() {
            "Pin".into()
        } else if let Some(i) = pos.filter(|_| count > 1) {
            format!("{}/{count}", i + 1)
        } else {
            String::new()
        };
        let end = if index.is_empty() { 426.0 } else { 388.0 };
        self.text_alpha(
            [
                if d.working() { 273.0 } else { 255.0 },
                6.0 + y,
                end,
                27.0 + y,
            ],
            &label,
            ink,
            false,
            f.text_alpha,
        );
        self.text_alpha(
            [390.0, 6.0 + y, 430.0, 27.0 + y],
            &index,
            MUTED,
            false,
            f.text_alpha,
        );
    }
    fn live_body(&mut self, v: &View<'_>, d: &Dashboard, page: Page) {
        if !d.page_enabled(page) || (page == Page::Agents && !d.connected) {
            let message = if !d.status.is_empty() {
                d.status
            } else if !d.page_enabled(page) {
                "No pages enabled"
            } else if !d.config.claude.enabled {
                "Claude Code is disabled"
            } else {
                "Connect Claude Code to see sessions and limits"
            };
            self.centered_text([18.0, 63.0, 522.0, 102.0], message, WHITE, true);
            self.card([184.0, 112.0, 356.0, 151.0], 12.0, SURFACE);
            self.centered_text([184.0, 112.0, 356.0, 151.0], "Open Settings", ACCENT, false);
        } else if page == Page::Music {
            self.music(v, d);
        } else {
            self.agents(d);
        }
    }
    fn agents(&self, d: &Dashboard) {
        let footer = panel_footer_top(d.panel(Page::Agents));
        if let Some(row) = d.selected() {
            self.agent_row(d, row, 46.0, true);
        } else {
            self.text(
                [20.0, 52.0, 516.0, 77.0],
                "Claude Code · Waiting for session activity",
                MUTED,
                false,
            );
        }
        let now = unix_now();
        self.card([18.0, 83.0, 522.0, 174.0], 12.0, CARD);
        let session = d.front.and_then(|id| d.sessions.session_id(id));
        let amounts = [
            d.usage
                .session
                .filter(|_| session.is_some() && session == d.usage.session_id.as_deref()),
            d.usage.five_hour,
            None,
            d.usage.today,
        ];
        for (i, title) in ["This session", "5-hour limit", "Weekly limit", "Today"]
            .iter()
            .enumerate()
        {
            let x = 18.0 + i as f32 * 126.0;
            if i > 0 {
                self.card([x - 4.0, 96.0, x - 3.0, 161.0], 0.0, SURFACE);
            }
            let line =
                |y, t: &str, c, large| self.centered_text([x, y, x + 122.0, y + 22.0], t, c, large);
            line(88.0, title, MUTED, false);
            let tokens = amounts[i].map(|t| compact_number(t.tokens()));
            let cost = amounts[i]
                .filter(|_| d.config.claude.show_cost)
                .map(|t| t.cost_label())
                .unwrap_or_default();
            if i == 0 || i == 3 {
                line(
                    109.0,
                    &tokens.map_or_else(|| "—".into(), |s| format!("{s} tok")),
                    WHITE,
                    true,
                );
                line(132.0, &cost, MUTED, false);
            } else {
                let meter = d.meter(if i == 1 {
                    &LimitWindow::FiveHour
                } else {
                    &LimitWindow::Weekly
                });
                let (value, color) = percent(meter, now)
                    .map_or_else(|| ("—".into(), MUTED), |(s, c)| (format!("{s} used"), c));
                line(109.0, &value, color, true);
                let end = meter.and_then(|m| m.resets_at);
                let detail = if i == 2 {
                    end.and_then(local_reset).unwrap_or_default()
                } else if let Some(n) = tokens {
                    if cost.is_empty() {
                        format!("{n} tok")
                    } else {
                        format!("{n} · {cost}")
                    }
                } else {
                    String::new()
                };
                line(130.0, &detail, MUTED, false);
                line(149.0, &remaining(end, now), ACCENT, false);
            }
        }
        if d.list_count() > 0 {
            self.text(
                [21.0, 178.0, 408.0, 201.0],
                &format!(
                    "Sessions and limits   {}–{} of {}",
                    d.offset + 1,
                    (d.offset + 5).min(d.list_count()),
                    d.list_count()
                ),
                MUTED,
                false,
            );
            if d.list_count() > 5 {
                self.centered_text([426.0, 174.0, 474.0, 202.0], "Prev", WHITE, false);
                self.centered_text([474.0, 174.0, 522.0, 202.0], "Next", WHITE, false);
            }
            for (i, item) in d
                .scopes()
                .map(Ok)
                .chain(d.others().map(Err))
                .skip(d.offset)
                .take(5)
                .enumerate()
            {
                let y = LIST_TOP + i as f32 * ROW;
                match item {
                    Ok(m) => {
                        let (p, c) = percent(Some(m), now).unwrap_or_else(|| ("—".into(), MUTED));
                        self.text(
                            [24.0, y + 4.0, 296.0, y + 26.0],
                            &window_name(&m.window),
                            WHITE,
                            false,
                        );
                        self.text(
                            [306.0, y + 4.0, 522.0, y + 26.0],
                            &format!("{p}   {}", remaining(m.resets_at, now)),
                            c,
                            false,
                        );
                    }
                    Err(r) => self.agent_row(d, *r, y, false),
                }
            }
        }
        let updated = d
            .limits
            .meters
            .iter()
            .map(|m| m.observed_at)
            .max()
            .map_or_else(
                || "No limit data".to_owned(),
                |t| {
                    if now - t < 60 {
                        "Updated just now".into()
                    } else {
                        format!("Updated {} min ago", (now - t) / 60)
                    }
                },
            );
        let status = if !d.status.is_empty() {
            d.status
        } else if !d.limits.status.is_empty() {
            &d.limits.status
        } else {
            &updated
        };
        self.text([20.0, footer - 24.0, 222.0, footer], status, MUTED, false);
        if d.config.claude.show_cost {
            self.centered_text(
                [222.0, footer - 29.0, 444.0, footer],
                "API-price estimate, not your bill",
                MUTED,
                false,
            );
        }
        self.centered_text(
            [445.0, footer - 29.0, 522.0, footer],
            "Refresh",
            ACCENT,
            false,
        );
        if let Some(Totals {
            input,
            output,
            cache_write,
            cache_read,
            ..
        }) = d.hover.and_then(|i| amounts.get(i).copied().flatten())
        {
            self.card([20.0, 175.0, 520.0, 223.0], 9.0, SURFACE);
            self.centered_text(
                [20.0, 176.0, 520.0, 198.0],
                &format!("Input {input}   ·   Output {output}"),
                WHITE,
                false,
            );
            self.centered_text(
                [20.0, 198.0, 520.0, 220.0],
                &format!("Cache write {cache_write}   ·   Cache read {cache_read}"),
                WHITE,
                false,
            );
        }
    }
    fn agent_row(&self, d: &Dashboard, r: zenlid_core::ClaudeRow, y: f32, featured: bool) {
        let (status, c) = claude_status(r);
        let label = if featured {
            format!("Claude Code · {}", d.label(r.number))
        } else {
            d.label(r.number)
        };
        self.text(
            [24.0, y + 5.0, 268.0, y + 27.0],
            &label,
            if featured { ACCENT } else { WHITE },
            false,
        );
        self.text([272.0, y + 5.0, 449.0, y + 27.0], &status, c, false);
        self.centered_text(
            [450.0, y, 522.0, y + 28.0],
            if d.pin == Some(r.number) {
                "Unpin"
            } else {
                "Pin"
            },
            ACCENT,
            false,
        );
    }
    fn music(&mut self, v: &View<'_>, d: &Dashboard) {
        let m = &d.audio;
        if m.app.is_empty() {
            self.centered_text(
                [18.0, 92.0, 522.0, 169.0],
                if m.available {
                    "Nothing playing"
                } else {
                    "Windows media unavailable"
                },
                MUTED,
                true,
            );
            return;
        }
        self.cover(d, 22.0, 47.0, 72.0);
        self.text(
            [108.0, 46.0, 518.0, 75.0],
            if m.title.is_empty() { &m.app } else { &m.title },
            WHITE,
            true,
        );
        self.text([109.0, 76.0, 411.0, 97.0], &m.artist, MUTED, false);
        self.text(
            [109.0, 97.0, 411.0, 119.0],
            &format!(
                "{}{}",
                m.app,
                if m.sources > 1 {
                    "   ·   Switch source"
                } else {
                    ""
                }
            ),
            MUSIC,
            false,
        );
        let volume = m.volume.map_or_else(
            || "Volume —".into(),
            |f| {
                if m.muted {
                    "Unmute".into()
                } else {
                    format!("Mute  {:.0}%", f * 100.0)
                }
            },
        );
        self.centered_text(
            [416.0, 78.0, 520.0, 116.0],
            &volume,
            if m.volume.is_some() { WHITE } else { MUTED },
            false,
        );
        if let Some(end) = m.duration.filter(|&end| end > 0.0) {
            let pos = d.seek.unwrap_or_else(|| m.position(v.now)).clamp(0.0, end);
            let right = TIMELINE.start + (TIMELINE.end - TIMELINE.start) * (pos / end) as f32;
            self.card([24.0, 128.0, 516.0, 132.0], 2.0, SURFACE);
            if right > 24.0 {
                self.card(
                    [24.0, 128.0, right, 132.0],
                    2.0,
                    if m.can_seek { MUSIC } else { MUTED },
                );
            }
            self.text([24.0, 137.0, 130.0, 162.0], &timecode(pos), MUTED, false);
            self.centered_text(
                [436.0, 135.0, 520.0, 161.0],
                &format!("−{}", timecode(end - pos)),
                MUTED,
                false,
            );
        }
        for (i, control) in CONTROLS.into_iter().enumerate() {
            let left = 74.0 + 78.0 * i as f32;
            let label = [
                "Shuffle",
                "Previous",
                if m.playing { "Pause" } else { "Play" },
                "Next",
                match m.repeat.as_deref() {
                    Some("One") => "Repeat 1",
                    Some("All") => "Repeat all",
                    _ => "Repeat",
                },
            ][i];
            let active = (i == 0 && m.shuffle == Some(true))
                || (i == 4 && matches!(m.repeat.as_deref(), Some("One" | "All")));
            if i == 2 {
                self.card([left + 3.0, 169.0, left + 75.0, 210.0], 16.0, SURFACE);
            }
            self.centered_text(
                [left, 165.0, left + 78.0, 214.0],
                label,
                if !d.control(control) {
                    MUTED
                } else if active || i == 2 {
                    MUSIC
                } else {
                    WHITE
                },
                false,
            );
        }
    }
    fn bars(&self, d: &Dashboard, x: f32, y: f32) {
        for (i, scale) in [6.0, 10.0, 8.0, 5.0].into_iter().enumerate() {
            let h = 1.5 + scale * d.audio.peak;
            let x = x + i as f32 * 5.0;
            self.card([x, y - h, x + 3.0, y + h], 1.5, MUSIC);
        }
    }
    fn cover(&mut self, d: &Dashboard, x: f32, y: f32, edge: f32) {
        self.card([x, y, x + edge, y + edge], 5.0, SURFACE);
        if self.artwork.is_none()
            && let Some(a) = &d.audio.artwork
            && a.width > 0
            && a.height > 0
            && a.bgra.len() as u64 == u64::from(a.width) * u64::from(a.height) * 4
        {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            // SAFETY: The worker owns the checked, tightly packed BGRA buffer through the synchronous copy.
            if let Ok(bitmap) = unsafe {
                self.target.CreateBitmap(
                    D2D_SIZE_U {
                        width: a.width,
                        height: a.height,
                    },
                    Some(a.bgra.as_ptr().cast()),
                    4 * a.width,
                    &props,
                )
            } {
                self.artwork = Some((a.clone(), bitmap));
            }
        }
        if let Some((a, bitmap)) = &self.artwork {
            let scale = edge / a.width.max(a.height) as f32;
            let dx = (edge - scale * a.width as f32) / 2.0;
            let dy = (edge - scale * a.height as f32) / 2.0;
            let bounds = rect([x + dx, y + dy, x + edge - dx, y + edge - dy]);
            // SAFETY: The bitmap belongs to this device and remains cached until after EndDraw.
            unsafe {
                self.target.DrawBitmap(
                    bitmap,
                    Some(&bounds),
                    1.0,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                );
            }
        } else {
            self.page_icon(
                Page::Music,
                x + edge / 2.0 - 8.0,
                y + edge / 2.0 - 7.0,
                self.ink(MUSIC),
            );
        }
    }
}
