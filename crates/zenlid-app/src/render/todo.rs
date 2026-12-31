//! The To-do page: a line to type in, the list, and a ring that fills up with the mascot in it.

use super::{
    icons::Icon,
    r#type::Anchor::{Middle, Start},
    weather::chance,
    *,
};
use crate::dashboard::{
    Action, DRAFT, Dashboard, TODO_CLEAR, TODO_ROW, TODO_ROWS, TODO_TOP, TodoAction,
};
use std::{f32::consts::TAU, time::Instant};
use zenlid_core::todo::Task;

pub(super) const TASKS: u32 = 0x5fd38a;
const LIST: [f32; 4] = [
    19.0,
    TODO_TOP,
    375.0,
    TODO_TOP + TODO_ROW * TODO_ROWS as f32,
];
const SIDE: [f32; 4] = [385.0, 49.0, 521.0, 270.0];
const RING: [f32; 2] = [453.0, 112.0];
const PAPER: [u32; 6] = [0xff9f45, 0x5fd38a, 0x5ab8ff, 0xff7ab2, 0xffd166, 0xa78bfa];

/// Smooth progress from 0 to 1 between two moments in seconds.
fn between(t: f32, from: f32, to: f32) -> f32 {
    let t = ((t - from) / (to - from)).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

impl Renderer {
    pub(super) fn todo(&self, v: &View<'_>, d: &Dashboard) {
        // Without a running picture, everything is where it belongs.
        let still = d.scene_fps().is_none();
        let since = |at: Option<Instant>| {
            at.filter(|_| !still)
                .map_or(9.0, |at| v.now.saturating_duration_since(at).as_secs_f32())
        };
        self.draft(v, d, since(d.typing));

        let tasks = d.todo.tasks();
        // SAFETY: The clip is nested in the active draw batch and popped below.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([LIST[0], LIST[1] - 3.0, LIST[2], LIST[3]]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        if let Some((task, y, at)) = &d.flow.gone {
            let t = since(Some(*at));
            let left = between(t, 0.0, 0.3);
            self.nudge(70.0 * left, 0.0);
            self.faded(1.0 - left, |s| s.task(v, d, task, *y, 9.0));
            self.nudge(-70.0 * left, 0.0);
        }
        let mut burst = None;
        for (index, task) in tasks.iter().enumerate() {
            let y = d.todo_place(index, task.id, v.now);
            if y < LIST[1] - TODO_ROW || y > LIST[3] {
                continue;
            }
            let marked = d.flow.marked.filter(|(id, _)| *id == task.id);
            let t = since(marked.map(|(_, at)| at));
            self.task(v, d, task, y, t);
            if marked.is_some() && task.done.is_some() && t < 1.0 {
                burst = Some(([38.0, y + 17.0], t));
            }
        }
        // SAFETY: Balances the clip above.
        unsafe { self.target.PopAxisAlignedClip() };
        if tasks.is_empty() {
            let (title, hint) = ("Nothing to do", "Click above and type your first task.");
            let x = (LIST[0] + LIST[2]) / 2.0;
            self.icon(Icon::Tasks, [x, 145.0], 30.0, self.ink(TASKS), 0.9);
            self.write([x, 186.0], 340.0, title, (15.0, 650, WHITE), Middle);
            self.write([x, 206.0], 340.0, hint, (12.0, 500, MUTED), Middle);
        } else if tasks.len() > TODO_ROWS {
            let part = |n: usize| (LIST[3] - LIST[1]) * n as f32 / tasks.len() as f32;
            let top = LIST[1] + part(d.todo_offset);
            self.card([377.5, top, 380.5, top + part(TODO_ROWS)], 1.5, MUTED);
        }
        self.count(v, d, since(d.flow.cheer));
        if let Some((at, t)) = burst {
            self.confetti(at, t, 12, 46.0);
        }
        let cheer = since(d.flow.cheer);
        if cheer < 1.6 {
            self.confetti(RING, cheer / 1.5, 34, 120.0);
        }
    }

    /// The line for a new task. It only has the keyboard after a click.
    fn draft(&self, v: &View<'_>, d: &Dashboard, idle: f32) {
        let [l, t, r, b] = DRAFT;
        self.card(DRAFT, 12.0, CARD);
        let hot = |action| d.fx.hover(Action::Todo(action), v.now);
        self.glow(DRAFT, hot(TodoAction::Write) * 0.6);
        let y = (t + b) / 2.0;
        let text = d.draft.text();
        let ready = !text.trim().is_empty();
        let typing = d.typing.is_some();
        if typing {
            // SAFETY: The current batch and brush belong to this context.
            unsafe {
                let frame = D2D1_ROUNDED_RECT {
                    rect: rect([l + 0.75, t + 0.75, r - 0.75, b - 0.75]),
                    radiusX: 12.0,
                    radiusY: 12.0,
                };
                self.brush.SetColor(&color(self.ink(TASKS)));
                self.target
                    .DrawRoundedRectangle(&frame, &self.brush, 1.5, None);
            }
        }
        let plus = [l + 19.0, y];
        if ready {
            let grow = 9.0 + hot(TodoAction::Add);
            let disc = [plus[0] - grow, y - grow, plus[0] + grow, y + grow];
            self.fill_card(disc, grow, self.ink(TASKS), 1.0);
        }
        let ink = if ready {
            0x08150d | SOLID
        } else {
            self.ink(TASKS)
        };
        for [dx, dy] in [[4.5, 0.0], [0.0, 4.5]] {
            let (from, to) = ([plus[0] - dx, y - dy], [plus[0] + dx, y + dy]);
            self.streak(from, to, 1.8, ink, 1.0);
        }
        let left = l + 38.0;
        let room = r - 12.0 - left;
        let style = |ink| (13.5, 500, ink);
        if text.is_empty() {
            let hint = if typing {
                "Type a task, then press Enter"
            } else {
                "Add a task…"
            };
            self.write([left, y + 4.7], room, hint, style(MUTED), Start);
        }
        if text.is_empty() && !typing {
            return;
        }
        // A long line moves to the left, so that the caret stays in sight.
        let caret = self.fonts.measure(&d.draft.before(), 13.5, 500);
        let shift = (caret - room + 2.0).max(0.0);
        // SAFETY: The clip is nested in the active draw batch and popped below.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([left - 1.0, t, r - 10.0, b]),
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
        let at = [left - shift, y + 4.7];
        self.write_in(at, 3_000.0, &text, style(WHITE), Start, false);
        if typing && (idle % 1.06 < 0.62) {
            let x = left - shift + caret + 0.5;
            self.fill_card([x, y - 8.0, x + 1.6, y + 8.0], 0.8, self.ink(TASKS), 1.0);
        }
        // SAFETY: Balances the clip above.
        unsafe { self.target.PopAxisAlignedClip() };
    }

    /// One row, `t` seconds after its box was clicked.
    fn task(&self, v: &View<'_>, d: &Dashboard, task: &Task, y: f32, t: f32) {
        let row = [LIST[0], y, LIST[2], y + TODO_ROW - 3.0];
        let hover = |action| d.fx.hover(Action::Todo(action), v.now);
        let remove = hover(TodoAction::Remove(task.id));
        let hot = hover(TodoAction::Toggle(task.id)).max(remove);
        self.card(row, 11.0, CARD);
        self.glow(row, hot);
        let middle = y + 16.5;
        let x = 38.0;
        let full = if task.done.is_some() {
            between(t, 0.0, 0.22)
        } else {
            1.0 - between(t, 0.0, 0.2)
        };
        // The box swells a little when it is hit.
        let pop = 1.0 + 0.28 * (std::f32::consts::PI * (t / 0.32).min(1.0)).sin();
        let r = 8.0 * pop;
        let circle = |r: f32| [x - r, middle - r, x + r, middle + r];
        let edge = if hot > 0.5 { TASKS } else { 0x77777d };
        self.fill_card(circle(r), r, self.ink(edge), 1.0 - full * 0.999);
        self.card_alpha(circle(r - 1.6), r - 1.6, CARD, 1.0 - full);
        if full > 0.0 {
            let r = r * full;
            self.fill_card(circle(r), r, self.ink(TASKS), 1.0);
            // The mark is drawn in one stroke.
            let mark = between(t, 0.12, 0.36) * full;
            let points = [[-3.6, 0.2], [-1.0, 2.9], [3.9, -2.9]];
            let at = |[dx, dy]: [f32; 2]| [x + dx * pop, middle + dy * pop];
            let part = |from: [f32; 2], to: [f32; 2], t: f32| {
                [0, 1].map(|i| from[i] + (to[i] - from[i]) * t.clamp(0.0, 1.0))
            };
            let ink = 0x08150d | SOLID;
            let bend = part(points[0], points[1], mark / 0.35);
            self.streak(at(points[0]), at(bend), 1.9, ink, 1.0);
            if mark > 0.35 {
                let end = part(points[1], points[2], (mark - 0.35) / 0.65);
                self.streak(at(points[1]), at(end), 1.9, ink, 1.0);
            }
        }
        let room = 334.0 - 56.0;
        let ink = if task.done.is_some() && t > 0.3 {
            MUTED
        } else {
            WHITE
        };
        let style = (13.5, 500, ink);
        self.write_in([56.0, middle + 4.7], room, &task.text, style, Start, false);
        let struck = if task.done.is_some() {
            between(t, 0.16, 0.5)
        } else {
            1.0 - between(t, 0.0, 0.25)
        };
        if struck > 0.01 {
            let wide = self.fonts.measure(&task.text, 13.5, 500).min(room) * struck;
            self.streak(
                [56.0, middle],
                [56.0 + wide, middle],
                1.3,
                self.ink(MUTED),
                1.0,
            );
        }
        if hot > 0.0 {
            let ink = if remove > 0.5 { WHITE } else { MUTED };
            self.icon(Icon::Close, [358.0, middle], 12.0, self.ink(ink), hot);
        }
    }

    fn count(&self, v: &View<'_>, d: &Dashboard, cheer: f32) {
        self.card(SIDE, 14.0, CARD);
        let count = d.todo.tasks().len();
        let open = d.todo.open();
        let part = d.todo_ring(v.now);
        self.meter(RING, 40.0, 6.0, TASKS, part);
        let mood = if cheer < 2.4 || (count > 0 && open == 0) {
            Mood::Happy
        } else if d.typing.is_some() {
            Mood::Working
        } else {
            Mood::Calm
        };
        let t = if cheer < 9.0 { cheer } else { d.scene(v.now) };
        self.buddy([RING[0], RING[1] + 1.0], 18.0, mood, t);
        let x = RING[0];
        let done = count - open;
        let (value, hint) = match (count, open) {
            (0, _) => ("Free".into(), "Add something".into()),
            (_, 0) => ("All done".into(), "Well done!".into()),
            _ => (format!("{done} of {count}"), format!("{open} to go")),
        };
        self.write([x, 183.0], 120.0, &value, (19.0, 700, WHITE), Middle);
        self.write([x, 203.0], 120.0, &hint, (12.0, 500, MUTED), Middle);
        if done > 0 {
            self.card(TODO_CLEAR, 13.0, SURFACE);
            self.glow(
                TODO_CLEAR,
                d.fx.hover(Action::Todo(TodoAction::Clear), v.now),
            );
            let [_, t, _, b] = TODO_CLEAR;
            let at = [x, (t + b) / 2.0 + 4.2];
            self.write(at, 110.0, "Clear finished", (12.0, 600, WHITE), Middle);
        }
    }

    /// Pieces of paper that fly out and fall. `t` goes from 0 to 1.
    pub(super) fn confetti(&self, [x, y]: [f32; 2], t: f32, count: usize, far: f32) {
        if self.contrast.is_some() || !(0.0..1.0).contains(&t) {
            return;
        }
        let out = 1.0 - (1.0 - t).powi(3);
        for i in 0..count {
            let angle = (i as f32 + 0.8 * chance(i, 51)) / count as f32 * TAU;
            let way = far * (0.45 + 0.55 * chance(i, 52)) * out;
            let at = [
                x + way * angle.cos(),
                y + way * angle.sin() * 0.8 + 0.6 * far * t * t,
            ];
            let turn = angle + 9.0 * t * (chance(i, 53) - 0.5);
            let half = 1.6 + 1.9 * chance(i, 54);
            let (dx, dy) = (half * turn.cos(), half * turn.sin());
            let ink = PAPER[i % PAPER.len()] | SOLID;
            let alpha = (1.0 - t).min(0.35) / 0.35;
            self.streak(
                [at[0] - dx, at[1] - dy],
                [at[0] + dx, at[1] + dy],
                2.2,
                ink,
                alpha,
            );
        }
    }
}
