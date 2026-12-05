//! The client against a fake daemon that speaks the protocol (`bb_testing::clamd`): its answers,
//! its limits of size and time, and a daemon that is not there.

use std::time::{Duration, Instant};

use bb_app::files::{ChunkReader, FileBody, ScanAnswer, VirusScanner as _};
use bb_app::ports::BoxFuture;
use bb_core::file_check::{CheckProblem, ScannerAddress, ScannerText};
use bb_testing::clamd::{Behaviour, FOUND_NAME, FakeClamd, TEST_HARMFUL, VERSION};

use super::{ClamdScanner, STREAM_CHUNK_BYTES};

/// A short limit, so a fake that hangs ends the test in a moment.
const LIMIT: Duration = Duration::from_millis(500);

/// The pieces of a file, as a store reads them.
struct Pieces(Vec<Vec<u8>>);

impl ChunkReader for Pieces {
    fn next_chunk(&mut self) -> BoxFuture<'_, std::io::Result<Option<Vec<u8>>>> {
        let next = (!self.0.is_empty()).then(|| self.0.remove(0));
        Box::pin(async move { Ok(next) })
    }
}

fn body(pieces: Vec<Vec<u8>>) -> FileBody {
    FileBody {
        size: pieces.iter().map(|piece| piece.len() as u64).sum(),
        reader: Box::new(Pieces(pieces)),
    }
}

fn address_of(fake: &FakeClamd) -> ScannerAddress {
    ScannerAddress::parse(fake.address()).unwrap()
}

#[tokio::test]
async fn att_05_the_client_asks_the_version_and_reads_clean_and_found() {
    let fake = FakeClamd::start().await.unwrap();
    let address = address_of(&fake);
    let scanner = ClamdScanner::within(LIMIT);
    assert_eq!(
        scanner.version(&address).await,
        Ok(ScannerText::new(VERSION).unwrap())
    );
    let clean = scanner
        .scan(&address, body(vec![b"plain words".to_vec()]))
        .await;
    assert_eq!(clean, Ok(ScanAnswer::Clean));
    // The harmful part lies across two pieces and is found all the same.
    let (head, tail) = TEST_HARMFUL.as_bytes().split_at(10);
    let found = scanner
        .scan(&address, body(vec![head.to_vec(), tail.to_vec()]))
        .await;
    assert_eq!(
        found,
        Ok(ScanAnswer::Found(ScannerText::new(FOUND_NAME).unwrap()))
    );
    assert_eq!(fake.scans(), 2);
}

#[tokio::test]
async fn att_05_a_big_piece_goes_in_chunks_the_daemon_takes() {
    let fake = FakeClamd::start().await.unwrap();
    fake.behave(Behaviour::StreamLimit(STREAM_CHUNK_BYTES * 3));
    let address = address_of(&fake);
    let scanner = ClamdScanner::within(Duration::from_secs(10));
    let fits = vec![b'x'; STREAM_CHUNK_BYTES * 3];
    assert_eq!(
        scanner.scan(&address, body(vec![fits])).await,
        Ok(ScanAnswer::Clean)
    );
    // Over the daemon's stream limit: the file waits, and the reason says so.
    let over = vec![b'x'; STREAM_CHUNK_BYTES * 3 + 1];
    assert_eq!(
        scanner.scan(&address, body(vec![over])).await,
        Err(CheckProblem::TooBig)
    );
}

#[tokio::test]
async fn att_05_the_client_reads_a_bounded_answer_and_stops_at_its_time_limit() {
    let fake = FakeClamd::start().await.unwrap();
    let address = address_of(&fake);
    let scanner = ClamdScanner::within(LIMIT);
    // The fake that hangs: the client stops at its limit and the file waits.
    fake.behave(Behaviour::Hang);
    let started = Instant::now();
    assert_eq!(scanner.version(&address).await, Err(CheckProblem::TooLate));
    assert_eq!(
        scanner.scan(&address, body(vec![b"words".to_vec()])).await,
        Err(CheckProblem::TooLate)
    );
    assert!(started.elapsed() < LIMIT * 6, "{:?}", started.elapsed());
    // The fake that talks too much: the client reads no more than an answer may have.
    fake.behave(Behaviour::TalkTooMuch);
    assert_eq!(
        scanner.version(&address).await,
        Err(CheckProblem::StrangeAnswer)
    );
    assert_eq!(
        scanner.scan(&address, body(vec![b"words".to_vec()])).await,
        Err(CheckProblem::StrangeAnswer)
    );
}

#[tokio::test]
async fn att_05_a_daemon_that_closes_or_is_not_there_gives_no_answer() {
    let fake = FakeClamd::start().await.unwrap();
    let address = address_of(&fake);
    let scanner = ClamdScanner::within(LIMIT);
    fake.behave(Behaviour::Close);
    assert_eq!(scanner.version(&address).await, Err(CheckProblem::NoAnswer));
    assert_eq!(
        scanner.scan(&address, body(vec![b"words".to_vec()])).await,
        Err(CheckProblem::NoAnswer)
    );
    drop(fake);
    // Nobody listens there any more.
    assert!(scanner.version(&address).await.is_err());
}

#[test]
fn att_05_only_clean_and_found_count_as_answers() {
    use super::scan_answer;
    assert_eq!(scan_answer("stream: OK"), Ok(ScanAnswer::Clean));
    assert_eq!(scan_answer("stream: OK\n"), Ok(ScanAnswer::Clean));
    assert_eq!(
        scan_answer("stream: Eicar-Signature FOUND"),
        Ok(ScanAnswer::Found(
            ScannerText::new("Eicar-Signature").unwrap()
        ))
    );
    for strange in [
        "stream: FOUND",
        "stream:  FOUND",
        "OK",
        "stream: OK please",
        "lstat() failed. ERROR",
        "",
    ] {
        assert_eq!(
            scan_answer(strange),
            Err(CheckProblem::StrangeAnswer),
            "{strange}"
        );
    }
    assert_eq!(
        scan_answer("INSTREAM size limit exceeded. ERROR"),
        Err(CheckProblem::TooBig)
    );
}
