//! What the routes of *Recently opened* need (CFG-03): a signed-in person, for their own list.

use super::{Answer, Declared, Route, route};

/// The routes of *Recently opened*, by operation ID.
pub(super) const ROUTES: &[Route] = &[
    route(
        "listRecentlyOpened",
        Declared::SignedIn,
        Answer::NeverStored,
    ),
    route("openRecently", Declared::SignedIn, Answer::Ordinary),
];
