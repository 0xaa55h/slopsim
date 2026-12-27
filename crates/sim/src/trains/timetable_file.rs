//! Reads the timetables of a real place from a text, as they are printed: only the stations on the map have times. When trains
//! are in the tunnels, which of them turn round to become which, and where the first ones of the day stand follows from that.
//!
//! ```text
//! # What trains of a category consist of, or a single one, by the pictures of the vehicles.
//! stock R = 362_cd bpee_cd bpee_cd
//! stock Os 4801 = 814_cd
//!
//! train R 661
//! Havlíčkův Brod
//! Jihlava 6:12 6:15 2
//! engine 754_cd
//! Jihlava město 6:20
//! Horní Cerekev
//! ```
//!
//! After a station come its arrival, its departure if that is another minute, and its platform if that matters. `every 60`
//! repeats a train after so many minutes, `engine` below a station gives it another locomotive there, and `then Os 4802` tells what it goes on as.

use super::engine_change::{Blocked, with_engine};
use super::timetable::{Call, DAY, Engine};
use super::{Car, Fleet, Train, Vehicle, read_minute, show_minute, vehicle_named};
use crate::tracks::TrackPosition;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Minutes that a train needs at least to turn round.
const TURN_ROUND: i64 = 5;

/// What the vehicles of a category or of a train are.
type Stock = HashMap<String, Vec<Vehicle>>;

/// A stop as it is written.
struct Written {
    station: i32,
    /// When a train comes and leaves. None for a station beyond the map.
    times: Option<(i64, i64)>,
    platform: Option<i32>,
    engine: Option<Engine>,
}

/// A train as it is written.
struct Entry {
    category: String,
    number: i32,
    calls: Vec<Written>,
    every: Option<i64>,
    then: Option<String>,
    line: usize,
}

impl Entry {
    fn name(&self) -> String {
        format!("{} {}", self.category, self.number)
    }
}

/// A train that ends or begins on the map.
struct Loose {
    timetable: i32,
    station: i32,
    minute: i64,
    vehicles: Vec<Vehicle>,
}

/// A train that changes its locomotive.
struct Change {
    minute: i64,
    call: Call,
    /// What it consists of when it comes.
    brings: Vec<Vehicle>,
    takes: Engine,
}

/// The same vehicles with another locomotive.
fn changed(vehicles: &[Vehicle], engine: Engine) -> Vec<Vehicle> {
    with_engine(&made_of(vehicles), engine).vehicles().collect()
}

fn made_of(vehicles: &[Vehicle]) -> Train {
    Train::new(0, vehicles.iter().map(|vehicle| Car { id: 0, vehicle, is_turned: false }).collect())
}

/// What a train consists of, in whatever order.
fn icons_of(vehicles: &[Vehicle]) -> Vec<&'static str> {
    let mut icons: Vec<&str> = vehicles.iter().map(|vehicle| vehicle.icon).collect();
    icons.sort_unstable();
    icons
}

impl Fleet {
    /// Adds the timetables that a text tells, and puts the trains that begin on the map where they set out from. Returns
    /// what the text left open, or why it cannot be read. The game should be at the time of the night when few trains run.
    pub fn read_timetables(&mut self, text: &str) -> Result<Vec<String>, String> {
        let (entries, stock) = self.parse(text)?;
        let mut notes = Vec::new();
        let mut known: BTreeMap<String, i32> = BTreeMap::new();
        let (mut ending, mut beginning, mut changes) = (Vec::new(), Vec::new(), Vec::new());
        for entry in &entries {
            let vehicles = stock.get(&entry.name()).or_else(|| stock.get(&entry.category));
            let vehicles = vehicles.ok_or_else(|| format!("{}: no stock is given for it", entry.name()))?;
            let id = self.add_entry(entry, vehicles)?;
            if known.insert(entry.name(), id).is_some() {
                return Err(format!("line {}: {} is there twice", entry.line, entry.name()));
            }
            let timetable = &self.timetables()[&id];
            let is_beyond = |call: &Call| self.control().station(call.station).is_some_and(|station| station.is_beyond);
            let (first, last) = (timetable.calls[0], timetable.calls[timetable.calls.len() - 1]);
            let loose = |station, minute, vehicles| Loose { timetable: id, station, minute, vehicles };
            if !is_beyond(&first) {
                beginning.push(loose(first.station, first.departure, vehicles.clone()));
            }
            // With the locomotives that it changes on its way.
            let mut at_end = vehicles.clone();
            for call in &timetable.calls {
                let Some(engine) = call.engine else { continue };
                changes.push(Change { minute: call.arrival, call: *call, brings: at_end.clone(), takes: engine });
                at_end = changed(&at_end, engine);
            }
            if !is_beyond(&last) {
                ending.push(loose(last.station, last.arrival, at_end));
            }
        }
        for entry in &entries {
            if let Some(then) = &entry.then {
                let (own, next) = (known[&entry.name()], known.get(then));
                let next = *next.ok_or_else(|| format!("line {}: there is no train {then}", entry.line))?;
                self.change_timetable(own, |timetable| timetable.next = Some(next));
            }
        }
        self.link(&ending, &mut beginning, &mut notes);
        let now = self.time().minute();
        // Whatever sets out before the train that becomes it has come stands there from the beginning.
        for first in beginning {
            let period = self.timetables()[&first.timetable].period();
            let before = self.timetables().values().find(|own| own.next == Some(first.timetable));
            let comes = before.and_then(|own| Some((own.calls.last()?.arrival - now).rem_euclid(own.period())));
            if comes.is_none_or(|comes| comes > (first.minute - now).rem_euclid(period)) {
                self.station_train(&first, &mut notes);
            }
        }
        self.station_engines(changes, &mut notes);
        Ok(notes)
    }

    fn parse(&self, text: &str) -> Result<(Vec<Entry>, Stock), String> {
        let (mut entries, mut stock): (Vec<Entry>, HashMap<_, _>) = (Vec::new(), HashMap::new());
        for (i, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or_default().trim();
            let fail = |why: &str| Err(format!("line {}: {why}: {line}", i + 1));
            if line.is_empty() {
                continue;
            }
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match (word, entries.last_mut()) {
                ("stock", _) => {
                    let Some((whose, icons)) = rest.split_once('=') else { return fail("there is no =") };
                    let vehicles: Option<Vec<Vehicle>> = icons.split_whitespace().map(vehicle_named).collect();
                    let Some(vehicles) = vehicles.filter(|all| !all.is_empty()) else {
                        return fail("there is no such vehicle");
                    };
                    stock.insert(whose.trim().to_owned(), vehicles.iter().flat_map(|one| one.unit()).collect());
                }
                ("train", _) => {
                    let Some((category, number)) = rest.trim().rsplit_once(' ') else {
                        return fail("it has no number");
                    };
                    let Ok(number) = number.parse() else { return fail("this is no number") };
                    let category = category.trim().to_owned();
                    entries.push(Entry { category, number, calls: Vec::new(), every: None, then: None, line: i + 1 });
                }
                (_, None) => return fail("a train has to come first"),
                ("every", Some(entry)) => match rest.trim().parse() {
                    Ok(minutes) if minutes > 0 => entry.every = Some(minutes),
                    _ => return fail("this is no number of minutes"),
                },
                ("engine", Some(entry)) => match (Engine::named(rest.trim()), entry.calls.last_mut()) {
                    (None, _) => return fail("there is no such locomotive"),
                    (_, None) => return fail("a station has to come first"),
                    (engine, Some(call)) => call.engine = engine,
                },
                ("then", Some(entry)) => entry.then = Some(rest.trim().to_owned()),
                (_, Some(entry)) => {
                    entry.calls.push(self.parse_call(line).map_err(|why| format!("line {}: {why}: {line}", i + 1))?)
                }
            }
        }
        Ok((entries, stock))
    }

    fn parse_call(&self, line: &str) -> Result<Written, String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let is_time = |word: &str| word.contains(':');
        let from = words.iter().position(|word| is_time(word)).unwrap_or(words.len());
        let name = words[..from].join(" ");
        let found = self.control().stations().iter().find(|station| station.name.as_deref() == Some(&name));
        let station = found.ok_or_else(|| format!("there is no station {name}"))?;
        let minutes: Option<Vec<i64>> =
            words[from..].iter().take_while(|word| is_time(word)).map(|word| read_minute(word)).collect();
        let minutes = minutes.ok_or("this is no time")?;
        let platform = match words[from + minutes.len()..] {
            [] => None,
            [number] => Some(number.parse().map_err(|_| "this is no platform")?),
            _ => return Err("there is too much".into()),
        };
        let times = match minutes[..] {
            [] => None,
            [one] => Some((one, one)),
            [arrival, departure] => Some((arrival, departure)),
            _ => return Err("there are too many times".into()),
        };
        if times.is_none() && !station.is_beyond {
            return Err("only stations beyond the map may have no time".into());
        }
        Ok(Written { station: station.id, times, platform, engine: None })
    }

    /// Adds one of them. Its times go on after midnight, and those beyond the map are worked out.
    fn add_entry(&mut self, entry: &Entry, vehicles: &[Vehicle]) -> Result<i32, String> {
        let fail = |why: &str| Err(format!("{} in line {}: {why}", entry.name(), entry.line));
        let Some(category) = self.categories().all().iter().find(|own| own.name == entry.category) else {
            return fail("there is no such category");
        };
        let category = category.id;
        let mut before: Option<i64> = None;
        let mut calls: Vec<Call> = Vec::new();
        for Written { station, times, platform, engine } in &entry.calls {
            let mut later = |minute: i64| {
                let minute = before.map_or(minute, |before| before + (minute - before).rem_euclid(DAY));
                before = Some(minute);
                minute
            };
            let (arrival, departure) = times.map_or((0, 0), |(arrival, departure)| (later(arrival), later(departure)));
            let stay = Call::USUAL_STAY.min((departure - arrival).max(1) * 60);
            calls.push(Call { station: *station, platform: *platform, arrival, departure, stay, engine: *engine });
        }
        let last = calls.len().max(1) - 1;
        let is_open = |i: usize| entry.calls[i].times.is_none();
        if (1..last).any(is_open) {
            return fail("only its first and its last station may have no time");
        }
        if entry.calls[last].engine.is_some() {
            return fail("it ends where it is to get another locomotive");
        }
        if last == 0 || (last == 1 && is_open(0) && is_open(1)) {
            return fail("it needs two stations, one of them with a time");
        }
        // The first departure is on the first day, also where that is worked out.
        for call in &mut calls {
            call.arrival += DAY;
            call.departure += DAY;
        }
        let id = self.add_timetable();
        let icons = vehicles.iter().map(|vehicle| vehicle.icon.to_owned()).collect();
        self.change_timetable(id, |own| {
            (own.category, own.number, own.every) = (category, entry.number, entry.every);
            (own.calls, own.goes_back, own.vehicles) = (calls, false, icons);
        });
        let guessed = self.estimate_times(id).map_err(|why| format!("{}: {why}", entry.name()))?;
        let is_beyond_first = self.control().station(entry.calls[0].station).is_some_and(|station| station.is_beyond);
        self.change_timetable(id, |own| {
            if is_open(0) {
                own.calls[0].departure = own.calls[1].arrival - (guessed[1].arrival - guessed[0].departure);
                own.calls[0].arrival = own.calls[0].departure;
            }
            if is_open(last) {
                let takes = guessed[last].arrival - guessed[last - 1].departure;
                own.calls[last].arrival = own.calls[last - 1].departure + takes;
                own.calls[last].departure = own.calls[last].arrival;
            }
            let days = own.calls[0].departure.div_euclid(DAY) * DAY;
            for call in &mut own.calls {
                call.arrival -= days;
                call.departure -= days;
            }
            if !is_beyond_first {
                own.vehicles.clear();
            }
        });
        match self.timetables()[&id].find_problem() {
            Some((_, problem)) => fail(problem),
            None => Ok(id),
        }
    }

    /// Lets every train that ends on the map go on as the next one that begins there with the same vehicles and has none yet.
    fn link(&mut self, ending: &[Loose], beginning: &mut [Loose], notes: &mut Vec<String>) {
        let mut taken: HashSet<i32> = self.timetables().values().filter_map(|own| own.next).collect();
        beginning.sort_by_key(|first| first.minute);
        let mut ending: Vec<&Loose> = ending.iter().collect();
        ending.sort_by_key(|last| last.minute.rem_euclid(DAY));
        for last in ending {
            if self.timetables()[&last.timetable].next.is_some() {
                continue;
            }
            let icons = |loose: &Loose| icons_of(&loose.vehicles);
            let wait = |first: &&Loose| {
                let period = self.timetables()[&first.timetable].period();
                (first.minute - last.minute - TURN_ROUND).rem_euclid(period)
            };
            let fits = |first: &&Loose| {
                first.station == last.station && !taken.contains(&first.timetable) && icons(first) == icons(last)
            };
            let next = beginning.iter().filter(fits).min_by_key(wait).map(|first| first.timetable);
            if let Some(next) = next {
                taken.insert(next);
            } else {
                let name = self.name_of_timetable(&self.timetables()[&last.timetable]);
                let station = self.station_named(last.station).unwrap_or_default();
                notes.push(format!("{name} ends in {station} and stays there: no train sets out with its vehicles"));
            }
            self.change_timetable(last.timetable, |own| own.next = next);
        }
    }

    /// Puts a train where it is to set out from.
    fn station_train(&mut self, first: &Loose, notes: &mut Vec<String>) {
        let name = self.name_of_timetable(&self.timetables()[&first.timetable]);
        let calls = &self.timetables()[&first.timetable].calls;
        let train = made_of(&first.vehicles);
        let at_platform = self.free_place(&calls[0], &calls[1], &train);
        // Or else it waits aside until shortly before it leaves.
        let Some(place) = at_platform.or_else(|| self.place_aside(&calls[0], &train)) else {
            let station = self.station_named(first.station).unwrap_or_default();
            notes.push(format!("{name} finds no free track in {station} at {}", show_minute(first.minute)));
            return;
        };
        if let Ok(train) = self.place(place, true, &first.vehicles) {
            self.give_timetable(train, Some(first.timetable));
            if at_platform.is_none() {
                self.wait_aside(train);
            }
        }
    }

    /// A place for a train on a track without a platform from which it gets to where it sets out.
    fn place_aside(&self, call: &Call, train: &Train) -> Option<TrackPosition> {
        let station = self.control().station(call.station)?;
        let vehicles: Vec<Vehicle> = train.vehicles().collect();
        let places = self.places_at(call, train.length(), false);
        let mut tracks: Vec<_> = station.tracks.iter().filter(|track| track.platforms.is_empty()).collect();
        tracks.sort_by(|a, b| a.length.total_cmp(&b.length));
        // Those that others pass on their ways come last.
        let busy = self.busy_track(station);
        tracks.sort_by_key(|track| track.segments.iter().any(|segment| busy.contains(segment)));
        tracks.iter().filter_map(|track| self.network().find(track.place, 1.0)).find(|middle| {
            let is_free = self.find_problem(*middle, &vehicles).is_none();
            is_free.then(|| self.stand(*middle, &vehicles)).flatten().is_some_and(|put| {
                places.iter().any(|place| self.way_round(&put, place, &Blocked::default()).is_some())
            })
        })
    }

    /// Puts up the locomotives that trains take before others have left as many of them.
    fn station_engines(&mut self, mut changes: Vec<Change>, notes: &mut Vec<String>) {
        let now = self.time().minute();
        changes.sort_by_key(|change| (change.minute - now).rem_euclid(DAY));
        // How many of each wait in each station, and the fewest there have been.
        let mut waiting: BTreeMap<(i32, &'static str), (i32, i32)> = BTreeMap::new();
        for Change { call, brings, takes, .. } in &changes {
            let (count, least) = waiting.entry((call.station, takes.icon())).or_default();
            *count -= 1;
            *least = (*least).min(*count);
            for engine in brings.iter().filter(|vehicle| vehicle.is_powered()) {
                waiting.entry((call.station, engine.icon)).or_default().0 += 1;
            }
        }
        for ((station, icon), (_, least)) in waiting {
            let Some(change) = changes.iter().find(|own| own.call.station == station && own.takes.icon() == icon)
            else {
                continue;
            };
            for _ in least..0 {
                if !self.station_engine(change) {
                    let name = self.station_named(station).unwrap_or_default();
                    notes.push(format!("{name} has no free track for a locomotive {icon} to wait on"));
                }
            }
        }
    }

    /// Puts a locomotive on a track that it can get from to where trains wait for it. False if there is none.
    fn station_engine(&mut self, Change { call, brings, takes, .. }: &Change) -> bool {
        let coaches = made_of(brings);
        let places = self.places_at(call, coaches.length(), false);
        let Some(station) = self.control().station(call.station) else { return false };
        let mut tracks: Vec<_> = station.tracks.iter().filter(|track| track.platforms.is_empty()).collect();
        // The long ones are for goods trains, and those that others pass on their ways come last.
        tracks.sort_by(|a, b| a.length.total_cmp(&b.length));
        let busy = self.busy_track(station);
        tracks.sort_by_key(|track| track.segments.iter().any(|segment| busy.contains(segment)));
        let middles: Vec<TrackPosition> =
            tracks.into_iter().filter_map(|track| self.network().find(track.place, 1.0)).collect();
        // Those with a timetable will be gone some time.
        let parked = self.trains().values().filter(|train| train.run.is_none()).flat_map(Train::segments);
        let parked = Blocked::by_standing(parked.collect());
        for middle in middles {
            let Ok(id) = self.place(middle, true, &[takes.vehicle()]) else { continue };
            let gets_there = places.iter().any(|place| self.way_round(self.train(id), place, &parked).is_some());
            if gets_there {
                self.train_mut(id).is_spare = true;
                return true;
            }
            self.remove(id);
        }
        false
    }
}
