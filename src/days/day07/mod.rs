//! Day 7: Finding the SHOVEL by solving the location instructions

use std::collections::{BTreeMap, HashMap};
use crate::utils;

#[cfg(feature = "viz")]
pub mod viz;

/// Exact fraction, always reduced with a positive denominator.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frac {
    n: i128,
    d: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

fn frac(n: i128, d: i128) -> Frac {
    let g = gcd(n, d).max(1);
    let s = if d < 0 { -1 } else { 1 };
    Frac { n: s * n / g, d: s * d / g }
}

impl Frac {
    fn zero() -> Frac {
        frac(0, 1)
    }

    fn is_zero(self) -> bool {
        self.n == 0
    }

    fn add(self, o: Frac) -> Frac {
        frac(self.n * o.d + o.n * self.d, self.d * o.d)
    }

    fn sub(self, o: Frac) -> Frac {
        frac(self.n * o.d - o.n * self.d, self.d * o.d)
    }

    fn mul(self, o: Frac) -> Frac {
        frac(self.n * o.n, self.d * o.d)
    }

    fn div(self, o: Frac) -> Frac {
        frac(self.n * o.d, self.d * o.n)
    }
}

/// One equation: `sum(coef[k] * point[k]) = rhs`. The x and y coordinates use the same
/// coefficients, so `rhs` holds both.
#[derive(Clone)]
struct Row {
    coef: BTreeMap<usize, Frac>,
    rhs: [Frac; 2],
}

/// `row -= f * other`
fn subtract(row: &mut Row, f: Frac, other: &Row) {
    for (&k, &v) in &other.coef {
        let nv = row.coef.get(&k).copied().unwrap_or(Frac::zero()).sub(f.mul(v));
        if nv.is_zero() {
            row.coef.remove(&k);
        } else {
            row.coef.insert(k, nv);
        }
    }
    row.rhs[0] = row.rhs[0].sub(f.mul(other.rhs[0]));
    row.rhs[1] = row.rhs[1].sub(f.mul(other.rhs[1]));
}

/// Turn every line into one equation. A name can show up on several lines, and each
/// line adds its own equation, so nothing is dropped.
fn read_constraints(input: &str) -> (HashMap<String, usize>, Vec<Row>) {
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut rows = Vec::new();

    for line in utils::lines(input) {
        let (name, rest) = line.split_once(" is ").expect("line must contain ' is '");
        let mut id = |s: &str| {
            let next = ids.len();
            *ids.entry(s.to_string()).or_insert(next)
        };
        let t = id(name);

        // (name, coefficient) pairs and the (x, y) right-hand side
        let (terms, rhs): (Vec<(usize, i128)>, [i128; 2]) = if let Some(coords) = rest.strip_prefix("at ") {
            // t = (x, y)
            (vec![(t, 1)], point(coords))
        } else if let Some(ends) = rest.strip_prefix("between ") {
            // t = (a + b) / 2  =>  2t - a - b = 0
            let (a, b) = ends.split_once(" and ").expect("between needs ' and '");
            (vec![(t, 2), (id(a), -1), (id(b), -1)], [0, 0])
        } else {
            // t = from + (dx, dy)  =>  t - from = (dx, dy)
            let (delta, from) = rest.split_once(" from ").expect("offset needs ' from '");
            (vec![(t, 1), (id(from), -1)], point(delta))
        };

        let mut coef = BTreeMap::new();
        for (k, c) in terms {
            let nv = coef.get(&k).copied().unwrap_or(Frac::zero()).add(frac(c, 1));
            coef.insert(k, nv);
        }
        coef.retain(|_, v: &mut Frac| !v.is_zero());
        rows.push(Row {
            coef,
            rhs: [frac(rhs[0], 1), frac(rhs[1], 1)],
        });
    }
    (ids, rows)
}

fn point(s: &str) -> [i128; 2] {
    let (x, y) = s.split_once(',').expect("point must be x,y");
    [x.parse().expect("bad x"), y.parse().expect("bad y")]
}

/// Gaussian elimination, one row at a time. Returns the solved rows keyed by their pivot
/// name, or `None` if the equations contradict each other.
fn solve(rows: Vec<Row>) -> Option<HashMap<usize, Row>> {
    let mut pivots: HashMap<usize, Row> = HashMap::new();
    for row in rows {
        if !eliminate(&mut pivots, row) {
            return None;
        }
    }
    Some(pivots)
}

/// Fold one more equation into the solved `pivots`. Returns `false` if it contradicts them.
fn eliminate(pivots: &mut HashMap<usize, Row>, mut row: Row) -> bool {
    // remove every column that already has a pivot
    while let Some(&col) = row.coef.keys().find(|k| pivots.contains_key(k)) {
        let f = row.coef[&col];
        let pivot = pivots[&col].clone();
        subtract(&mut row, f, &pivot);
    }

    if row.coef.is_empty() {
        return row.rhs[0].is_zero() && row.rhs[1].is_zero();
    }

    // make this row's first column the new pivot with coefficient 1
    let col = *row.coef.keys().next().expect("row is not empty");
    let f = row.coef[&col];
    for v in row.coef.values_mut() {
        *v = v.div(f);
    }
    row.rhs = [row.rhs[0].div(f), row.rhs[1].div(f)];

    // clear the new pivot column from the older pivot rows
    let older: Vec<usize> = pivots
        .iter()
        .filter(|(_, r)| r.coef.contains_key(&col))
        .map(|(&c, _)| c)
        .collect();
    for c in older {
        let g = pivots[&c].coef[&col];
        let mut r = pivots.remove(&c).expect("pivot exists");
        subtract(&mut r, g, &row);
        pivots.insert(c, r);
    }
    pivots.insert(col, row);
    true
}

/// Integer position of a name, if the solved system pins it down.
fn position(solved: &HashMap<usize, Row>, id: usize) -> Option<(i64, i64)> {
    let row = solved.get(&id)?;
    if row.coef.len() != 1 {
        return None;
    }
    let (x, y) = (row.rhs[0], row.rhs[1]);
    if x.d != 1 || y.d != 1 {
        return None;
    }
    Some((x.n as i64, y.n as i64))
}

/// Shared by both parts: solve for `name` and format it as `x,y`.
fn find(input: &str, name: &str) -> String {
    let (ids, rows) = read_constraints(input);
    let Some(solved) = solve(rows) else {
        return "inconsistent instructions".to_string();
    };
    let Some(&id) = ids.get(name) else {
        return format!("{name} not found");
    };
    match position(&solved, id) {
        Some((x, y)) => format!("{x},{y}"),
        None => format!("{name} undetermined"),
    }
}

pub fn part1(_input: &str) -> impl std::fmt::Display {
    find(_input, "SHOVEL")
}

pub fn part2(_input: &str) -> impl std::fmt::Display {
    find(_input, "X")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same text `-e` would load.
    fn example() -> String {
        crate::utils::clean(include_str!("example.txt"))
    }

    #[test]
    fn part1_example() {
        assert_eq!(part1(&example()).to_string(), "10185,13797");
    }

    #[test]
    #[ignore = "fill in expected answer"]
    // not used for this day
    fn part2_example() {
        assert_eq!(part2(&example()).to_string(), "TODO");
    }
}
