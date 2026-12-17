//! Whether a `cfg(…)` switches an item off where the tests run.

/// Whether attributes can switch an item off: a `cfg(…)` among them whose condition does not hold
/// where the tests run. `test` holds, because a test only runs under it (a module of tests that
/// clippy lets unwrap is written so), and so do `unix` and `windows`: the checks run on both
/// systems, so a test of one of them does run (the code for the other system has its own test). An
/// `any(…)` holds when one of its conditions does (`cfg(any(windows, test))`), an `all(…)` when all
/// do, unless it asks for `unix` and `windows` together, which no build is. A `feature`, a
/// `target_os`, a `not(…)` and any other condition switch the item off.
pub(super) fn has_cfg(attributes: &str) -> bool {
    attributes.match_indices("cfg(").any(|(at, word)| {
        let inside = &attributes[at + word.len()..];
        !holds(&inside[..closing(inside)])
    })
}

/// Whether the condition of a `cfg(…)` holds where the tests run (see [`has_cfg`]).
fn holds(condition: &str) -> bool {
    let condition = condition.trim();
    let inner = |name: &str| {
        condition
            .strip_prefix(name)
            .and_then(|rest| rest.trim_start().strip_prefix('('))
            .and_then(|rest| rest.strip_suffix(')'))
    };
    if let Some(any) = inner("any") {
        return arguments(any).into_iter().any(holds);
    }
    if let Some(all) = inner("all") {
        let all = arguments(all);
        // No build is for both systems at once.
        let both_systems = all.contains(&"unix") && all.contains(&"windows");
        return !both_systems && all.into_iter().all(holds);
    }
    matches!(condition, "test" | "unix" | "windows")
}

/// Where the `(` that `text` is inside closes: the position of its `)`, or the end.
fn closing(text: &str) -> usize {
    let mut depth = 0_usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' if depth == 0 => return index,
            ')' => depth -= 1,
            _ => {}
        }
    }
    text.len()
}

/// The conditions of an `any(…)` or `all(…)`, split at the commas of their own level.
fn arguments(list: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = list;
    while !rest.trim().is_empty() {
        let mut depth = 0_usize;
        let end = rest
            .char_indices()
            .find(|&(_, character)| match character {
                '(' => {
                    depth += 1;
                    false
                }
                ')' => {
                    depth = depth.saturating_sub(1);
                    false
                }
                ',' => depth == 0,
                _ => false,
            })
            .map_or(rest.len(), |(index, _)| index);
        found.push(rest[..end].trim());
        rest = rest.get(end + 1..).unwrap_or("");
    }
    found
}
