//! One `compact-counts` line, parsed strictly, and the invariants a
//! fixture line must hold (`compact_expected.rs`).
use super::{COUNTERS, Counts, Expected, Page, SELECTING, Value};

/// A line's page and counters: every key of the format exactly once, no
/// other; a known page; `rows` a decimal; each counter a decimal or
/// `unresolved`.
pub(super) fn parse_line(line: &str) -> Result<(Page, Counts), String> {
    let Some(fields) = line.strip_prefix("compact-counts ") else {
        return Err(format!("not a compact-counts line: {line:?}"));
    };
    let mut pairs = Vec::new();
    for field in fields.split(' ') {
        let (key, value) = field
            .split_once('=')
            .ok_or_else(|| format!("{field:?} is not key=value"))?;
        if pairs.iter().any(|&(seen, _)| seen == key) {
            return Err(format!("key {key} repeated"));
        }
        pairs.push((key, value));
    }
    let take = |key: &str| {
        pairs
            .iter()
            .find(|&&(seen, _)| seen == key)
            .map(|&(_, value)| value)
    };
    let known = |key: &&str| *key == "page" || *key == "rows" || COUNTERS.contains(key);
    if let Some((key, _)) = pairs.iter().find(|(key, _)| !known(key)) {
        return Err(format!("unknown key {key}"));
    }
    let page = take("page").ok_or("key page missing")?;
    page_known(page)?;
    let rows = take("rows").ok_or("key rows missing")?;
    let rows = decimal(rows).ok_or_else(|| format!("rows {rows:?} is not a decimal"))?;
    Ok(((page.to_owned(), rows), counters(&take)?))
}

fn counters<'a>(take: &impl Fn(&str) -> Option<&'a str>) -> Result<Counts, String> {
    let mut counts = [Value::Unresolved; 8];
    for (slot, key) in counts.iter_mut().zip(COUNTERS) {
        let value = take(key).ok_or_else(|| format!("key {key} missing"))?;
        *slot = match value {
            "unresolved" => Value::Unresolved,
            _ => Value::Count(
                decimal(value)
                    .ok_or_else(|| format!("{key} {value:?} is not a decimal or `unresolved`"))?,
            ),
        };
    }
    Ok(counts)
}

fn page_known(page: &str) -> Result<(), String> {
    let base = page.strip_suffix("-swept").unwrap_or(page);
    match base {
        "dashboard" | "list" | "messages" => Ok(()),
        _ => Err(format!(
            "page {page:?} is not dashboard, list or messages (optionally -swept)"
        )),
    }
}

fn decimal(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// The first invariant a line on `page` breaks, among its resolved
/// counters: each instance is mounted compact or refused at mount
/// (`mounted + refused_mount == instances`), no row is refused late,
/// and the dashboard and the list keep some row compact.
pub(super) fn broken_invariant(page: &str, counts: &Counts) -> Option<String> {
    let at = |key: &str| {
        let index = COUNTERS
            .iter()
            .position(|seen| *seen == key)
            .expect("a counter");
        match counts[index] {
            Value::Count(count) => Some(count),
            Value::Unresolved => None,
        }
    };
    let sum = at("mounted").zip(at("refused_mount")).map(|(a, b)| a + b);
    if let (Some(sum), Some(instances)) = (sum, at("instances"))
        && sum != instances
    {
        return Some(format!(
            "mounted + refused_mount {sum} != instances {instances}"
        ));
    }
    if at("late_refusals").is_some_and(|late| late != 0) {
        return Some("late_refusals above 0".to_owned());
    }
    let base = page.strip_suffix("-swept").unwrap_or(page);
    (SELECTING.contains(&base) && at("live") == Some(0)).then(|| format!("live 0 on {page}"))
}

/// Refuses list lines whose `mounted` differs by data size: the list
/// mounts its window, whatever the data.
pub(super) fn list_equal_across_sizes(expected: &Expected) -> Result<(), String> {
    let index = COUNTERS
        .iter()
        .position(|key| *key == "mounted")
        .expect("a counter");
    for page in ["list", "list-swept"] {
        let mounted: Vec<(u64, Value)> = expected
            .iter()
            .filter(|((name, _), _)| name == page)
            .map(|((_, rows), counts)| (*rows, counts[index]))
            .collect();
        if mounted.windows(2).any(|pair| pair[0].1 != pair[1].1) {
            return Err(format!("{page} mounted differs by data size: {mounted:?}"));
        }
    }
    Ok(())
}
