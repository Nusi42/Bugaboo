//! The virus check of stored files (ATT-05, ADR-0052): the state of a stored content, why a file
//! still waits, the address of the scanner and the numbers of the check.
//!
//! The state belongs to the stored content (its SHA-256), not to an attachment: a second upload of
//! content that was held back is held back at once, and clean content is not checked again by the
//! same version of the scanner. [`CheckState::is_given`] is the one rule of whether a file may
//! leave the server; every path that gives a file asks it (ADR-0052, decision 3).

use jiff::{SignedDuration, Timestamp};

use crate::personal::Entity;
use crate::security_log::Digest;

/// How long a file that waits for its check waits before the first new try when the scanner did
/// not give a usable answer; every try after it waits twice as long as the one before
/// (ADR-0052, decision 4).
pub const CHECK_WAIT_FIRST: SignedDuration = SignedDuration::from_mins(1);

/// The longest wait between two tries of the check of one file.
pub const CHECK_WAIT_MOST: SignedDuration = SignedDuration::from_hours(1);

/// The most characters of the name a scanner gives what it found, and of the version it reports:
/// both are text from another program, kept and shown only within this length.
pub const SCANNER_TEXT_MAX_CHARS: usize = 200;

/// The most characters of the address of the scanner.
pub const SCANNER_ADDRESS_MAX_CHARS: usize = 300;

/// How many files stored before the check was switched on one step of their check takes
/// (ADR-0052, decision 6): a step is short, and the next one follows at once.
pub const STORED_BEFORE_STEP_FILES: u64 = 50;

/// What a Unix socket address starts with: `unix:/run/clamav/clamd.ctl`.
pub const UNIX_SOCKET_PREFIX: &str = "unix:";

words! {
    /// Where the check of a stored content stands.
    pub enum CheckState {
        /// Stored while the check was off, or let through when it was switched off. Given as
        /// before: it was given before (ADR-0052, decision 6).
        Unchecked => "unchecked",
        /// New while the check is on, and not checked yet: nobody can get it.
        Waiting => "waiting",
        /// The scanner found nothing.
        Clean => "clean",
        /// The scanner found something harmful: nobody can get it, ever.
        HeldBack => "held-back",
    }
}

words_in_api!(
    CheckState as "FileCheck",
    "Where the virus check of a file stands: unchecked (stored before the check was on), waiting for its check, clean, or held back."
);

impl CheckState {
    /// Whether a file of this state may be given to anybody: downloaded, previewed, read for
    /// search or put into a file of a person's data. The one rule of it (ADR-0052, decision 3).
    #[must_use]
    pub const fn is_given(self) -> bool {
        matches!(self, Self::Unchecked | Self::Clean)
    }

    /// The state of content that has no row of its check: stored before the check was ever on.
    #[must_use]
    pub fn of(check: Option<&FileCheck>) -> Self {
        check.map_or(Self::Unchecked, |check| check.state)
    }
}

words! {
    /// Why the last try of a check gave no answer that counts: the file waits.
    pub enum CheckProblem {
        /// The scanner could not be reached or closed the connection.
        NoAnswer => "no-answer",
        /// The scanner did not answer within the time limit.
        TooLate => "too-late",
        /// The scanner answered something that is neither clean nor found, or too much.
        StrangeAnswer => "strange-answer",
        /// The scanner takes no file this big (its stream limit is lower than the file).
        TooBig => "too-big",
    }
}

words_in_api!(
    CheckProblem as "VirusCheckProblem",
    "Why files wait for their virus check: the scanner did not answer, answered too late, answered something else than clean or found, or takes no file this big."
);

/// The check of one stored content.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct FileCheck {
    /// The SHA-256 of the content.
    #[not_personal]
    pub hash: Digest,
    /// Where it stands.
    #[not_personal]
    pub state: CheckState,
    /// When the scanner answered clean or found.
    #[not_personal]
    pub checked_at: Option<Timestamp>,
    /// The version the scanner reported when it answered.
    #[not_personal]
    pub scanner: Option<ScannerText>,
    /// The name the scanner gave what it found, for content that is held back.
    #[not_personal]
    pub finding: Option<ScannerText>,
    /// Why the last try gave no answer that counts, while the file waits.
    #[not_personal]
    pub problem: Option<CheckProblem>,
    /// Since when the tries of this content give no answer that counts.
    #[not_personal]
    pub failing_since: Option<Timestamp>,
}

impl FileCheck {
    /// New content while the check is on: it waits.
    #[must_use]
    pub const fn waiting(hash: Digest) -> Self {
        Self {
            hash,
            state: CheckState::Waiting,
            checked_at: None,
            scanner: None,
            finding: None,
            problem: None,
            failing_since: None,
        }
    }

    /// The content after the scanner answered: clean, or held back with what it found.
    #[must_use]
    pub fn answered(
        hash: Digest,
        finding: Option<ScannerText>,
        scanner: ScannerText,
        at: Timestamp,
    ) -> Self {
        Self {
            hash,
            state: if finding.is_some() {
                CheckState::HeldBack
            } else {
                CheckState::Clean
            },
            checked_at: Some(at),
            scanner: Some(scanner),
            finding,
            problem: None,
            failing_since: None,
        }
    }

    /// The content after a try that gave no answer that counts: its state stays, and the problem
    /// and the moment the failures began are kept.
    #[must_use]
    pub fn failed(mut self, problem: CheckProblem, at: Timestamp) -> Self {
        self.problem = Some(problem);
        self.failing_since = Some(self.failing_since.unwrap_or(at));
        self
    }
}

/// The wait before the next try after a try that waited `last` (none for the first try): twice
/// the last, from [`CHECK_WAIT_FIRST`] up to [`CHECK_WAIT_MOST`].
#[must_use]
pub fn next_wait(last: Option<SignedDuration>) -> SignedDuration {
    last.and_then(|last| last.checked_mul(2))
        .map_or(CHECK_WAIT_FIRST, |doubled| {
            doubled.clamp(CHECK_WAIT_FIRST, CHECK_WAIT_MOST)
        })
}

/// What the files that wait for their check come to: how many, and why the oldest failure began.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaitingFiles {
    /// How many stored contents wait.
    pub count: u64,
    /// Why the newest failed try of a waiting content gave no answer that counts.
    pub problem: Option<CheckProblem>,
    /// Since when the tries of waiting contents give no answer that counts.
    pub failing_since: Option<Timestamp>,
}

/// Where the scanner is reached: a TCP address, or a Unix socket on Linux.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScannerAddress {
    /// A host and a port: `clamav.example:3310`, `192.0.2.7:3310`, `[2001:db8::7]:3310`.
    Tcp {
        /// The host name or address, without brackets.
        host: String,
        /// The port.
        port: u16,
    },
    /// The path of a Unix socket (Linux only): `unix:/run/clamav/clamd.ctl`.
    Unix(String),
}

impl ScannerAddress {
    /// The address written as `text`, if it is one: `host:port`, `[v6]:port`, or on Linux
    /// `unix:` with an absolute path. Spaces around it do not count.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty()
            || text.chars().count() > SCANNER_ADDRESS_MAX_CHARS
            || text.chars().any(char::is_control)
        {
            return None;
        }
        if let Some(path) = text.strip_prefix(UNIX_SOCKET_PREFIX) {
            return (cfg!(target_os = "linux") && path.starts_with('/') && path.len() > 1)
                .then(|| Self::Unix(path.to_owned()));
        }
        let (host, port) = text.rsplit_once(':')?;
        let port = port.parse::<u16>().ok().filter(|port| *port != 0)?;
        let host = match host.strip_prefix('[') {
            Some(inner) => inner
                .strip_suffix(']')
                .filter(|inner| inner.contains(':'))?,
            None if host.contains(':') => return None,
            None => host,
        };
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b".-:_".contains(&byte);
        (!host.is_empty() && host.bytes().all(plain)).then(|| Self::Tcp {
            host: host.to_owned(),
            port,
        })
    }
}

impl std::fmt::Display for ScannerAddress {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tcp { host, port } if host.contains(':') => write!(formatter, "[{host}]:{port}"),
            Self::Tcp { host, port } => write!(formatter, "{host}:{port}"),
            Self::Unix(path) => write!(formatter, "{UNIX_SOCKET_PREFIX}{path}"),
        }
    }
}

/// Text the scanner wrote (the version it reports, the name it gives what it found), as it may be
/// kept and shown: without control or format characters, its spaces at both ends removed, at most
/// [`SCANNER_TEXT_MAX_CHARS`] long.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScannerText(String);

impl ScannerText {
    /// The text the scanner sent, as it may be kept; `None` when nothing is left.
    #[must_use]
    pub fn new(sent: &str) -> Option<Self> {
        let kept: String = sent
            .trim()
            .chars()
            .filter(|c| !c.is_control() && !crate::text::is_invisible_format(*c))
            .take(SCANNER_TEXT_MAX_CHARS)
            .collect();
        let kept = kept.trim();
        (!kept.is_empty()).then(|| Self(kept.to_owned()))
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// The words of a program about itself and about a file (`ClamAV 1.4.1`, `Win.Test.EICAR_HDB-1`):
// nothing in them says anything about a person.
impl crate::personal::NotPersonal for ScannerText {}

#[cfg(test)]
mod tests {
    use super::*;

    fn tcp(host: &str, port: u16) -> ScannerAddress {
        ScannerAddress::Tcp {
            host: host.to_owned(),
            port,
        }
    }

    #[test]
    fn att_05_only_unchecked_and_clean_files_are_given() {
        let given: Vec<_> = CheckState::ALL
            .iter()
            .copied()
            .filter(|state| state.is_given())
            .collect();
        assert_eq!(given, [CheckState::Unchecked, CheckState::Clean]);
        assert_eq!(CheckState::of(None), CheckState::Unchecked);
    }

    #[test]
    fn att_05_the_wait_doubles_from_a_minute_up_to_an_hour() {
        assert_eq!(next_wait(None), CHECK_WAIT_FIRST);
        assert_eq!(
            next_wait(Some(CHECK_WAIT_FIRST)),
            SignedDuration::from_mins(2)
        );
        assert_eq!(
            next_wait(Some(SignedDuration::from_mins(40))),
            CHECK_WAIT_MOST
        );
        assert_eq!(next_wait(Some(CHECK_WAIT_MOST)), CHECK_WAIT_MOST);
        assert_eq!(next_wait(Some(SignedDuration::ZERO)), CHECK_WAIT_FIRST);
    }

    #[test]
    fn att_05_a_failure_keeps_the_state_and_the_moment_the_failures_began() {
        let hash = Digest::from_slice(&[7; 32]).unwrap();
        let first: Timestamp = "2027-03-01T10:00:00Z".parse().unwrap();
        let later: Timestamp = "2027-03-01T11:00:00Z".parse().unwrap();
        let failed = FileCheck::waiting(hash)
            .failed(CheckProblem::NoAnswer, first)
            .failed(CheckProblem::TooLate, later);
        assert_eq!(failed.state, CheckState::Waiting);
        assert_eq!(failed.problem, Some(CheckProblem::TooLate));
        assert_eq!(failed.failing_since, Some(first));
        let text = |sent: &str| ScannerText::new(sent).unwrap();
        let found = FileCheck::answered(hash, Some(text("Eicar")), text("ClamAV"), later);
        assert_eq!(found.state, CheckState::HeldBack);
        assert_eq!(found.problem, None);
    }

    #[test]
    fn att_05_an_address_is_a_host_and_a_port_or_a_socket_on_linux() {
        assert_eq!(
            ScannerAddress::parse(" clamav.example:3310 "),
            Some(tcp("clamav.example", 3310))
        );
        assert_eq!(
            ScannerAddress::parse("192.0.2.7:3310"),
            Some(tcp("192.0.2.7", 3310))
        );
        assert_eq!(
            ScannerAddress::parse("[2001:db8::7]:3310"),
            Some(tcp("2001:db8::7", 3310))
        );
        for wrong in [
            "",
            "clamav.example",
            "clamav.example:0",
            "clamav.example:99999",
            "2001:db8::7:3310",
            "[]:3310",
            "http://clamav.example:3310",
            "clam av:3310",
            "unix:",
            "unix:relative/clamd.ctl",
        ] {
            assert_eq!(ScannerAddress::parse(wrong), None, "{wrong}");
        }
        let socket = ScannerAddress::parse("unix:/run/clamav/clamd.ctl");
        if cfg!(target_os = "linux") {
            assert_eq!(
                socket,
                Some(ScannerAddress::Unix("/run/clamav/clamd.ctl".to_owned()))
            );
        } else {
            assert_eq!(socket, None);
        }
        for written in ["clamav.example:3310", "[2001:db8::7]:3310"] {
            let address = ScannerAddress::parse(written).unwrap();
            assert_eq!(address.to_string(), written);
        }
    }

    #[test]
    fn att_05_text_of_the_scanner_is_kept_short_and_plain() {
        let kept = |sent: &str| ScannerText::new(sent).map(|text| text.as_str().to_owned());
        assert_eq!(
            kept(" Win.Test.EICAR_HDB-1 ").as_deref(),
            Some("Win.Test.EICAR_HDB-1")
        );
        assert_eq!(kept("a\u{1b}[31mb\u{202E}c").as_deref(), Some("a[31mbc"));
        assert_eq!(kept(" \n "), None);
        assert_eq!(
            kept(&"x".repeat(SCANNER_TEXT_MAX_CHARS + 9)).map(|text| text.chars().count()),
            Some(SCANNER_TEXT_MAX_CHARS)
        );
    }
}
