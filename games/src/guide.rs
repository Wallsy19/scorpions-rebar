//! "Find the best": one game measured off, on, with 1.5 GB and with all of the window, one after the other, and then left at
//! what was best: faster, or as fast and clearly smoother.

use crate::report::{self, Average, Each};
use crate::store::Game;
use crate::switch::Level::{self, *};

#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub game: Game,
    /// What the game had at the start: it goes back to that unless another one is clearly better.
    pub start: Level,
    /// Its measurements belong together.
    pub series: String,
    pub runs: Each,
}

impl Guide {
    pub fn new(game: Game, start: Level, series: String) -> Guide {
        Guide { game, start, series, runs: [None; 4] }
    }

    /// What is measured next; `None` when all is. Always all four: in our Dead Space remake 1.5 GB
    /// was no faster than On, and Full was 5% faster.
    pub fn next(&self) -> Option<Level> {
        [Off, On, More, Full].into_iter().find(|l| self.runs[*l as usize].is_none())
    }

    pub fn note(&mut self, level: Level, fps: f64, low: f64) {
        self.runs[level as usize] = Some(Average { fps, low, runs: 1 });
    }

    pub fn best(&self) -> Level {
        report::best(&self.runs, self.start)
    }

    /// What to do now, or what came out.
    pub fn text(&self) -> String {
        let name = &self.game.name;
        let (last, step) = match self.next() {
            Some(Off) => {
                return format!(
                    "Step 1 of 4, Off. Start {name}, or restart it if it is running, with VSync and any frame limit off. Stand still \
                     at a busy spot and press Ctrl+Alt+B. It beeps, measures for a minute, and beeps twice."
                );
            }
            Some(On) => (Off, "Step 2 of 4, On."),
            Some(More) => (On, "Step 3 of 4, 1.5 GB."),
            Some(Full) => (More, "Step 4 of 4, Full."),
            None => {
                let (best, verdict) = (self.best(), report::verdict(&self.runs, self.start));
                let end = if best == self.start { "It goes back to" } else { "It is now set to" };
                return format!("{name}: {verdict} {end} {}, from its next start.", best.name());
            }
        };
        let fps = self.runs[last as usize].map_or(0.0, |a| a.fps);
        format!(
            "{}: {fps:.1} fps. {step} Close {name} and start it again, go to the same spot and press Ctrl+Alt+B.",
            last.name()
        )
    }
}
