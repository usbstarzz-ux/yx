use std::collections::HashSet;

use super::history::Session;

pub const HIGHEST: u32 = 10;
const FULL_HD: f64 = 1920.0 * 1080.0;
const GIGABYTE: u64 = 1 << 30;

const CARD_TIME: f64 = 4.0;
const CARD_SHARE: [f64; 10] = [0.25, 0.30, 0.36, 0.45, 0.55, 0.65, 0.75, 0.85, 0.93, 1.0];
const PROCESSOR_TIME: f64 = 1.6;
const SHARE_OF_A_PICTURE: f64 = 0.7;
const SHARE_TO_STAY: f64 = 0.85;
const SPEED_ON_BATTERY: f64 = 0.6;
const FEW_THREADS: usize = 4;

const A_HEAVY_GAME: f64 = 2.5;
const THE_SAME_GAME_AGAIN: f64 = 1.2;
const PICTURES_EVEN_THEN: f64 = 60.0;
const SHARE_EVEN_THEN: f64 = 0.9;

const LOOKS: [f64; 10] = [0.30, 0.38, 0.46, 0.55, 0.63, 0.70, 0.77, 0.84, 0.92, 1.0];
const SHARPNESS: [(u32, f64); 5] = [(100, 1.0), (85, 0.80), (75, 0.70), (65, 0.58), (50, 0.40)];

const LEAST_PERCENT: u32 = 50;
const LEAST_PERCENT_TO_START_WITH: u32 = 65;
const LEAST_LINES: f64 = 540.0;
const COST_NOISE: f64 = 0.05;

const MOST_MINUTES: f64 = 30.0;
const LEAST_MINUTES_OF_A_GAME: f64 = 3.0;
const HEAVY_GAMES: f64 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    pub card: f64,
    pub processor: f64,
    pub threads: usize,
    pub memory: u64,
    pub card_memory: Option<u64>,
    pub size: [u32; 2],
    pub scale: f64,
    pub rate: f64,
    pub on_battery: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Auto,
    Quality,
    Balanced,
    Fps { far: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Nothing,
    Card,
    Processor,
    Memory,
    HeavyGames,
    Wish,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cost {
    pub usual: f64,
    pub at_worst: f64,
}

const NOTHING_KNOWN: Cost = Cost {
    usual: 1.0,
    at_worst: A_HEAVY_GAME,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Costs {
    pub card: Cost,
    pub processor: Cost,
    pub learned: bool,
}

#[cfg(test)]
pub const AS_ASSUMED: Costs = Costs {
    card: NOTHING_KNOWN,
    processor: NOTHING_KNOWN,
    learned: false,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub level: u32,
    pub percent: u32,
    pub goal: f64,
    pub limit: Limit,
    pub learned: bool,
}

fn share_of_level(level: u32, few_effects: bool) -> f64 {
    if few_effects {
        0.15 + 0.015 * level as f64
    } else {
        CARD_SHARE[level as usize - 1]
    }
}

fn card_time(level: u32, few_effects: bool, pixels: f64) -> f64 {
    CARD_TIME * share_of_level(level, few_effects) * (0.25 + 0.75 * pixels / FULL_HD)
}

fn processor_time(level: u32) -> f64 {
    PROCESSOR_TIME * (0.6 + 0.08 * level as f64)
}

fn highest_for_the_memory(machine: &Machine) -> u32 {
    let gigabytes = |bytes: u64| bytes as f64 / GIGABYTE as f64;
    let by_memory = match gigabytes(machine.memory) {
        memory if memory < 4.5 => 4,
        memory if memory < 6.5 => 6,
        _ => HIGHEST,
    };
    let by_card = match machine.card_memory.map(gigabytes) {
        Some(memory) if memory < 1.5 => 5,
        Some(memory) if memory < 2.5 => 7,
        _ => HIGHEST,
    };
    by_memory.min(by_card)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub before: Option<u32>,
    pub most: Option<u32>,
    pub percent: Option<u32>,
    pub sharpness_stays: bool,
    pub weak: bool,
}

struct Plan<'a> {
    machine: &'a Machine,
    costs: &'a Costs,
    few_effects: bool,
    goal: f64,
    percent: Option<u32>,
    sharpness_moves: bool,
    weak: bool,
}

pub fn least_percent(lines: u32) -> u32 {
    let percent = 100.0 * LEAST_LINES / lines.max(1) as f64;
    let in_steps = (percent / 5.0).ceil() as u32 * 5;
    in_steps.clamp(LEAST_PERCENT, 100)
}

impl Plan<'_> {
    fn least_percent_to_start_with(&self) -> u32 {
        if self.weak {
            LEAST_PERCENT
        } else {
            LEAST_PERCENT_TO_START_WITH
        }
    }

    fn lowest(&self) -> u32 {
        let least = least_percent(self.machine.size[1]);
        if self.sharpness_moves {
            least.max(self.least_percent_to_start_with())
        } else {
            least
        }
    }

    fn power(&self) -> f64 {
        if self.machine.on_battery {
            SPEED_ON_BATTERY
        } else {
            1.0
        }
    }

    fn card(&self, level: u32, percent: u32, cost: f64) -> f64 {
        let [wide, high] = self.machine.size.map(f64::from);
        let side = percent as f64 / 100.0;
        let time = card_time(level, self.few_effects, wide * high * side * side);
        time * cost / (self.machine.card * self.power())
    }

    fn processor(&self, level: u32, cost: f64) -> f64 {
        let few = if self.machine.threads < FEW_THREADS {
            1.5
        } else {
            1.0
        };
        processor_time(level) * cost * few / (self.machine.processor * self.power())
    }

    fn fits(&self, level: u32, percent: u32, share: f64) -> bool {
        let time = share * 1000.0 / self.goal;
        self.card(level, percent, self.costs.card.usual) <= time
            && self.processor(level, self.costs.processor.usual) <= time
            && self.holds_in_a_heavy_game(level, percent)
    }

    fn holds_in_a_heavy_game(&self, level: u32, percent: u32) -> bool {
        let time = SHARE_EVEN_THEN * 1000.0 / PICTURES_EVEN_THEN.min(self.goal);
        let percent = if self.sharpness_moves {
            percent.min(least_percent(self.machine.size[1]))
        } else {
            percent
        };
        self.card(level, percent, self.costs.card.at_worst) <= time
            && self.processor(level, self.costs.processor.at_worst) <= time
    }

    fn worth(&self, level: u32, percent: u32) -> f64 {
        let sharp = SHARPNESS
            .iter()
            .find(|(other, _)| *other == percent)
            .map_or(1.0, |(_, sharp)| {
                1.0 - (1.0 - sharp) / self.machine.scale.max(1.0)
            });
        LOOKS[level as usize - 1] * sharp
    }

    fn best(&self, levels: std::ops::RangeInclusive<u32>) -> (u32, u32) {
        let lowest = *levels.start();
        let percents = match self.percent {
            Some(percent) => vec![percent],
            None => {
                let known = SHARPNESS.iter().map(|(percent, _)| *percent);
                known.filter(|percent| *percent >= self.lowest()).collect()
            }
        };
        let fitting: Vec<(u32, u32)> = levels
            .flat_map(|level| percents.iter().map(move |percent| (level, *percent)))
            .filter(|(level, percent)| self.fits(*level, *percent, SHARE_OF_A_PICTURE))
            .collect();
        let best = fitting
            .iter()
            .copied()
            .max_by(|a, b| self.worth(a.0, a.1).total_cmp(&self.worth(b.0, b.1)));
        if let Some(best) = best {
            if !self.weak {
                return best;
            }
            let best_cost = self.card(best.0, best.1, self.costs.card.usual);
            let lower_percent = fitting
                .iter()
                .copied()
                .filter(|(_, percent)| *percent < best.1)
                .filter(|(level, percent)| {
                    let cost = self.card(*level, *percent, self.costs.card.usual);
                    (cost - best_cost).abs() <= COST_NOISE * cost.max(best_cost)
                })
                .min_by(|a, b| {
                    a.1.cmp(&b.1)
                        .then_with(|| self.worth(b.0, b.1).total_cmp(&self.worth(a.0, a.1)))
                });
            return lower_percent.unwrap_or(best);
        }
        let card = self.card(lowest, 100, self.costs.card.usual);
        let card_is_slow = card > self.processor(lowest, self.costs.processor.usual);
        let percent = if card_is_slow { self.lowest() } else { 100 };
        (lowest, self.percent.unwrap_or(percent))
    }

    fn limit(&self, level: u32, percent: u32) -> Limit {
        let time = SHARE_OF_A_PICTURE * 1000.0 / self.goal;
        let next = (level + 1).min(HIGHEST);
        if level == HIGHEST && percent == 100 {
            Limit::Nothing
        } else if self.processor(next, self.costs.processor.usual) > time {
            Limit::Processor
        } else if self.card(next, 100, self.costs.card.usual) > time {
            Limit::Card
        } else if self.holds_in_a_heavy_game(next, percent) {
            Limit::Nothing
        } else {
            Limit::HeavyGames
        }
    }
}

pub fn goal(wish: Wish, machine: &Machine) -> f64 {
    let rate = if machine.rate > 1.0 {
        machine.rate
    } else {
        60.0
    };
    let goal = match wish {
        Wish::Auto => rate.clamp(60.0, 120.0),
        Wish::Quality => 60.0,
        Wish::Balanced => rate.clamp(60.0, 90.0),
        Wish::Fps { .. } => rate.clamp(90.0, 360.0),
    };
    if machine.on_battery {
        goal.min(60.0)
    } else {
        goal
    }
}

pub fn choose(wish: Wish, machine: &Machine, costs: &Costs, bounds: Bounds) -> Choice {
    let plan = Plan {
        machine,
        costs,
        few_effects: matches!(wish, Wish::Fps { .. }),
        goal: goal(wish, machine),
        percent: bounds.percent,
        sharpness_moves: bounds.percent.is_none() && !bounds.sharpness_stays,
        weak: bounds.weak,
    };
    let for_the_memory = highest_for_the_memory(machine);
    let highest = match wish {
        Wish::Balanced => 7,
        Wish::Fps { far: false } => 1,
        _ => HIGHEST,
    };
    let highest = highest.min(bounds.most.unwrap_or(HIGHEST)).max(1);
    let (mut level, mut percent) = plan.best(1..=highest.min(for_the_memory));
    let before = bounds.before;
    if let Some(before) = before.filter(|before| (1..=highest.min(for_the_memory)).contains(before))
    {
        if before.abs_diff(level) == 1 && plan.fits(before, percent, SHARE_TO_STAY) {
            level = before;
        }
    }
    if wish == Wish::Quality && level < 3 {
        level = 3.min(for_the_memory).min(highest);
        percent = plan.best(level..=level).1;
    }
    let limit = if level == for_the_memory && for_the_memory < highest {
        Limit::Memory
    } else if bounds.most == Some(level) {
        Limit::Wish
    } else {
        plan.limit(level, percent)
    };
    Choice {
        level,
        percent,
        goal: plan.goal,
        limit,
        learned: costs.learned,
    }
}

fn upper(mut costs: Vec<(f64, f64)>) -> Option<f64> {
    costs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all: f64 = costs.iter().map(|(_, weight)| weight).sum();
    let mut passed = 0.0;
    costs
        .into_iter()
        .find(|(_, weight)| {
            passed += weight;
            passed >= all * HEAVY_GAMES
        })
        .map(|(cost, _)| cost.clamp(0.1, 8.0))
}

fn cost(learned: Option<f64>, only_the_game: bool, games: usize) -> Cost {
    let Some(usual) = learned else {
        return NOTHING_KNOWN;
    };
    let at_worst = if only_the_game {
        usual * THE_SAME_GAME_AGAIN
    } else {
        usual.max(A_HEAVY_GAME / (1 + games) as f64)
    };
    Cost { usual, at_worst }
}

pub fn learn(history: &[Session], machine: &Machine, universe: Option<u64>) -> Costs {
    let of_the_game = |session: &&Session| Some(session.universe) == universe;
    let minutes: f64 = history
        .iter()
        .filter(of_the_game)
        .map(|session| session.minutes)
        .sum();
    let only_the_game = universe.is_some() && minutes >= LEAST_MINUTES_OF_A_GAME;

    let (mut card, mut processor) = (vec![], vec![]);
    let mut games = HashSet::new();
    for session in history.iter().rev().take(20) {
        let known = (1..=HIGHEST).contains(&session.level) && session.pictures > 1.0;
        if !known || only_the_game && !of_the_game(&session) {
            continue;
        }
        games.insert(session.universe);
        let weight = session.minutes.min(MOST_MINUTES);
        let whole = 1000.0 / session.pictures;
        let few_effects = session.few_effects;
        let pixels = match session.size {
            [0, _] | [_, 0] => machine.size.map(f64::from).into_iter().product(),
            [wide, high] => wide as f64 * high as f64,
        };
        let assumed = card_time(session.level, few_effects, pixels) / machine.card;
        match session.card {
            Some(time) => card.push((time / assumed, weight)),
            None if !session.limited => card.push((whole / assumed, weight)),
            None => {}
        }
        let few = if machine.threads < FEW_THREADS {
            1.5
        } else {
            1.0
        };
        if session.card.is_some() && session.card_was_slow < 0.5 && !session.limited {
            let assumed = processor_time(session.level) * few / machine.processor;
            processor.push((whole / assumed, weight));
        }
    }
    let learned = !card.is_empty() || !processor.is_empty();
    Costs {
        card: cost(upper(card), only_the_game, games.len()),
        processor: cost(upper(processor), only_the_game, games.len()),
        learned,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: [u32; 2] = [1920, 1080];

    fn held(before: u32) -> Bounds {
        Bounds {
            before: Some(before),
            ..Bounds::default()
        }
    }

    fn pc(card: f64, processor: f64, threads: usize, gigabytes: u64, rate: f64) -> Machine {
        Machine {
            card,
            processor,
            threads,
            memory: gigabytes * GIGABYTE - (GIGABYTE / 2),
            card_memory: Some(8 * GIGABYTE),
            size: FULL,
            scale: 1.0,
            rate,
            on_battery: false,
        }
    }

    fn time_of(choice: &Choice, wish: Wish, machine: &Machine, costs: &Costs) -> f64 {
        let plan = Plan {
            machine,
            costs,
            few_effects: matches!(wish, Wish::Fps { .. }),
            goal: choice.goal,
            percent: None,
            sharpness_moves: true,
            weak: false,
        };
        let card = plan.card(choice.level, choice.percent, costs.card.usual);
        card.max(plan.processor(choice.level, costs.processor.usual))
    }

    fn machines() -> Vec<Machine> {
        let mut machines = vec![];
        for card in [0.01, 0.03, 0.06, 0.12, 0.25, 0.5, 1.0, 2.5] {
            for processor in [0.15, 0.4, 1.0] {
                for (gigabytes, rate) in [(4, 60.0), (8, 144.0), (32, 240.0)] {
                    machines.push(pc(card, processor, 8, gigabytes, rate));
                    machines.push(Machine {
                        card_memory: None,
                        size: [1366, 768],
                        ..pc(card, processor, 2, gigabytes, rate)
                    });
                }
            }
        }
        machines
    }

    #[test]
    fn what_fits_reaches_the_goal() {
        for machine in machines() {
            for wish in [Wish::Auto, Wish::Balanced, Wish::Fps { far: true }] {
                let choice = choose(wish, &machine, &AS_ASSUMED, Bounds::default());
                let time = time_of(&choice, wish, &machine, &AS_ASSUMED);
                let at_the_bottom = choice.level == 1;
                assert!(
                    time <= 1000.0 / choice.goal || at_the_bottom,
                    "{machine:?}, {wish:?}: {choice:?} takes {time:.1} ms"
                );
            }
        }
    }

    #[test]
    fn a_better_computer_never_looks_worse() {
        let worth = |machine: &Machine| {
            let choice = choose(Wish::Auto, machine, &AS_ASSUMED, Bounds::default());
            let plan = Plan {
                machine,
                costs: &AS_ASSUMED,
                few_effects: false,
                goal: 60.0,
                percent: None,
                sharpness_moves: true,
                weak: false,
            };
            plan.worth(choice.level, choice.percent)
        };
        for processor in [0.2, 0.5, 1.0] {
            let mut last = 0.0;
            for step in 0..60 {
                let card = 0.02 * 1.1f64.powi(step);
                let now = worth(&pc(card, processor, 8, 16, 60.0));
                assert!(now >= last - 1e-9, "card {card}, processor {processor}");
                last = now;
            }
        }
    }

    #[test]
    fn modes_mean_what_they_say() {
        for machine in machines() {
            let of = |wish| choose(wish, &machine, &AS_ASSUMED, Bounds::default());
            assert_eq!(of(Wish::Fps { far: false }).level, 1, "{machine:?}");
            assert!(of(Wish::Balanced).level <= 7, "{machine:?}");
            assert!(
                of(Wish::Quality).level + 1 >= of(Wish::Auto).level,
                "{machine:?}: {:?} {:?}",
                of(Wish::Quality),
                of(Wish::Auto)
            );
        }
    }

    fn played(level: u32, card: f64, pictures: f64, slow: f64) -> Session {
        Session {
            minutes: 10.0,
            pictures,
            card: Some(card),
            card_was_slow: slow,
            level,
            size: FULL,
            universe: 7,
            ..Session::default()
        }
    }

    #[test]
    fn heavy_games_bring_the_level_down() {
        let machine = pc(1.0, 1.0, 16, 16, 144.0);
        let heavy = vec![played(10, 14.0, 70.0, 0.9); 4];
        let costs = learn(&heavy, &machine, None);
        assert!(
            costs.learned && (3.0..4.0).contains(&costs.card.usual),
            "{costs:?}"
        );
        let choice = choose(Wish::Auto, &machine, &costs, held(10));
        assert!(choice.level <= 6 && choice.learned, "{choice:?}");
        assert_eq!(choice.limit, Limit::Card);
    }

    #[test]
    fn light_games_bring_it_up() {
        let machine = pc(0.12, 0.4, 8, 8, 60.0);
        let first = choose(Wish::Auto, &machine, &AS_ASSUMED, Bounds::default());
        let light = vec![played(first.level, 3.0, 200.0, 0.2); 3];
        let costs = learn(&light, &machine, None);
        let choice = choose(Wish::Auto, &machine, &costs, held(first.level));
        assert!(choice.level > first.level, "{first:?} {choice:?}");
    }

    #[test]
    fn a_slow_processor_is_noticed() {
        let machine = pc(1.0, 1.0, 16, 16, 144.0);
        let costs = learn(&vec![played(10, 2.0, 80.0, 0.05); 3], &machine, None);
        assert!(costs.processor.usual > 4.0, "{costs:?}");
        let choice = choose(Wish::Auto, &machine, &costs, Bounds::default());
        assert_eq!(choice.limit, Limit::Processor);
        assert!(choice.level < 10);
    }

    #[test]
    fn a_limit_teaches_nothing_about_the_processor() {
        let machine = pc(1.0, 1.0, 16, 16, 60.0);
        let limited = Session {
            limited: true,
            ..played(10, 2.0, 60.0, 0.0)
        };
        let costs = learn(&[limited], &machine, None);
        assert_eq!(costs.processor, NOTHING_KNOWN);
        let without_card_times = Session {
            card: None,
            limited: true,
            ..played(10, 0.0, 60.0, 0.0)
        };
        assert!(!learn(&[without_card_times], &machine, None).learned);
    }

    #[test]
    fn a_known_game_counts_alone() {
        let machine = pc(1.0, 1.0, 16, 16, 144.0);
        let mut history = vec![played(10, 14.0, 70.0, 0.9); 4];
        history.push(Session {
            universe: 9,
            ..played(10, 2.0, 300.0, 0.1)
        });
        let card = |universe| learn(&history, &machine, Some(universe)).card;
        assert!(card(9).usual < 1.0 && card(9).at_worst < 1.0);
        assert!(card(7).usual > 3.0);
        assert!(card(1).usual > 3.0);
    }

    #[test]
    fn small_differences_change_nothing() {
        let machine = pc(0.53, 0.8, 8, 16, 144.0);
        let level = choose(Wish::Auto, &machine, &AS_ASSUMED, Bounds::default()).level;
        for before in [level - 1, level + 1] {
            let mut costs = AS_ASSUMED;
            costs.card.usual = 1.02;
            let again = choose(Wish::Auto, &machine, &costs, held(before)).level;
            assert!(again.abs_diff(before) <= 1, "{before} {again}");
        }
    }

    #[test]
    fn weak_hardware_starts_at_a_lower_scale() {
        let weak = Bounds {
            weak: true,
            ..Bounds::default()
        };
        let slow = pc(0.045, 0.4, 8, 8, 60.0);
        assert_eq!(
            choose(Wish::Auto, &slow, &AS_ASSUMED, Bounds::default()).percent,
            65
        );
        assert_eq!(
            choose(Wish::Auto, &slow, &AS_ASSUMED, weak).percent,
            50
        );
        assert_eq!(
            choose(Wish::Fps { far: true }, &slow, &AS_ASSUMED, Bounds::default()).percent,
            65
        );
        assert_eq!(
            choose(Wish::Fps { far: true }, &slow, &AS_ASSUMED, weak).percent,
            50
        );
        let strong = pc(1.0, 1.0, 16, 16, 144.0);
        let choice = choose(Wish::Auto, &strong, &AS_ASSUMED, Bounds::default());
        assert_eq!((choice.level, choice.percent), (10, 100));
        let choice = choose(Wish::Auto, &strong, &AS_ASSUMED, weak);
        assert_eq!((choice.level, choice.percent), (10, 100));
    }

    #[test]
    fn weak_hardware_prefers_a_lower_percent_at_equal_cost() {
        let machine = pc(0.15, 0.6, 8, 16, 60.0);
        let strong = choose(Wish::Auto, &machine, &AS_ASSUMED, Bounds::default());
        assert_eq!((strong.level, strong.percent), (3, 100));
        let weak = choose(
            Wish::Auto,
            &machine,
            &AS_ASSUMED,
            Bounds {
                weak: true,
                ..Bounds::default()
            },
        );
        assert_eq!((weak.level, weak.percent), (4, 85));
        let wished = choose(
            Wish::Auto,
            &machine,
            &AS_ASSUMED,
            Bounds {
                weak: true,
                percent: Some(75),
                ..Bounds::default()
            },
        );
        assert_eq!(wished.percent, 75);
    }

    #[test]
    fn what_the_player_wants_counts() {
        for machine in machines() {
            for percent in [100, 75, 50] {
                let bounds = Bounds {
                    most: Some(4),
                    percent: Some(percent),
                    before: Some(9),
                    sharpness_stays: false,
                    weak: false,
                };
                for wish in [Wish::Auto, Wish::Quality, Wish::Fps { far: true }] {
                    let choice = choose(wish, &machine, &AS_ASSUMED, bounds);
                    assert_eq!(choice.percent, percent, "{machine:?}");
                    assert!(choice.level <= 4, "{machine:?}");
                }
            }
        }
        let strong = pc(2.0, 1.0, 16, 32, 144.0);
        let bounds = Bounds {
            most: Some(6),
            ..Bounds::default()
        };
        let choice = choose(Wish::Auto, &strong, &AS_ASSUMED, bounds);
        assert_eq!((choice.level, choice.limit), (6, Limit::Wish));
    }

    #[test]
    fn a_laptop_on_battery_takes_it_easy() {
        let plugged = pc(0.45, 0.6, 12, 16, 144.0);
        let battery = Machine {
            on_battery: true,
            ..plugged
        };
        assert_eq!(goal(Wish::Auto, &plugged), 120.0);
        assert_eq!(goal(Wish::Auto, &battery), 60.0);
        assert_eq!(goal(Wish::Fps { far: false }, &battery), 60.0);
    }

    #[test]
    fn numbers_that_make_no_sense() {
        let machine = pc(1.0, 1.0, 16, 16, 0.0);
        assert_eq!(goal(Wish::Auto, &machine), 60.0);
        let odd = Session {
            pictures: 0.0,
            ..played(0, 0.0, 0.0, 0.0)
        };
        assert_eq!(learn(&[odd], &machine, None), AS_ASSUMED);
        assert_eq!(learn(&[], &machine, None), AS_ASSUMED);
    }
}
