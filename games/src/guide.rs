//! "Find the best": one game measured off, on, with 1.5 GB and with all of the window, one after the other, and then left at
//! what was best: faster, or as fast and clearly smoother. With an AMD card only on and off, and the
//! person turns the switch.

use crate::lang::join;
use crate::report::{self, Average, Each};
use crate::store::Game;
use crate::switch::Level::{self, *};
use crate::t;

#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub game: Game,
    /// What the game had at the start: it goes back to that unless another one is clearly better.
    pub start: Level,
    /// Its measurements belong together.
    pub series: String,
    pub amd: bool,
    pub runs: Each,
}

impl Guide {
    pub fn new(game: Game, start: Level, series: String, amd: bool) -> Guide {
        Guide { game, start, series, amd, runs: [None; 4] }
    }

    /// What is measured next; `None` when all is. Always all four: in our Dead Space remake 1.5 GB
    /// was no faster than On, and Full was 5% faster.
    pub fn next(&self) -> Option<Level> {
        let missing = |l: &Level| self.runs[*l as usize].is_none();
        if self.amd {
            // As it is now first: that is one turn of the switch less.
            return [self.start, self.other()].into_iter().find(missing);
        }
        [Off, On, More, Full].into_iter().find(missing)
    }

    /// With an AMD card: the other one of the two.
    fn other(&self) -> Level {
        if self.start == Off { On } else { Off }
    }

    pub fn note(&mut self, level: Level, fps: f64, low: f64) {
        self.runs[level as usize] = Some(Average { fps, low, runs: 1 });
    }

    pub fn best(&self) -> Level {
        report::best(&self.runs, self.start)
    }

    /// With an AMD card, after a stop in the middle: `now` is what all games have.
    pub fn stopped(&self, why: &str, now: Option<Level>) -> String {
        let was = self.start.said();
        let is = if now == Some(self.start) {
            t!("Smart Access Memory is {0}, as before.", was)
        } else {
            t!("Smart Access Memory was {0} before: turn it {0} again in AMD Software, under Performance, Tuning.", was)
        };
        join(&[why, &is])
    }

    /// What to do now, or what came out.
    pub fn text(&self) -> String {
        if self.amd {
            return self.text_amd();
        }
        let name = &self.game.name;
        let step = |n: usize, l: Level| t!("Step {0} of {1}, {2}.", n, 4, l.said());
        let (last, step) = match self.next() {
            Some(Off) => return join(&[step(1, Off), first_step(name)]),
            Some(On) => (Off, step(2, On)),
            Some(More) => (On, step(3, More)),
            Some(Full) => (More, step(4, Full)),
            None => {
                let (best, verdict) = (self.best(), report::verdict(&self.runs, self.start));
                let end = if best == self.start {
                    t!("It goes back to {0}, from its next start.", best.said())
                } else {
                    t!("It is now set to {0}, from its next start.", best.said())
                };
                return format!("{name}: {}", join(&[verdict, end]));
            }
        };
        let again = t!("Close {0} and start it again, go to the same spot and press Ctrl+Alt+B.", name);
        join(&[self.was(last), step, again])
    }

    /// What was measured with this setting.
    fn was(&self, level: Level) -> String {
        t!("{0}: {1} fps.", level.said(), format!("{:.1}", self.runs[level as usize].map_or(0.0, |a| a.fps)))
    }

    fn text_amd(&self) -> String {
        let (name, is, other) = (&self.game.name, self.start.said(), self.other().said());
        match self.next() {
            Some(l) if l == self.start => join(&[t!("Step {0} of {1}, {2}, as it is now.", 1, 2, is), first_step(name)]),
            Some(_) => join(&[
                self.was(self.start),
                t!("Step {0} of {1}, {2}.", 2, 2, other),
                t!(
                    "Close {0}. In AMD Software, under Performance, Tuning, turn Smart Access Memory {1}: the screen can go black for a moment. Then start {0}, go to the same spot and press Ctrl+Alt+B.",
                    name,
                    other
                ),
            ]),
            None => {
                let (best, verdict) = (self.best(), report::verdict(&self.runs, self.start));
                let end = if best == self.start {
                    t!("Smart Access Memory is {0} now. Turn it {1} again for this game; it counts for all games.", other, is)
                } else {
                    t!("Smart Access Memory is {0} now. Leave it {0} for this game; it counts for all games.", other)
                };
                format!("{name}: {}", join(&[verdict, end]))
            }
        }
    }
}

fn first_step(name: &str) -> String {
    let how = t!(
        "Start {0}, or restart it if it is running, with VSync and any frame limit off. Stand still at a busy spot and press Ctrl+Alt+B. It beeps, measures for a minute, and beeps twice.",
        name
    );
    // DirectX 11 hides the countdown there; it is measured all the same.
    join(&[&how, t!("In exclusive fullscreen you only hear the beeps. In borderless you also see the countdown.")])
}
