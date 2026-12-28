use super::{icons::Icon, *};
use crate::{
    dashboard::{Action, BANNER, Control, Dashboard, LIST_TOP, ROW, SLIDE, TIMELINE, TRANSPORT},
    runtime::unix_now,
};
use std::sync::Arc;
use std::time::Instant;
use zenlid_core::{
    Freshness, LimitAlertKind, LimitWindow, Meter, Notice, SessionNotice,
    tokens::{Totals, compact_number},
};

const LINE: u32 = 0x333337;
const SOFT: u32 = 0xcbcbd1;
const GOOD: u32 = 0x5fd38a;
const CRITICAL: u32 = 0xff5a4f;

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
        60..=1439 => format!("Resets in {}h {}m", minutes / 60, minutes % 60),
        _ => format!("Resets in {}d {}h", minutes / 1440, minutes / 60 % 24),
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
        Freshness::Fresh if meter.used_percent >= 90.0 => CRITICAL,
        Freshness::Fresh if meter.used_percent >= 70.0 => ACCENT,
        Freshness::Fresh => WHITE,
    };
    Some((format!("{}%", meter.used_percent.floor() as u8), color))
}
struct Announcement {
    title: String,
    detail: String,
    action: &'static str,
    tone: u32,
}
fn announcement(d: &Dashboard, notice: &Notice) -> Announcement {
    let (title, detail, action, tone) = match notice {
        Notice::Session(SessionNotice::Permission { session, tool }) => {
            let title = if *tool == Some(ClaudeTool::AskUserQuestion) {
                "Claude needs an answer"
            } else {
                "Claude needs permission"
            };
            let mut detail = format!("{} · {}", d.label(*session), request_label(*tool));
            if d.snapshot.waiting > 1 {
                detail += &format!(" · {} waiting", d.snapshot.waiting);
            }
            (title.into(), detail, "Review in Claude", ACCENT)
        }
        Notice::Session(SessionNotice::Done { session, seconds }) => (
            "Claude finished".into(),
            format!(
                "{} · {}m {:02}s",
                d.label(*session),
                seconds / 60,
                seconds % 60
            ),
            "View",
            GOOD,
        ),
        Notice::Session(SessionNotice::Failed { session }) => (
            "Claude stopped".into(),
            format!(
                "{} · {}",
                d.label(*session),
                d.sessions.failure(*session).unwrap_or("Claude error")
            ),
            "View",
            CRITICAL,
        ),
        Notice::Limit(a) => {
            let (action, tone) = match a.kind {
                LimitAlertKind::Reached(p) => {
                    (format!("at {p}%"), if p >= 90 { CRITICAL } else { ACCENT })
                }
                LimitAlertKind::Reset => ("reset".into(), GOOD),
            };
            (
                format!("{} limit {action}", window_name(&a.window)),
                remaining(d.meter(&a.window).and_then(|m| m.resets_at), unix_now()),
                "View",
                tone,
            )
        }
    };
    Announcement {
        title,
        detail,
        action,
        tone,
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
        let entered = d.fx.entered(v.now);
        // SAFETY: The brush belongs to this context. Its opacity scales everything drawn below.
        unsafe { self.brush.SetOpacity(entered) };
        match v.mode {
            NotchMode::Compact => self.live_compact(v, d),
            NotchMode::Notice => self.live_notice(d),
            _ => self.live_panel(v, d, entered),
        }
        // SAFETY: The brush is shared with the rest of the frame, which is always opaque.
        unsafe { self.brush.SetOpacity(1.0) };
    }
    /// Move everything that follows down. The horizontal offset stays with `shift_content`.
    fn lower_content(&self, y: f32) {
        let mut transform = Default::default();
        // SAFETY: The context fills the matrix before one translation is replaced.
        unsafe {
            self.target.GetTransform(&mut transform);
            transform.M32 = y;
            self.target.SetTransform(&transform);
        }
    }
    fn styled(&self, bounds: [f32; 4], text: &str, fill: u32, format: &IDWriteTextFormat) {
        self.draw_text_with_format(bounds, text, self.ink(fill), format, 1.0);
    }
    fn glow(&self, bounds: [f32; 4], radius: f32, level: f32) {
        if level > 0.0 {
            self.card_alpha(bounds, radius, SURFACE, level);
        }
    }
    fn live_notice(&self, d: &Dashboard) {
        let Some(notice) = &d.notice else {
            return;
        };
        let a = announcement(d, notice);
        self.draw_ring_with_style(34.0, 36.0, 12.0 / 5.5, a.tone, 0x414145, 2.76);
        self.styled(
            [60.0, 13.0, 344.0, 35.0],
            &a.title,
            WHITE,
            &self.notice_heading,
        );
        self.styled(
            [60.0, 37.0, 344.0, 54.0],
            &a.detail,
            MUTED,
            &self.notice_subtitle,
        );
        self.styled(
            [344.0, 21.0, 460.0, 51.0],
            a.action,
            ACCENT,
            &self.notice_action,
        );
    }
    fn live_panel(&mut self, v: &View<'_>, d: &Dashboard, entered: f32) {
        let footer = panel_footer_top(v.mode);
        let title = if !d.page_enabled(v.page) {
            "Zenlid".into()
        } else if v.page == Page::Music {
            "Music".into()
        } else if d.rows.is_empty() {
            "Agents".into()
        } else {
            format!(
                "Agents · {}{}",
                d.rows.len(),
                if d.snapshot.overflow { "+" } else { "" }
            )
        };
        self.styled(
            [20.0, 14.0, 180.0, 36.0],
            &title,
            WHITE,
            &self.notice_heading,
        );
        self.text([217.0, 16.0, 298.0, 34.0], &v.clock.date, SOFT, false);
        self.text([301.0, 16.0, 388.0, 34.0], &v.clock.time, WHITE, false);
        if d.page_enabled(Page::Music) && !d.audio.app.is_empty() {
            self.bars(d, 500.0, 25.0);
        }
        let left = v.content_left as f32 * 96.0 / v.dpi as f32;
        // SAFETY: This clip is nested inside the active draw batch and popped before the footer.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([0.0, 45.0, 540.0, footer]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        self.lower_content(d.moving_top(v.now) + 6.0 * (1.0 - entered));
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
        self.lower_content(0.0);
        // SAFETY: Balances the body clip above on the same device context.
        unsafe {
            self.target.PopAxisAlignedClip();
        }
        if d.banner()
            && let Some(notice) = &d.notice
        {
            let a = announcement(d, notice);
            // The page moves out of the way while the banner drops in from the header.
            let y = 46.0 - 8.0 * (1.0 - d.moving_top(v.now) / BANNER);
            let hot = d.fx.hover(Action::Banner(d.banner_id), v.now);
            self.card([18.0, y, 522.0, y + 34.0], 11.0, CARD);
            self.glow([18.0, y, 522.0, y + 34.0], 11.0, hot);
            self.card([31.0, y + 14.0, 37.0, y + 20.0], 3.0, a.tone);
            self.text([48.0, y + 8.0, 250.0, y + 26.0], &a.title, WHITE, false);
            self.styled(
                [250.0, y + 8.0, 490.0, y + 26.0],
                &a.detail,
                MUTED,
                &self.small_right,
            );
            self.icon(Icon::Right, [505.0, y + 17.0], 13.0, self.ink(MUTED), 1.0);
        }
        self.navigation(v, d, footer);
    }
    fn navigation(&self, v: &View<'_>, d: &Dashboard, y: f32) {
        let center = y + 18.0;
        if d.tabs().count() > 1 {
            for (icon, x) in [(Icon::Left, 34.0), (Icon::Right, 506.0)] {
                self.icon(icon, [x, center], 16.0, self.ink(MUTED), 1.0);
            }
        }
        let (left, width) = d.nav();
        self.card([left, y, left + width, y + 36.0], 18.0, CARD);
        for (i, page) in d.tabs().enumerate() {
            let x = left + 6.0 + 40.0 * i as f32;
            let (icon, accent) = match page {
                Page::Agents => (Icon::Agents, ACCENT),
                Page::Music => (Icon::Music, MUSIC),
            };
            let selected = page == v.page;
            let hot = d.fx.hover(Action::Page(page), v.now);
            self.glow(
                [x, y + 3.0, x + 36.0, y + 33.0],
                15.0,
                if selected { 1.0 } else { 0.6 * hot },
            );
            self.icon(
                icon,
                [x + 18.0, center],
                18.0,
                self.ink(if selected { accent } else { MUTED }),
                1.0,
            );
        }
        let right = left + width;
        self.card([right - 48.0, y + 9.0, right - 47.0, y + 27.0], 0.0, LINE);
        self.glow(
            [right - 42.0, y + 3.0, right - 6.0, y + 33.0],
            15.0,
            0.6 * d.fx.hover(Action::Settings, v.now),
        );
        self.icon(
            Icon::Settings,
            [right - 24.0, center],
            18.0,
            self.ink(MUTED),
            1.0,
        );
    }
    fn live_compact(&mut self, v: &View<'_>, d: &Dashboard) {
        let (id, f) = d.frame(v.now);
        if !d.audio.app.is_empty() && d.page_enabled(Page::Music) && d.paused.is_none() {
            self.cover(d, v.now, 12.0, 5.0, 22.0);
            self.bars(d, 41.0, 16.0);
            let m = &d.audio;
            self.text_alpha(
                [69.0, 7.0, 236.0, 29.0],
                if m.title.is_empty() { &m.app } else { &m.title },
                WHITE,
                false,
                d.fx.track(v.now),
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
            self.card_alpha([254.0, 9.0, 422.0, 30.0], 11.0, SURFACE, 0.52);
        }
        if count >= 2 {
            self.card_alpha([250.0, 6.0, 426.0, 28.0], 11.0, SURFACE, 0.78);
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
            11.0,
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
            // The position in the stack takes the room of the timer.
            let (status, c) = if count > 1 {
                let (status, c) = claude_state(r);
                (status.into(), c)
            } else {
                claude_status(r)
            };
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
            let hot = d.fx.hover(Action::Settings, v.now);
            self.card([184.0, 112.0, 356.0, 151.0], 12.0, CARD);
            self.glow([184.0, 112.0, 356.0, 151.0], 12.0, hot);
            self.centered_text([184.0, 112.0, 356.0, 151.0], "Open Settings", ACCENT, false);
        } else if page == Page::Music {
            self.music(v, d);
        } else {
            self.agents(v, d);
        }
    }
    fn session_card(&self, v: &View<'_>, d: &Dashboard) {
        // More sessions show as edges behind the front card.
        if d.rows.len() > 2 {
            self.card_alpha([34.0, 60.0, 506.0, 120.0], 15.0, SURFACE, 0.52);
        }
        if d.rows.len() > 1 {
            self.card_alpha([26.0, 55.0, 514.0, 115.0], 15.0, SURFACE, 0.78);
        }
        self.card([18.0, 50.0, 522.0, 110.0], 15.0, CARD);
        self.card([30.0, 62.0, 66.0, 98.0], 18.0, SURFACE);
        self.icon(Icon::Agents, [48.0, 80.0], 19.0, self.ink(ACCENT), 1.0);
        self.styled(
            [78.0, 58.0, 300.0, 80.0],
            "Claude Code",
            WHITE,
            &self.notice_heading,
        );
        let Some(row) = d.selected() else {
            self.styled(
                [78.0, 82.0, 460.0, 98.0],
                "Waiting for session activity",
                MUTED,
                &self.notice_subtitle,
            );
            return;
        };
        self.styled(
            [78.0, 82.0, 330.0, 98.0],
            &d.label(row.number),
            MUTED,
            &self.notice_subtitle,
        );
        let (status, color) = claude_state(row);
        let time = elapsed(row);
        let y = if time.is_some() { 58.0 } else { 69.0 };
        self.styled(
            [310.0, y, 474.0, y + 22.0],
            status,
            color,
            &self.notice_action,
        );
        if let Some(time) = time {
            self.styled([330.0, 81.0, 474.0, 99.0], &time, SOFT, &self.small_right);
        }
        self.pin(v, d, row.number, 80.0, 1.0);
    }
    fn pin(&self, v: &View<'_>, d: &Dashboard, id: u64, y: f32, rest: f32) {
        let hot = d.fx.hover(Action::Pin(id), v.now);
        let pinned = d.pin == Some(id);
        self.glow([486.0, y - 14.0, 514.0, y + 14.0], 14.0, hot);
        self.icon(
            Icon::Pin,
            [500.0, y],
            16.0,
            self.ink(if pinned { ACCENT } else { MUTED }),
            if pinned { 1.0 } else { rest.max(hot) },
        );
    }
    fn meter_bar(&self, [x, y, width]: [f32; 3], used: f64, color: u32, revealed: f32) {
        self.card([x, y, x + width, y + 4.0], 2.0, SURFACE);
        let fill = width * (used / 100.0).clamp(0.0, 1.0) as f32 * revealed;
        if fill >= 1.0 {
            self.card([x, y, x + fill.max(4.0), y + 4.0], 2.0, color);
        }
    }
    fn agents(&self, v: &View<'_>, d: &Dashboard) {
        self.session_card(v, d);
        let now = unix_now();
        let revealed = d.fx.revealed(v.now);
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
            let x = 24.0 + i as f32 * 126.0;
            if i > 0 {
                self.card([x - 10.0, 128.0, x - 9.0, 214.0], 0.0, LINE);
            }
            let line = |y, text: &str, color| {
                self.styled(
                    [x, y, x + 112.0, y + 17.0],
                    text,
                    color,
                    &self.notice_subtitle,
                );
            };
            let value = |text: &str, color| {
                self.styled([x, 143.0, x + 112.0, 168.0], text, color, &self.number);
            };
            line(126.0, title, MUTED);
            let tokens = amounts[i].map(|t| compact_number(t.tokens()));
            let cost = amounts[i]
                .filter(|_| d.config.claude.show_cost)
                .map(|t| t.cost_label())
                .unwrap_or_default();
            if i == 0 || i == 3 {
                match tokens {
                    Some(n) => value(&format!("{n} tok"), WHITE),
                    None => value("—", MUTED),
                }
                line(172.0, &cost, SOFT);
                continue;
            }
            let meter = d.meter(if i == 1 {
                &LimitWindow::FiveHour
            } else {
                &LimitWindow::Weekly
            });
            if let Some((text, color)) = percent(meter, now) {
                value(&format!("{text} used"), color);
                self.meter_bar(
                    [x, 173.0, 104.0],
                    meter.map_or(0.0, |m| m.used_percent),
                    color,
                    revealed,
                );
            } else {
                value("—", MUTED);
            }
            let end = meter.and_then(|m| m.resets_at);
            line(182.0, &remaining(end, now), SOFT);
            let detail = if i == 2 {
                end.and_then(local_reset).unwrap_or_default()
            } else {
                match tokens {
                    Some(n) if cost.is_empty() => format!("{n} tok"),
                    Some(n) => format!("{n} · {cost}"),
                    None => String::new(),
                }
            };
            line(199.0, &detail, MUTED);
        }
        let rows = d.visible_rows();
        for (i, item) in d
            .scopes()
            .map(Ok)
            .chain(d.others().map(Err))
            .skip(d.offset)
            .take(rows)
            .enumerate()
        {
            let y = LIST_TOP + i as f32 * ROW;
            self.card([24.0, y, 516.0, y + 1.0], 0.0, LINE);
            let top = y + 6.0;
            match item {
                Ok(m) => {
                    self.text(
                        [24.0, top, 236.0, top + 18.0],
                        &window_name(&m.window),
                        WHITE,
                        false,
                    );
                    if let Some((text, color)) = percent(Some(m), now) {
                        self.meter_bar([240.0, y + 13.0, 90.0], m.used_percent, color, revealed);
                        self.text([340.0, top, 384.0, top + 18.0], &text, color, false);
                    }
                    self.styled(
                        [384.0, top, 516.0, top + 18.0],
                        &remaining(m.resets_at, now),
                        MUTED,
                        &self.small_right,
                    );
                }
                Err(r) => self.agent_row(v, d, *r, y),
            }
        }
        let y = LIST_TOP + rows as f32 * ROW + 8.0;
        let updated = d.limits.meters.iter().map(|m| m.observed_at).max();
        let updated = match updated.map(|at| (now - at) / 60) {
            None => "No limit data".to_owned(),
            Some(minutes) if minutes < 1 => "Updated just now".into(),
            Some(minutes) => format!("Updated {minutes} min ago"),
        };
        let status = if !d.status.is_empty() {
            d.status
        } else if !d.limits.status.is_empty() {
            &d.limits.status
        } else {
            &updated
        };
        let paged = d.list_count() > rows;
        self.styled(
            [24.0, y, if paged { 206.0 } else { 340.0 }, y + 17.0],
            status,
            MUTED,
            &self.notice_subtitle,
        );
        if paged {
            self.centered_text(
                [240.0, y - 1.0, 316.0, y + 18.0],
                &format!("{}–{} of {}", d.offset + 1, d.offset + rows, d.list_count()),
                MUTED,
                false,
            );
            for (icon, x, end) in [
                (Icon::Left, 226.0, d.offset == 0),
                (Icon::Right, 330.0, d.offset + rows == d.list_count()),
            ] {
                let alpha = if end { 0.35 } else { 1.0 };
                self.icon(icon, [x, y + 8.5], 13.0, self.ink(WHITE), alpha);
            }
        }
        if d.config.claude.show_cost {
            self.styled(
                [350.0, y, 484.0, y + 17.0],
                "Estimate at API rates",
                MUTED,
                &self.small_right,
            );
        }
        let hot = d.fx.hover(Action::Refresh, v.now);
        self.glow([492.0, y - 4.5, 518.0, y + 21.5], 13.0, hot);
        self.icon(
            Icon::Refresh,
            [505.0, y + 8.5],
            15.0,
            self.ink(if hot > 0.5 { WHITE } else { MUTED }),
            1.0,
        );
        if let Some(Totals {
            input,
            output,
            cache_write,
            cache_read,
            ..
        }) = d.hover.and_then(|i| amounts.get(i).copied().flatten())
        {
            self.card([18.0, 218.0, 522.0, 252.0], 9.0, SURFACE);
            for (i, (name, count)) in [
                ("Input", input),
                ("Output", output),
                ("Cache write", cache_write),
                ("Cache read", cache_read),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 24.0 + i as f32 * 126.0;
                self.centered_text(
                    [x - 6.0, 219.0, x + 120.0, 251.0],
                    &format!("{name} {}", compact_number(count)),
                    WHITE,
                    false,
                );
            }
        }
    }
    fn agent_row(&self, v: &View<'_>, d: &Dashboard, r: zenlid_core::ClaudeRow, y: f32) {
        let hot = d.fx.hover(Action::Select(r.number), v.now);
        self.glow([18.0, y + 1.0, 522.0, y + ROW], 9.0, 0.7 * hot);
        let (status, color) = claude_state(r);
        self.draw_ring_with_style(33.0, y + 15.0, 1.0, color, 0x414145, 1.8);
        let top = y + 6.0;
        self.text(
            [50.0, top, 250.0, top + 18.0],
            &d.label(r.number),
            WHITE,
            false,
        );
        self.styled(
            [250.0, top, 408.0, top + 18.0],
            status,
            color,
            &self.small_right,
        );
        if let Some(time) = elapsed(r) {
            self.styled(
                [408.0, top, 474.0, top + 18.0],
                &time,
                SOFT,
                &self.small_right,
            );
        }
        self.pin(v, d, r.number, y + 15.0, 0.45);
    }
    fn music(&mut self, v: &View<'_>, d: &Dashboard) {
        let m = &d.audio;
        if m.app.is_empty() {
            self.card([252.0, 62.0, 288.0, 98.0], 18.0, CARD);
            self.icon(Icon::Music, [270.0, 80.0], 18.0, self.ink(MUTED), 1.0);
            let (title, hint) = if m.available {
                (
                    "Nothing playing",
                    "Play something in Spotify, a browser or another media app",
                )
            } else {
                ("Windows media unavailable", "Restart Zenlid to try again")
            };
            self.centered_text([18.0, 106.0, 522.0, 132.0], title, WHITE, true);
            self.centered_text([18.0, 133.0, 522.0, 155.0], hint, MUTED, false);
            return;
        }
        self.cover(d, v.now, 24.0, 49.0, 72.0);
        // A new track rises into place. The controls below never move.
        let fresh = d.fx.track(v.now);
        let y = 5.0 * (1.0 - fresh);
        self.text_alpha(
            [114.0, 49.0 + y, 516.0, 76.0 + y],
            if m.title.is_empty() { &m.app } else { &m.title },
            WHITE,
            true,
            fresh,
        );
        self.text_alpha(
            [114.0, 77.0 + y, 516.0, 95.0 + y],
            &m.artist,
            SOFT,
            false,
            fresh,
        );
        let action = |control| Action::Player(m.generation, control);
        let source = if m.sources > 1 {
            format!("{} · Switch source", m.app)
        } else {
            m.app.clone()
        };
        let switching = d.fx.hover(action(Control::Cycle), v.now);
        self.styled(
            [114.0, 101.0, 411.0, 118.0],
            &source,
            if switching > 0.5 { WHITE } else { MUSIC },
            &self.notice_subtitle,
        );
        if let Some(end) = m.duration.filter(|&end| end > 0.0) {
            let pos = d.seek.unwrap_or_else(|| m.position(v.now)).clamp(0.0, end);
            let x = TIMELINE.start + (TIMELINE.end - TIMELINE.start) * (pos / end) as f32;
            let ink = if m.can_seek { WHITE } else { MUTED };
            self.card([TIMELINE.start, 145.0, TIMELINE.end, 150.0], 2.5, SURFACE);
            if x - TIMELINE.start >= 1.0 {
                self.card([TIMELINE.start, 145.0, x, 150.0], 2.5, ink);
            }
            if m.can_seek {
                let grown = if d.seek.is_some() {
                    1.0
                } else {
                    d.fx.hover(action(Control::Seek), v.now)
                };
                let radius = 4.5 + 2.0 * grown;
                self.card(
                    [x - radius, 147.5 - radius, x + radius, 147.5 + radius],
                    radius,
                    ink,
                );
            }
            self.styled(
                [24.0, 139.0, 70.0, 156.0],
                &timecode(pos),
                SOFT,
                &self.notice_subtitle,
            );
            self.styled(
                [462.0, 139.0, 516.0, 156.0],
                &format!("−{}", timecode(end - pos)),
                SOFT,
                &self.small_right,
            );
        }
        for (control, x) in TRANSPORT {
            let enabled = d.control(control);
            // Players without these modes do not get a dead button.
            if !enabled && matches!(control, Control::Shuffle | Control::Repeat) {
                continue;
            }
            let hot = d.fx.hover(action(control), v.now);
            let down = v.down == Some(action(control));
            let center = [x, 193.0];
            let alpha = if enabled { 1.0 } else { 0.35 };
            if control == Control::Toggle {
                let radius = if down { 20.5 } else { 22.0 + hot };
                let bounds = [x - radius, 193.0 - radius, x + radius, 193.0 + radius];
                self.card_alpha(bounds, radius, WHITE, alpha);
                let (icon, x) = if m.playing {
                    (Icon::Pause, x)
                } else {
                    (Icon::Play, x - 0.8)
                };
                let ink = self.contrast.map_or(0, |c| c.background);
                self.icon(icon, [x, 193.0], 19.0, ink, 1.0);
                continue;
            }
            let (icon, active) = match control {
                Control::Shuffle => (Icon::Shuffle, m.shuffle == Some(true)),
                Control::Previous => (Icon::Previous, false),
                Control::Next => (Icon::Next, false),
                _ => match m.repeat.as_deref() {
                    Some("One") => (Icon::RepeatOne, true),
                    repeat => (Icon::Repeat, repeat == Some("All")),
                },
            };
            let side = matches!(control, Control::Shuffle | Control::Repeat);
            self.glow([x - 18.0, 175.0, x + 18.0, 211.0], 18.0, hot);
            let ink = if active {
                MUSIC
            } else if side {
                MUTED
            } else {
                WHITE
            };
            let size = if side { 18.0 } else { 22.0 } - if down { 2.0 } else { 0.0 };
            self.icon(icon, center, size, self.ink(ink), alpha);
            if active {
                // The mode stays readable without its color.
                self.card([x - 1.5, 206.0, x + 1.5, 209.0], 1.5, MUSIC);
            }
        }
        if let Some(volume) = m.volume {
            self.glow(
                [460.0, 177.0, 522.0, 209.0],
                16.0,
                d.fx.hover(action(Control::Mute), v.now),
            );
            let (icon, ink) = if m.muted {
                (Icon::Muted, MUSIC)
            } else {
                (Icon::Speaker, SOFT)
            };
            self.icon(icon, [475.0, 193.0], 18.0, self.ink(ink), 1.0);
            self.styled(
                [484.0, 184.5, 516.0, 201.5],
                &format!("{:.0}%", volume * 100.0),
                SOFT,
                &self.small_right,
            );
        }
    }
    fn bars(&self, d: &Dashboard, x: f32, y: f32) {
        // Loudness ripples from the middle bar outward.
        for (i, (age, scale)) in [(2, 5.0), (1, 7.0), (0, 8.5), (1, 6.0), (2, 4.0)]
            .into_iter()
            .enumerate()
        {
            let h = 1.25 + scale * d.levels[age];
            let x = x + i as f32 * 4.0;
            self.card([x, y - h, x + 2.5, y + h], 1.25, MUSIC);
        }
    }
    fn cover(&mut self, d: &Dashboard, now: Instant, x: f32, y: f32, edge: f32) {
        let radius = if edge < 40.0 { 5.0 } else { 9.0 };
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
            // SAFETY: The worker owns the checked, tightly packed BGRA buffer through the
            // synchronous copy. The brush retains the bitmap on the same device.
            self.artwork = unsafe {
                self.target
                    .CreateBitmap(
                        D2D_SIZE_U {
                            width: a.width,
                            height: a.height,
                        },
                        Some(a.bgra.as_ptr().cast()),
                        4 * a.width,
                        &props,
                    )
                    .and_then(|bitmap| self.target.CreateBitmapBrush(&bitmap, None, None))
            }
            .ok()
            .map(|brush| (a.clone(), brush));
        }
        let shown = self.artwork.as_ref().map_or(0.0, |_| d.fx.cover(now));
        if shown < 1.0 {
            self.card([x, y, x + edge, y + edge], radius, SURFACE);
            let icon = edge * if edge < 40.0 { 0.6 } else { 0.33 };
            let center = [x + edge / 2.0, y + edge / 2.0];
            self.icon(Icon::Music, center, icon, self.ink(MUSIC), 1.0 - shown);
        }
        if let Some((a, brush)) = &self.artwork {
            let scale = edge / a.width.max(a.height) as f32;
            let dx = (edge - scale * a.width as f32) / 2.0;
            let dy = (edge - scale * a.height as f32) / 2.0;
            let bounds = D2D1_ROUNDED_RECT {
                rect: rect([x + dx, y + dy, x + edge - dx, y + edge - dy]),
                radiusX: radius,
                radiusY: radius,
            };
            let mut transform = Default::default();
            // SAFETY: The brush belongs to this device and stays cached until after EndDraw.
            // Its transform maps bitmap pixels to the cover, before the context's own.
            unsafe {
                self.target.GetTransform(&mut transform);
                transform.M11 = scale;
                transform.M22 = scale;
                transform.M31 = x + dx;
                transform.M32 = y + dy;
                brush.SetTransform(&transform);
                brush.SetInterpolationMode1(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
                brush.SetOpacity(shown * self.brush.GetOpacity());
                self.target.FillRoundedRectangle(&bounds, brush);
            }
        }
    }
}
