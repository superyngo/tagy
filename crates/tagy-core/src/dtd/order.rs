//! Which children may follow which: the content of an Element as steps from
//! one state to the next.
//!
//! Each name in the content is a place. A state is the places that may come
//! next, so the names of a `( … | … )*` share one, however many they are.

use super::model::{Name, Occurs, Particle, ParticleKind};
use std::collections::HashMap;

/// How much one DTD may need; that of SVG 1.1 needs a hundredth.
pub(super) const MAX_WORK: usize = 1 << 23;

#[derive(Debug, PartialEq)]
pub(crate) struct Order(Vec<State>);

#[derive(Debug, PartialEq)]
struct State {
    /// By name.
    next: Vec<(Name, u32)>,
    /// Whether nothing more has to come.
    done: bool,
}

/// The state before the first child.
pub(crate) const START: u32 = 0;

impl Order {
    /// The state after a child with this name; `None` when it may not come.
    pub fn after(&self, state: u32, child: Name) -> Option<u32> {
        let next = &self.0[state as usize].next;
        let at = next.binary_search_by_key(&child, |&(name, _)| name);
        Some(next[at.ok()?].1)
    }

    pub fn is_done(&self, state: u32) -> bool {
        self.0[state as usize].done
    }

    pub fn expected(&self, state: u32) -> impl ExactSizeIterator<Item = Name> + '_ {
        self.0[state as usize].next.iter().map(|&(name, _)| name)
    }

    /// `None` when it takes more than `work`, of which it takes its part.
    pub fn new(content: &Particle, work: &mut usize) -> Option<Self> {
        let mut places = Places {
            names: Vec::new(),
            follow: Vec::new(),
            work,
        };
        let all = places.add(content)?;
        for (follow, _) in &mut places.follow {
            follow.sort_unstable();
            follow.dedup();
        }
        let mut first = all.first;
        first.sort_unstable();
        first.dedup();
        for &place in &all.last {
            places.follow[place as usize].1 = true;
        }

        let mut states: Vec<State> = Vec::new();
        let mut numbers = HashMap::from([((first.clone(), all.empty), START)]);
        let mut waiting = std::collections::VecDeque::from([(first, all.empty)]);
        while let Some((next, done)) = waiting.pop_front() {
            places.spend(next.len() + 1)?;
            let mut by_name: Vec<(Name, u32)> = next
                .iter()
                .map(|&place| (places.names[place as usize], place))
                .collect();
            by_name.sort_unstable();
            let mut steps = Vec::new();
            for same in by_name.chunk_by(|a, b| a.0 == b.0) {
                // More than one only when the DTD does not say which is meant.
                let mut set = Vec::new();
                let mut ends = false;
                for &(_, place) in same {
                    let (follow, last) = &places.follow[place as usize];
                    set.extend_from_slice(follow);
                    ends |= last;
                }
                places.spend(set.len())?;
                if same.len() > 1 {
                    set.sort_unstable();
                    set.dedup();
                }
                let key = (set, ends);
                let number = match numbers.get(&key) {
                    Some(&number) => number,
                    None => {
                        let number = numbers.len() as u32;
                        numbers.insert(key.clone(), number);
                        waiting.push_back(key);
                        number
                    }
                };
                steps.push((same[0].0, number));
            }
            states.push(State { next: steps, done });
        }
        Some(Self(states))
    }
}

struct Places<'a> {
    names: Vec<Name>,
    /// The places that can come after each one, and whether it can be last.
    follow: Vec<(Vec<u32>, bool)>,
    work: &'a mut usize,
}

/// A part of the content.
struct Part {
    empty: bool,
    first: Vec<u32>,
    last: Vec<u32>,
}

impl Places<'_> {
    fn spend(&mut self, much: usize) -> Option<()> {
        *self.work = self.work.checked_sub(much)?;
        Some(())
    }

    fn join(&mut self, last: &[u32], first: &[u32]) -> Option<()> {
        self.spend(last.len() * first.len())?;
        for &place in last {
            self.follow[place as usize].0.extend_from_slice(first);
        }
        Some(())
    }

    fn add(&mut self, particle: &Particle) -> Option<Part> {
        let mut all = match &particle.kind {
            ParticleKind::Name(name) => {
                let place = self.names.len() as u32;
                self.names.push(*name);
                self.follow.push((Vec::new(), false));
                Part {
                    empty: false,
                    first: vec![place],
                    last: vec![place],
                }
            }
            ParticleKind::Choice(parts) => {
                let mut all = Part {
                    empty: false,
                    first: Vec::new(),
                    last: Vec::new(),
                };
                for part in parts {
                    let part = self.add(part)?;
                    all.empty |= part.empty;
                    all.first.extend(part.first);
                    all.last.extend(part.last);
                }
                all
            }
            ParticleKind::Sequence(parts) => {
                let mut all = Part {
                    empty: true,
                    first: Vec::new(),
                    last: Vec::new(),
                };
                for part in parts {
                    let part = self.add(part)?;
                    self.join(&all.last, &part.first)?;
                    if all.empty {
                        all.first.extend(&part.first);
                    }
                    if !part.empty {
                        all.last.clear();
                    }
                    all.last.extend(part.last);
                    all.empty &= part.empty;
                }
                all
            }
        };
        if matches!(particle.occurs, Occurs::Any | Occurs::Some) {
            self.join(&all.last, &all.first)?;
        }
        all.empty |= matches!(particle.occurs, Occurs::Any | Occurs::Optional);
        self.spend(all.first.len() + all.last.len())?;
        Some(all)
    }
}
