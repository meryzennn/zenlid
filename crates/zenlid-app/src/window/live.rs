use super::*;
use crate::render::menu::Entry;
use crate::{
    dashboard::{
        ClipAction, DRAFT, MixAction, SLIDE, TIMELINE, TODO_ROW, TODO_ROWS, TODO_TOP, Tile,
        TimerControl, TodoAction,
    },
    media::MediaCommand,
    mixer::Scope,
    render::STOPS,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, ReleaseCapture, SetCapture,
    UnregisterHotKey,
};
use zenlid_core::{
    battery::Battery,
    icons::Icon,
    timer::{Mode, Typed},
};

const BENCHMARK: PCWSTR = w!("Zenlid.Benchmark");
/// Our number for the combination of keys that takes a screenshot.
pub(super) const SHOT_KEY: i32 = 1;

impl Preview {
    pub(super) fn benchmark(self) -> bool {
        matches!(
            self,
            Self::BenchmarkIdle | Self::BenchmarkWorking | Self::BenchmarkPanel
        )
    }
    pub(super) fn fixed(self) -> bool {
        matches!(self, Self::Idle | Self::Music) || self.benchmark()
    }
}
impl Notch {
    pub(super) fn send(&self, cmd: Command) {
        if let Some(d) = &self.dashboard {
            d.borrow().send(cmd);
        }
    }
    pub(super) fn update_live(&self, hwnd: HWND, drain: bool) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        let (layout, notice, welcome, capturing) = {
            let mut d = cell.borrow_mut();
            let old = (
                d.config.display.scale,
                d.config.display.offset_top,
                d.pill(),
                d.config.general.hide_in_fullscreen,
                d.config.display.hours.clone(),
            );
            let toured = d.tour.is_some();
            if drain && !d.drain(self.listening.get()) {
                return Ok(());
            }
            let welcome = !toured && d.tour.is_some();
            d.saving = match d.config.display.power_saving.as_str() {
                "on" => true,
                "off" => false,
                _ => super::on_battery(),
            };
            self.page.set(d.page(self.page.get()));
            d.update(
                Instant::now(),
                self.mode.get(),
                // A notice that nobody can see yet keeps its full time.
                self.tracking_mouse.get() || !self.listening.get(),
                self.animate.get() && !self.hidden.get(),
            );
            let notice = (d.notice.is_some() && d.paused.is_none()).then_some(d.banner_id);
            (
                old != (
                    d.config.display.scale,
                    d.config.display.offset_top,
                    d.pill(),
                    d.config.general.hide_in_fullscreen,
                    d.config.display.hours.clone(),
                ),
                notice,
                welcome,
                d.capturing,
            )
        };
        self.leave_pictures(hwnd, capturing);
        if drain {
            self.listen_for_keys(hwnd);
        }
        if welcome {
            // Someone who starts with a maximized window has to see it as well.
            self.update_visibility(hwnd)?;
        }
        if let Some(id) = notice {
            self.peek_notice(hwnd, id, Instant::now())?;
        } else {
            self.auto_notice.set(None);
            let hud = cell.borrow().hud_until();
            if let Some(until) = hud {
                self.peek_hud(hwnd, until)?;
            }
        }
        if let Some(renderer) = self.renderer.borrow().as_ref() {
            let fit = renderer.fit(&cell.borrow(), &self.clock.borrow());
            let glide = !self.hidden.get() && self.mode.get().is_wide();
            cell.borrow_mut().refit(fit, Instant::now(), glide);
        }
        let target = if self.mode.get().is_panel() {
            self.panel_mode()
        } else {
            self.resting_mode()
        };
        if target != self.mode.get() {
            self.change_mode(hwnd, target)?;
            // The new height can leave the pointer outside, and no message follows for that.
            self.refresh_hover(hwnd, pointer_inside(hwnd));
        }
        if layout {
            self.refresh_layout(hwnd)?;
            self.refresh_clock(hwnd);
        }
        self.watch_system();
        let mode = self.mode.get();
        if self.typing()
            && (self.hidden.get() || !mode.is_panel() || self.page.get() != self.typed_page())
        {
            self.stop_typing(hwnd);
        }
        cell.borrow_mut().follow(
            Instant::now(),
            !self.hidden.get() && mode.is_panel() && self.page.get() == Page::Music,
            !self.hidden.get() && mode.is_wide(),
        );
        let page = self.page.get();
        let moods = cell.borrow().config.display.moods;
        let touring = cell.borrow().tour.is_some();
        let waves = moods && mode == NotchMode::Notice && !cell.borrow().notice_rests();
        let moves = !self.hidden.get()
            && (moods || touring || matches!(page, Page::Weather | Page::System))
            && (mode.is_panel() || waves);
        cell.borrow_mut()
            .play(Instant::now(), moves.then_some(page));
        if !self.hidden.get() {
            // SAFETY: The live window is owned by the current message loop.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        if !self.in_use() {
            cell.borrow_mut().install_update();
        }
        self.refresh_idle(hwnd)
    }
    pub(super) fn live_animation(&self) -> bool {
        self.dashboard.as_ref().is_some_and(|cell| {
            let d = cell.borrow();
            d.rotation.is_some()
                || d.slide.is_some()
                || d.fx.active()
                || self.farewell.get().is_some()
        })
    }
    pub(super) fn live_frame(&self, hwnd: HWND, now: Instant) -> Result<()> {
        if !self.live_animation() {
            return Ok(());
        }
        if let Some(cell) = &self.dashboard {
            let mut d = cell.borrow_mut();
            d.fx.settle(now);
            if d.slide
                .is_some_and(|(_, start)| now.duration_since(start) >= SLIDE)
            {
                d.slide = None;
            }
            if d.rotation.is_some_and(|(_, start)| {
                now.duration_since(start)
                    >= Duration::from_millis(d.config.agents.transition_ms.into())
            }) {
                d.rotation = None;
            }
        }
        self.update_live(hwnd, false)
    }
    pub(super) fn mark_workload(&self, hwnd: HWND, ring: bool) -> Result<()> {
        if !self.preview.benchmark() {
            return Ok(());
        }
        if self.hidden.get() {
            // SAFETY: This is the numeric workload property on our live window.
            unsafe {
                let _ = RemovePropW(hwnd, BENCHMARK);
            }
            return Ok(());
        }
        let active = self
            .dashboard
            .as_ref()
            .is_some_and(|d| d.borrow().working());
        let id = match (self.preview, self.mode.get(), active, ring) {
            (Preview::BenchmarkIdle, NotchMode::Fitted(_), false, false) => 1,
            (Preview::BenchmarkWorking, NotchMode::Fitted(_), true, true) => 2,
            (Preview::BenchmarkPanel, NotchMode::Panel(_), _, _) => 3,
            _ => 0,
        };
        // SAFETY: Property data is a numeric workload code, never a dereferenced pointer.
        unsafe {
            if id == 0 {
                let _ = RemovePropW(hwnd, BENCHMARK);
            } else {
                SetPropW(
                    hwnd,
                    BENCHMARK,
                    Some(HANDLE(std::ptr::without_provenance_mut(id))),
                )?;
            }
        }
        Ok(())
    }
    /// Files can change while the shelf is out of sight.
    pub(super) fn inspect_shelf(&self) {
        if let Some(cell) = &self.dashboard
            && self.page.get() == Page::Shelf
        {
            cell.borrow().inspect();
        }
    }
    pub(super) fn watch_system(&self) {
        if let Some(cell) = &self.dashboard {
            cell.borrow_mut().watch(
                !self.hidden.get() && self.mode.get().is_panel() && self.page.get() == Page::System,
            );
            let touring = cell.borrow().tour.is_some();
            let open = !self.hidden.get() && !touring && self.mode.get().is_panel();
            let page = self.page.get();
            let mut d = cell.borrow_mut();
            d.listen(match page {
                Page::Sound if open => Some(Scope::Apps),
                Page::Control if open => Some(Scope::Device),
                _ => None,
            });
            d.steer(open && page == Page::Control);
        }
    }
    /// Asks Windows for the shortcut of a screenshot, and gives back an old one. Windows then
    /// tells about that combination only, and about no other key.
    fn listen_for_keys(&self, hwnd: HWND) {
        let Some(cell) = self
            .dashboard
            .as_ref()
            .filter(|_| self.preview == Preview::Live)
        else {
            return;
        };
        let wanted = {
            let d = cell.borrow();
            let text = d.config.capture.shortcut.as_deref();
            text.filter(|_| d.page_enabled(Page::Capture))
                .and_then(Shortcut::parse)
        };
        if self.shortcut.get() == wanted {
            return;
        }
        // SAFETY: The live window belongs to this thread, and the number is only used here.
        unsafe {
            if self.shortcut.take().is_some() {
                let _ = UnregisterHotKey(Some(hwnd), SHOT_KEY);
            }
            let Some(keys) = wanted else { return };
            let held = [
                (keys.ctrl, MOD_CONTROL),
                (keys.alt, MOD_ALT),
                (keys.shift, MOD_SHIFT),
            ];
            let held = held.into_iter().filter(|(on, _)| *on);
            let held = held.fold(MOD_NOREPEAT, |all, (_, one)| all | one);
            // Another program can have it. Zenlid asks again with the next news.
            if RegisterHotKey(Some(hwnd), SHOT_KEY, held, keys.key.into()).is_ok() {
                self.shortcut.set(wanted);
            }
        }
    }
    /// The charger came or went, or the charge has changed.
    pub(super) fn read_battery(&self, hwnd: HWND) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        let battery = super::power()
            .and_then(|p| Battery::read(p.ACLineStatus, p.BatteryFlag, p.BatteryLifePercent));
        let visible = self.listening.get();
        let changed = cell.borrow_mut().charge(battery, visible, Instant::now());
        // Power saving can depend on the charger as well.
        if changed {
            self.update_live(hwnd, false)?;
        }
        Ok(())
    }
    /// Keeps the notch out of a screenshot while one is taken.
    fn leave_pictures(&self, hwnd: HWND, unseen: bool) {
        if self.unseen.get() != unseen {
            let affinity = if unseen {
                WDA_EXCLUDEFROMCAPTURE
            } else {
                WDA_NONE
            };
            // SAFETY: The live window belongs to this thread. Without this, the notch is in the
            // picture, which is no reason to give up. Coming back is tried again.
            if unsafe { SetWindowDisplayAffinity(hwnd, affinity) }.is_ok() {
                self.unseen.set(unseen);
            }
        }
    }
    pub(super) fn navigate(&self, hwnd: HWND, page: Page) -> Result<()> {
        let mut turned = false;
        if let Some(cell) = &self.dashboard {
            let mut d = cell.borrow_mut();
            // The button for all pages also leads back from there.
            let page = match (page, self.page.get()) {
                (Page::All, Page::All) => self.before.get(),
                (Page::All, old) => {
                    self.before.set(old);
                    page
                }
                _ => page,
            };
            let old = self.page.replace(d.page(page));
            turned = old != self.page.get() && self.mode.get().is_panel();
            if turned && self.animate.get() {
                d.slide = Some((old, Instant::now()));
            }
            d.hover = None;
        }
        if turned {
            self.inspect_shelf();
        }
        self.change_mode(hwnd, self.panel_mode())?;
        self.update_live(hwnd, false)
    }
    pub(super) fn live_action(&self, hwnd: HWND, action: Action) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        // Whatever comes next takes the typed time as it is.
        if action != Action::Timer(TimerControl::Type) && cell.borrow().entry.is_some() {
            self.stop_typing(hwnd);
        }
        match action {
            Action::Page(page) | Action::Turn(page) => return self.navigate(hwnd, page),
            Action::Detail(detail) => cell.borrow_mut().show_detail(detail, Instant::now()),
            Action::Limits(all) => cell.borrow_mut().show_limits(all, Instant::now()),
            Action::Open(id) => {
                if let Some(id) = id {
                    let mut d = cell.borrow_mut();
                    if d.row(id).is_none() {
                        return Ok(());
                    }
                    d.front = Some(id);
                }
                return self.navigate(hwnd, Page::Agents);
            }
            Action::Banner(id) => {
                let now = Instant::now();
                let page = cell.borrow_mut().view_banner(id, now);
                if let Some(page) = page {
                    if self.peek.get().automatic() {
                        self.advance_peek(hwnd, true, now)?;
                    }
                    return self.navigate(hwnd, page);
                }
                return Ok(());
            }
            Action::Todo(TodoAction::Write) => self.start_typing(hwnd),
            Action::Todo(action) => cell.borrow_mut().todo_control(action, Instant::now()),
            Action::Timer(TimerControl::Type) => {
                self.start_typing(hwnd);
                let mut d = cell.borrow_mut();
                if d.typing.is_some() {
                    let minutes = d.timer.mode() == Mode::Focus;
                    d.entry.get_or_insert_with(|| Typed::new(minutes));
                }
            }
            Action::Timer(control) => cell.borrow_mut().timer_control(control),
            Action::Span(span) => cell.borrow_mut().show_span(span, Instant::now()),
            Action::Gauge(part) => cell.borrow_mut().system.switch(part),
            Action::Shelf(ShelfAction::Item(id)) => self.click_item(id),
            Action::Shelf(action) => cell.borrow_mut().shelf_control(action),
            Action::Clip(ClipAction::Copy(id)) => self.take_clip(hwnd, id),
            Action::Clip(action) => cell.borrow_mut().clip_control(action, Instant::now()),
            Action::Usage(host, index) => {
                cell.borrow_mut().show_usage(host, index, Instant::now());
            }
            Action::Select(id) => {
                let mut d = cell.borrow_mut();
                d.select(id, false);
                d.show_detail(true, Instant::now());
            }
            Action::Pin(id) => cell.borrow_mut().select(id, true),
            Action::List(steps) => cell.borrow_mut().list_step(steps),
            Action::Refresh => cell.borrow_mut().refresh(Instant::now()),
            Action::Settings => self.send(Command::Settings),
            Action::Tour(tour) => {
                cell.borrow_mut().tour_control(tour, Instant::now());
                if cell.borrow().tour.is_none() {
                    self.update_visibility(hwnd)?;
                    self.change_mode(hwnd, self.resting_mode())?;
                }
            }
            Action::Lyrics => cell.borrow_mut().toggle_lyrics(),
            Action::Line(g, line) => cell.borrow().sing_from(g, line),

            Action::Player(g, c) => cell.borrow().player(g, c),
            Action::Volume | Action::Mix(MixAction::Level(_)) | Action::Light(_) => {}
            Action::Tile(Tile::Lock) => {
                // SAFETY: Windows only takes the request here, and locks a moment later.
                if unsafe { LockWorkStation() }.is_ok() {
                    // Nobody looks at the open page behind the lock.
                    return self.change_mode(hwnd, self.resting_mode());
                }
            }
            Action::Tile(tile) => cell.borrow_mut().flip(tile),
            Action::Mix(action) => cell.borrow_mut().mix_control(action),
            Action::Shot(what) => {
                self.leave_pictures(hwnd, true);
                cell.borrow_mut().capture(what);
            }
            Action::ShowShot | Action::ShotFile => {
                let d = cell.borrow();
                if let Some(saved) = d.saved_shot() {
                    let path = saved.path.clone();
                    d.send(if action == Action::ShowShot {
                        Command::Reveal(path)
                    } else {
                        Command::Open(path)
                    });
                }
            }
        }
        self.update_live(hwnd, false)
    }
    pub(super) fn seeking(&self) -> bool {
        matches!(
            self.pressed.get(),
            Some((Target::Live(Action::Player(_, Control::Seek)), _))
        )
    }
    pub(super) fn volume_adjusting(&self) -> bool {
        matches!(
            self.pressed.get(),
            Some((
                Target::Live(Action::Volume | Action::Mix(MixAction::Level(_)) | Action::Light(_)),
                _
            ))
        )
    }
    pub(super) fn press_live(&self, hwnd: HWND, l: LPARAM) -> Result<()> {
        if self.seeking() || self.volume_adjusting() {
            // SAFETY: Capture is scoped to a pointer drag on our own live window.
            unsafe {
                let _ = SetCapture(hwnd);
            }
            return self.live_pointer(hwnd, l);
        }
        if self.holding() {
            self.hold_item(hwnd, l);
        }
        // Show the pressed control.
        self.update_live(hwnd, false)
    }
    pub(super) fn release_seek(&self, hwnd: HWND, l: LPARAM) -> Result<()> {
        self.live_pointer(hwnd, l)?;
        if let Some((Target::Live(Action::Player(g, Control::Seek)), _)) = self.pressed.take()
            && let Some(cell) = &self.dashboard
        {
            let mut d = cell.borrow_mut();
            if let Some(seconds) = d.seek.take()
                && d.audio.generation == g
                && d.control(Control::Seek)
            {
                d.send(Command::Media(g, MediaCommand::Seek(seconds)));
            }
        }
        // SAFETY: The press has ended and no state is borrowed across capture notifications.
        unsafe {
            let _ = ReleaseCapture();
        }
        self.refresh_hover(hwnd, pointer_inside(hwnd));
        self.update_live(hwnd, false)
    }

    pub(super) fn release_volume(&self, hwnd: HWND, l: LPARAM) -> Result<()> {
        self.live_pointer(hwnd, l)?;
        self.pressed.set(None);
        if let Some(cell) = &self.dashboard {
            let mut d = cell.borrow_mut();
            (d.volume_drag, d.mix_drag, d.light_drag) = (None, None, None);
        }
        // SAFETY: The press has ended and no state is borrowed across capture notifications.
        unsafe {
            let _ = ReleaseCapture();
        }
        self.refresh_hover(hwnd, pointer_inside(hwnd));
        self.update_live(hwnd, false)
    }
    pub(super) fn live_pointer(&self, hwnd: HWND, l: LPARAM) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        let (x, y) = self.content_point(l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
        self.pointer_y.set(y);
        let mut d = cell.borrow_mut();
        let hover = (self.mode.get().is_panel()
            && self.page.get() == Page::Agents
            && d.showing_detail()
            && !d.plain_detail()
            && !d.overview()
            && (118.0..200.0).contains(&(y - d.top()))
            && (18.0..522.0).contains(&x))
        .then_some(((x - 18.0) / 126.0) as usize);
        let mut repaint = d.hover != hover;
        d.hover = hover;
        let hot = self
            .mode
            .get()
            .is_panel()
            .then(|| d.target(self.mode.get(), self.page.get(), x, y))
            .flatten();
        repaint |= d.fx.point_at(hot, Instant::now());
        let mode = self.mode.get();
        let near = mode.is_panel() && y >= panel_footer_top(mode) - 8.0;
        repaint |= d.fx.reach(near, Instant::now());
        if self.seeking()
            && let Some(end) = d.audio.seek_duration()
        {
            d.seek = Some(
                f64::from(((x - TIMELINE.start) / (TIMELINE.end - TIMELINE.start)).clamp(0.0, 1.0))
                    * end,
            );
            repaint = true;
        } else if let Some((Target::Live(Action::Mix(MixAction::Level(channel))), _)) =
            self.pressed.get()
        {
            d.mix_to(self.page.get(), channel, x);
            repaint = true;
        } else if let Some((Target::Live(Action::Light(key)), _)) = self.pressed.get() {
            d.light_to(key, x);
            repaint = true;
        } else if self.volume_adjusting() && d.audio.volume.is_some() {
            d.set_volume_from_x(x);
            repaint = true;
        }
        drop(d);
        // Back over the content, the panel takes the height of its page.
        repaint |= mode.is_panel() && self.panel_mode() != mode;
        if repaint {
            self.update_live(hwnd, false)?;
        }
        Ok(())
    }
    pub(super) fn live_scroll(
        &self,
        hwnd: HWND,
        x: f32,
        y: f32,
        delta: i32,
        previous: Option<WheelGesture>,
        now: Instant,
    ) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        let mode = self.mode.get();
        let touring = mode.is_panel() && cell.borrow().tour.is_some();
        let target = if touring {
            WheelTarget::Tabs
        } else if mode.is_panel() && cell.borrow().over_volume(self.page.get(), x, y) {
            WheelTarget::Volume
        } else if mode.is_panel() && cell.borrow().mix_wheels(self.page.get(), x, y) {
            WheelTarget::Mixer
        } else if mode.is_panel() && cell.borrow().over_list(self.page.get(), y) {
            WheelTarget::ClaudePages
        } else if mode.is_panel()
            && self.page.get() == Page::Timer
            && cell.borrow().timer.mode() == Mode::Countdown
            && (90.0..200.0).contains(&(y - cell.borrow().top()))
        {
            WheelTarget::Timer
        } else if mode.is_panel() && self.page.get() == Page::Shelf && cell.borrow().shelf_wheels(y)
        {
            WheelTarget::Shelf
        } else if mode.is_panel()
            && self.page.get() == Page::Tasks
            && x < DRAFT[2]
            && (TODO_TOP..TODO_TOP + TODO_ROW * TODO_ROWS as f32)
                .contains(&(y - cell.borrow().top()))
            && cell.borrow().todo.tasks().len() > TODO_ROWS
        {
            WheelTarget::Tasks
        } else if mode.is_panel() && cell.borrow().over_words(self.page.get(), y) {
            WheelTarget::Words
        } else if mode.is_wide() && x >= cell.borrow().fit.split {
            WheelTarget::Sessions
        } else if mode.is_panel() {
            WheelTarget::Tabs
        } else {
            return Ok(());
        };
        let (gesture, steps) = WheelGesture::advance(previous, target, delta, now);
        self.wheel.set(Some(gesture));
        if steps == 0 {
            return Ok(());
        }
        if touring {
            // The last stop only ends with a click.
            let mut d = cell.borrow_mut();
            let ends = d.tour.is_some_and(|(stop, _)| stop + 1 == STOPS.len()) && steps > 0;
            if !ends {
                d.show_tour(steps.signum(), now);
            }
            drop(d);
            return self.update_live(hwnd, false);
        }
        match target {
            WheelTarget::Volume => {
                let d = cell.borrow();
                if d.audio.volume.is_some() {
                    d.send(Command::Media(
                        d.audio.generation,
                        MediaCommand::Volume(-0.05 * steps as f32),
                    ));
                }
            }
            WheelTarget::Mixer => {
                cell.borrow_mut().mix_wheel(self.page.get(), x, y, steps);
            }
            WheelTarget::ClaudePages => cell.borrow_mut().list_step(steps),
            WheelTarget::Timer if self.typing() => {}
            WheelTarget::Timer => cell.borrow_mut().timer_control(TimerControl::Step(-steps)),
            WheelTarget::Words => cell.borrow_mut().words_scroll(steps.saturating_neg(), now),
            WheelTarget::Shelf => cell.borrow_mut().shelf_wheel(steps, now),
            WheelTarget::Tasks => cell.borrow_mut().todo_wheel(steps, now),
            WheelTarget::Sessions => cell.borrow_mut().step(steps, now, false),
            WheelTarget::Tabs => {
                let next = cell.borrow().neighbor(self.page.get(), steps);
                if let Some(page) = next {
                    return self.navigate(hwnd, page);
                }
            }
        }
        self.update_live(hwnd, false)
    }
    pub(super) fn tray(&self, hwnd: HWND, event: u32) -> Result<()> {
        if !matches!(event, WM_LBUTTONUP | WM_RBUTTONUP) {
            return Ok(());
        }
        // SAFETY: The user clicked our tray icon. Foreground lets the menu close on an
        // outside click and lets Settings come to the front.
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        if event == WM_RBUTTONUP {
            return self.menu(hwnd);
        }
        self.send(Command::Settings);
        Ok(())
    }
    /// Opens the tour, wherever the notch is now.
    pub(super) fn guide(&self, hwnd: HWND) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        {
            let mut d = cell.borrow_mut();
            (d.tour, d.paused) = (None, None);
            d.show_tour(0, Instant::now());
        }
        self.update_visibility(hwnd)?;
        self.wake(hwnd)?;
        self.change_mode(hwnd, self.panel_mode())?;
        self.update_live(hwnd, false)
    }
    pub(super) fn menu(&self, hwnd: HWND) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        let paused = cell.borrow().paused.is_some();
        let locked = self.locked();
        let lock = if locked {
            ("Unlock", Icon::Unlock)
        } else {
            ("Lock", Icon::Lock)
        };
        let pause = if paused {
            ("Resume", Icon::Play)
        } else {
            ("Pause for 1 hour", Icon::Pause)
        };
        let items = [
            ("Settings", Icon::Settings),
            lock,
            ("Show the tour", Icon::Zenlid),
            pause,
            ("Quit", Icon::Power),
        ];
        let entry = |(label, icon)| Entry {
            label,
            icon,
            enabled: true,
        };
        match self.popup(hwnd, &items.map(entry))? {
            1 => self.send(Command::Settings),
            2 => {
                let mut d = cell.borrow_mut();
                d.config.general.locked = !locked;
                d.send(Command::Lock(!locked));
            }
            3 => return self.guide(hwnd),
            4 => {
                let mut d = cell.borrow_mut();
                d.paused = (!paused).then(|| Instant::now() + Duration::from_secs(3600));
                d.cancel_motion();
            }
            // SAFETY: This menu belongs to the window on this thread; state borrows ended above.
            5 => return unsafe { DestroyWindow(hwnd) },
            _ => {}
        }
        self.refresh_hover(hwnd, pointer_inside(hwnd));
        self.update_live(hwnd, false)
    }
}
