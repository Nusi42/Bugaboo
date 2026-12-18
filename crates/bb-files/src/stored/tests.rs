//! The one suite of the port `FileStore` (ATT-01, ATT-02, ATT-04, ATT-06; TEST-UPLOADS): every
//! step runs against the files on disk and against S3-compatible storage (a fake server of
//! `bb-testing`, in memory). Parts are put together in order, a finished file is stored once under
//! its hash, a file read back with other bytes is never given, and a file that is not there is
//! just not there. The last tests look at the layout on disk, at copies between the stores and at
//! what a backup reads.

use bb_core::id::{SequentialIds, UploadId};
use bb_testing::s3::{BUCKET, FakeS3};
use sha2::{Digest as _, Sha256};

use super::*;
use crate::S3Settings;
use crate::fixtures::picture;
use crate::objects::CONTENT;
use crate::s3::PART_BYTES;

/// The prefix of the keys in the fake bucket.
const PREFIX: &str = "tenant-a";

/// One store under test, with what it needs kept alive and a way to change a stored object behind
/// its back.
struct Rig {
    files: StoredFiles,
    /// The folder of the uploads (and, for the disk, of the files).
    folder: tempfile::TempDir,
    /// The fake server, for the store in S3-compatible storage.
    fake: Option<FakeS3>,
}

impl Rig {
    fn disk() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let files = StoredFiles::on_disk(folder.path(), PreviewCommand::in_process());
        Self {
            files,
            folder,
            fake: None,
        }
    }

    async fn s3() -> Self {
        let fake = FakeS3::start().await.unwrap();
        let folder = tempfile::tempdir().unwrap();
        let files = StoredFiles::in_s3(
            folder.path(),
            &s3_settings(&fake),
            PreviewCommand::in_process(),
        )
        .unwrap();
        Self {
            files,
            folder,
            fake: Some(fake),
        }
    }

    /// Both stores, the disk first.
    async fn both() -> [Self; 2] {
        [Self::disk(), Self::s3().await]
    }

    /// Puts `bytes` in place of the object `key`, behind the store's back.
    fn replace(&self, key: &str, bytes: &[u8]) {
        match &self.fake {
            Some(fake) => fake.replace(&format!("{PREFIX}/{key}"), bytes),
            None => std::fs::write(object_path(self.folder.path(), key), bytes).unwrap(),
        }
    }

    /// Every stored object (the files and the previews), by key.
    fn objects(&self) -> Vec<String> {
        let work = self.folder.path().join(PREVIEWS).join(WORK);
        match &self.fake {
            Some(fake) => fake
                .keys()
                .into_iter()
                .filter_map(|key| key.strip_prefix(&format!("{PREFIX}/")).map(str::to_owned))
                .collect(),
            None => [CONTENT, PREVIEWS]
                .iter()
                .flat_map(|top| walk(&self.folder.path().join(top)))
                .filter(|path| !path.starts_with(&work))
                .map(|path| {
                    path.strip_prefix(self.folder.path())
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/")
                })
                .collect(),
        }
    }
}

fn s3_settings(fake: &FakeS3) -> S3Settings {
    S3Settings {
        address: fake.address().to_owned(),
        bucket: BUCKET.to_owned(),
        region: "eu-central-1".to_owned(),
        prefix: format!("/{PREFIX}/"),
        key_id: "made-up-key".to_owned(),
        secret: zeroize::Zeroizing::new("made-up-secret".to_owned()),
    }
}

fn object_path(root: &Path, key: &str) -> PathBuf {
    key.split('/')
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

fn upload_ids() -> (UploadId, UploadId) {
    let mut source = SequentialIds::default();
    (
        UploadId::generate(&mut source).unwrap(),
        UploadId::generate(&mut source).unwrap(),
    )
}

fn digest_of(bytes: &[u8]) -> Digest {
    Digest::new(Sha256::digest(bytes).into())
}

/// Uploads `bytes` in one part and keeps them: the hash.
async fn store(files: &StoredFiles, upload: UploadId, bytes: &[u8]) -> Digest {
    files.begin_upload(upload).await.unwrap();
    files.write_part(upload, 0, bytes.to_vec()).await.unwrap();
    let inspected = files.inspect_upload(upload).await.unwrap();
    files.keep_upload(upload, inspected.hash).await.unwrap();
    inspected.hash
}

/// The whole of a file or preview, or `None` when it is not there; an error of the read is an
/// error.
async fn read(
    files: &StoredFiles,
    hash: Digest,
    target: LinkTarget,
) -> io::Result<Option<Vec<u8>>> {
    let Some(mut body) = files.open(hash, target).await? else {
        return Ok(None);
    };
    let mut all = Vec::new();
    while let Some(chunk) = body.reader.next_chunk().await? {
        all.extend(chunk);
    }
    assert_eq!(all.len() as u64, body.size);
    Ok(Some(all))
}

async fn read_all(files: &StoredFiles, hash: Digest) -> Option<Vec<u8>> {
    read(files, hash, LinkTarget::File).await.unwrap()
}

/// Every file below `folder`.
fn walk(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(walk(&path));
        } else {
            found.push(path);
        }
    }
    found
}

// The steps of the suite.

async fn parts_in_order(rig: &Rig) {
    let files = &rig.files;
    let (upload, _) = upload_ids();
    files.begin_upload(upload).await.unwrap();
    assert_eq!(files.received(upload).await.unwrap(), 0);
    assert_eq!(
        files
            .write_part(upload, 0, b"Hello, ".to_vec())
            .await
            .unwrap(),
        7
    );
    // The same part again, or one that skips ahead, says where the file stands.
    for offset in [0, 3, 20] {
        match files.write_part(upload, offset, b"x".to_vec()).await {
            Err(PartError::OutOfOrder { received }) => assert_eq!(received, 7),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        files
            .write_part(upload, 7, b"world".to_vec())
            .await
            .unwrap(),
        12
    );
    assert_eq!(files.received(upload).await.unwrap(), 12);
    let inspected = files.inspect_upload(upload).await.unwrap();
    assert_eq!(inspected.size, 12);
    assert_eq!(inspected.hash, digest_of(b"Hello, world"));
    files.discard_upload(upload).await.unwrap();
}

async fn parts_at_the_same_moment(rig: Rig) {
    let files = Arc::new(rig.files);
    let (upload, _) = upload_ids();
    files.begin_upload(upload).await.unwrap();
    let tries: Vec<_> = (0..8)
        .map(|_| {
            let files = Arc::clone(&files);
            tokio::spawn(async move { files.write_part(upload, 0, b"abcd".to_vec()).await })
        })
        .collect();
    let mut accepted = 0;
    for task in tries {
        accepted += usize::from(task.await.unwrap().is_ok());
    }
    assert_eq!(accepted, 1, "only one of them was at the offset");
    assert_eq!(files.received(upload).await.unwrap(), 4);
}

async fn stored_once(rig: &Rig) {
    let files = &rig.files;
    let (first, second) = upload_ids();
    let bytes = b"The printer jams on page two.".to_vec();
    let hash = digest_of(&bytes);
    for upload in [first, second] {
        assert_eq!(store(files, upload, &bytes).await, hash);
        // The upload is gone, the file is there: the second time, it was there already.
        assert_eq!(files.received(upload).await.unwrap(), 0);
        assert_eq!(read_all(files, hash).await.as_deref(), Some(&bytes[..]));
    }
    assert_eq!(rig.objects(), [content_key(&hash)]);
    assert!(walk(&rig.folder.path().join(UPLOADS)).is_empty());
    files.delete(hash).await.unwrap();
}

async fn a_big_file_in_parts(rig: &Rig) {
    let files = &rig.files;
    let (upload, _) = upload_ids();
    // More than one part of S3-compatible storage, in pieces that are not a whole part each.
    let bytes: Vec<u8> = (0..PART_BYTES + PART_BYTES / 3)
        .map(|index| u8::try_from(index % 251).unwrap())
        .collect();
    files.begin_upload(upload).await.unwrap();
    let mut offset = 0_u64;
    for piece in bytes.chunks(3 * 1024 * 1024) {
        offset = files
            .write_part(upload, offset, piece.to_vec())
            .await
            .unwrap();
    }
    let inspected = files.inspect_upload(upload).await.unwrap();
    files.keep_upload(upload, inspected.hash).await.unwrap();
    // Compared by hash, so a failure does not print megabytes.
    let read = read_all(files, inspected.hash).await.unwrap();
    assert_eq!(digest_of(&read), digest_of(&bytes));
    files.delete(inspected.hash).await.unwrap();
}

async fn other_bytes_are_never_given(rig: &Rig) {
    let files = &rig.files;
    let (upload, _) = upload_ids();
    let bytes = b"The invoice of March.".to_vec();
    let hash = store(files, upload, &bytes).await;
    for changed in [&b"The invoice of April."[..], b"The invoice", b""] {
        rig.replace(&content_key(&hash), changed);
        let before = files.read_failures();
        let error = read(files, hash, LinkTarget::File).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{changed:?}");
        assert_eq!(files.read_failures(), before + 1);
    }
    // Put right, it is given again.
    rig.replace(&content_key(&hash), &bytes);
    assert_eq!(read_all(files, hash).await, Some(bytes));
    files.delete(hash).await.unwrap();
}

async fn preview_and_clean_up(rig: &Rig) {
    let files = &rig.files;
    let (upload, _) = upload_ids();
    let hash = store(files, upload, &picture(800, 600, image::ImageFormat::Png)).await;
    assert_eq!(
        files
            .create_preview(hash, PreviewKind::Image)
            .await
            .unwrap(),
        PreviewStatus::Ready
    );
    let preview = read(files, hash, LinkTarget::Preview)
        .await
        .unwrap()
        .unwrap();
    assert!(preview.starts_with(b"\x89PNG"));
    assert_eq!(rig.objects().len(), 2, "{:?}", rig.objects());
    // Nothing is left in the work folder.
    assert!(walk(&rig.folder.path().join(PREVIEWS).join(WORK)).is_empty());

    files.delete(hash).await.unwrap();
    assert!(read_all(files, hash).await.is_none());
    assert!(
        read(files, hash, LinkTarget::Preview)
            .await
            .unwrap()
            .is_none()
    );
    assert!(rig.objects().is_empty());
}

async fn a_missing_file(rig: &Rig) {
    let files = &rig.files;
    let missing = Digest::new([1; 32]);
    assert!(read_all(files, missing).await.is_none());
    assert!(
        read(files, missing, LinkTarget::Preview)
            .await
            .unwrap()
            .is_none()
    );
    // Deleting what is not there is no error; a preview of it is none and starts no program.
    files.delete(missing).await.unwrap();
    assert_eq!(
        files
            .create_preview(missing, PreviewKind::Image)
            .await
            .unwrap(),
        PreviewStatus::Without
    );
}

async fn a_discarded_upload(rig: &Rig) {
    let files = &rig.files;
    let (upload, _) = upload_ids();
    files.begin_upload(upload).await.unwrap();
    files.write_part(upload, 0, b"abc".to_vec()).await.unwrap();
    files.discard_upload(upload).await.unwrap();
    files.discard_upload(upload).await.unwrap();
    assert!(walk(&rig.folder.path().join(UPLOADS)).is_empty());
    assert!(rig.objects().is_empty());
}

async fn holds(rig: &Rig) {
    let files = &rig.files;
    let hash = digest_of(b"held");
    let other = digest_of(b"another");
    let first = files.hold(hash).await;
    // The same file waits; a file of another first byte does not.
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(50), files.hold(hash))
            .await
            .is_err()
    );
    assert_ne!(hash.as_bytes()[0], other.as_bytes()[0]);
    drop(files.hold(other).await);
    drop(first);
    drop(files.hold(hash).await);
}

async fn room(rig: &Rig) {
    let files = &rig.files;
    assert!(files.has_room(1).await.unwrap(), "a byte fits");
    assert!(
        !files.has_room(u64::MAX).await.unwrap(),
        "more than the disk has does not"
    );
}

async fn check_now(rig: &Rig) {
    rig.files.check().await.unwrap();
    assert!(rig.objects().is_empty(), "the small object is gone again");
}

#[tokio::test]
async fn att_06_the_disk_and_the_s3_compatible_store_pass_the_same_suite() {
    for rig in Rig::both().await {
        parts_in_order(&rig).await;
        stored_once(&rig).await;
        a_big_file_in_parts(&rig).await;
        other_bytes_are_never_given(&rig).await;
        a_missing_file(&rig).await;
        a_discarded_upload(&rig).await;
        holds(&rig).await;
        room(&rig).await;
        check_now(&rig).await;
        preview_and_clean_up(&rig).await;
        parts_at_the_same_moment(rig).await;
    }
    let rig = Rig::s3().await;
    stored_once(&rig).await;
    assert!(rig.fake.as_ref().unwrap().every_request_signed());
}

#[tokio::test]
async fn att_01_parts_are_put_together_in_order_and_a_part_out_of_order_is_refused() {
    for rig in Rig::both().await {
        parts_in_order(&rig).await;
    }
}

#[tokio::test]
async fn att_01_two_parts_at_the_same_moment_are_put_one_after_the_other() {
    for rig in Rig::both().await {
        parts_at_the_same_moment(rig).await;
    }
}

#[tokio::test]
async fn att_02_a_file_is_stored_once_by_its_content() {
    for rig in Rig::both().await {
        stored_once(&rig).await;
    }
}

#[tokio::test]
async fn att_06_a_file_read_back_with_other_bytes_is_an_error_and_never_given() {
    for rig in Rig::both().await {
        other_bytes_are_never_given(&rig).await;
    }
}

#[tokio::test]
async fn att_01_a_discarded_upload_leaves_nothing_and_asking_again_is_no_error() {
    for rig in Rig::both().await {
        a_discarded_upload(&rig).await;
    }
}

#[tokio::test]
async fn att_04_a_preview_of_a_file_that_is_not_there_is_none_and_no_program_is_started() {
    for rig in Rig::both().await {
        a_missing_file(&rig).await;
    }
}

#[tokio::test]
async fn att_02_whoever_holds_a_file_keeps_the_others_of_that_file_waiting() {
    for rig in Rig::both().await {
        holds(&rig).await;
    }
}

#[tokio::test]
async fn att_01_a_part_has_room_on_a_disk_with_space_and_none_on_one_that_would_be_full() {
    for rig in Rig::both().await {
        room(&rig).await;
    }
}

#[tokio::test]
async fn att_02_a_copy_that_was_cut_short_is_replaced_and_deleting_removes_the_file() {
    let rig = Rig::disk();
    let files = &rig.files;
    let (upload, _) = upload_ids();
    let bytes = b"whole content".to_vec();
    let hash = digest_of(&bytes);
    // A file of the right name that is shorter than it should be.
    let path = object_path(rig.folder.path(), &content_key(&hash));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"whole").unwrap();
    assert_eq!(store(files, upload, &bytes).await, hash);
    assert_eq!(read_all(files, hash).await.as_deref(), Some(&bytes[..]));
    // The name is the hash, in a folder named by its first byte.
    let name = hex::encode(hash.as_bytes());
    assert!(path.ends_with(Path::new(CONTENT).join(&name[..2]).join(&name)));

    files.delete(hash).await.unwrap();
    assert!(read_all(files, hash).await.is_none());
    assert!(walk(&rig.folder.path().join(CONTENT)).is_empty());
}

#[tokio::test]
async fn att_06_files_are_copied_between_the_stores_and_checked() {
    let (disk, s3) = (Rig::disk(), Rig::s3().await);
    let (upload, other) = upload_ids();
    let hash = store(
        &disk.files,
        upload,
        &picture(64, 48, image::ImageFormat::Png),
    )
    .await;
    disk.files
        .create_preview(hash, PreviewKind::Image)
        .await
        .unwrap();
    let missing = Digest::new([7; 32]);

    assert_eq!(
        disk.files.copy_into(&s3.files, hash).await.unwrap(),
        Copied::Copied
    );
    assert_eq!(
        disk.files.copy_into(&s3.files, hash).await.unwrap(),
        Copied::There
    );
    assert_eq!(
        disk.files.copy_into(&s3.files, missing).await.unwrap(),
        Copied::Missing
    );
    assert_eq!(s3.objects(), disk.objects());

    // A file with other bytes in the source is not copied.
    let bad = store(&s3.files, other, b"a report").await;
    s3.replace(&content_key(&bad), b"a rapport");
    let error = s3.files.copy_into(&disk.files, bad).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(read_all(&disk.files, bad).await.is_none());
    assert!(walk(&disk.folder.path().join(PREVIEWS).join(WORK)).is_empty());
}

#[tokio::test]
async fn att_06_a_backup_reads_the_files_from_either_store_and_a_restore_puts_them_back() {
    for rig in Rig::both().await {
        let (upload, _) = upload_ids();
        let bytes = b"kept in a backup".to_vec();
        let hash = store(&rig.files, upload, &bytes).await;
        let work = tempfile::tempdir().unwrap();
        let fetched = rig.files.fetch(hash, work.path()).await.unwrap();
        assert_eq!(fetched.len(), 1, "no preview: only the file");
        let (key, path) = &fetched[0];
        assert_eq!(key, &content_key(&hash));
        assert_eq!(std::fs::read(path).unwrap(), bytes);

        let copy = work.path().join("restored");
        std::fs::copy(path, &copy).unwrap();
        rig.files.delete(hash).await.unwrap();
        rig.files.put_back(key, &copy).await.unwrap();
        assert_eq!(read_all(&rig.files, hash).await, Some(bytes));
        // A member that names no stored file is refused.
        for wrong in ["content/../keys", "keys/master.key", "content/aa/bb"] {
            assert!(rig.files.put_back(wrong, &copy).await.is_err(), "{wrong}");
        }
    }
}

#[tokio::test]
async fn ops_07_a_backup_counts_the_previews_and_copies_only_what_lies_elsewhere() {
    for rig in Rig::both().await {
        let (upload, _) = upload_ids();
        let hash = store(&rig.files, upload, b"a picture with a preview").await;
        let preview = preview_key(&hash);
        if let Some(folder) = object_path(rig.folder.path(), &preview).parent() {
            std::fs::create_dir_all(folder).unwrap();
        }
        rig.replace(&preview, &[1; 300]);
        let room = rig.files.room(&[hash]).await.unwrap();
        assert_eq!(room.previews, 300);
        assert_eq!(
            room.in_place,
            rig.fake.is_none(),
            "only the disk is read in place"
        );
    }
}

#[test]
fn ops_07_two_folders_of_one_disk_are_one_disk() {
    let root = tempfile::tempdir().unwrap();
    let (work, backups) = (root.path().join("work"), root.path().join("backups"));
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&backups).unwrap();
    let disks = backup_room(&work, &backups).unwrap();
    assert!(disks.one_disk);
    assert_eq!(disks.work > 0, disks.folder > 0);
}

/// A store that answers the sizes of previews, a few at a time, and fails the one of `failing`.
struct PreviewSizes {
    sizes: HashMap<String, u64>,
    failing: String,
    /// Whether every request fails.
    failing_all: bool,
    asking: std::sync::atomic::AtomicUsize,
    most_at_once: Arc<std::sync::atomic::AtomicUsize>,
}

impl Objects for PreviewSizes {
    fn size<'a>(&'a self, key: &'a str) -> BoxFuture<'a, io::Result<Option<u64>>> {
        use std::sync::atomic::Ordering::SeqCst;
        Box::pin(async move {
            let now = self.asking.fetch_add(1, SeqCst) + 1;
            self.most_at_once.fetch_max(now, SeqCst);
            tokio::task::yield_now().await;
            self.asking.fetch_sub(1, SeqCst);
            if self.failing_all || key == self.failing {
                return Err(io::Error::other("the storage did not answer"));
            }
            Ok(self.sizes.get(key).copied())
        })
    }

    fn put_file<'a>(&'a self, _: &'a str, _: &'a Path) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(async { Err(io::Error::other("only sizes")) })
    }

    fn open<'a>(&'a self, _: &'a str) -> BoxFuture<'a, io::Result<Option<FileBody>>> {
        Box::pin(async { Err(io::Error::other("only sizes")) })
    }

    fn local_path(&self, _: &str) -> Option<PathBuf> {
        None
    }

    fn delete<'a>(&'a self, _: &'a str) -> BoxFuture<'a, io::Result<()>> {
        Box::pin(async { Err(io::Error::other("only sizes")) })
    }

    fn place(&self) -> StorePlace {
        StorePlace::ThisComputer
    }
}

#[tokio::test]
async fn ops_07_a_preview_whose_size_is_not_answered_counts_as_the_biggest_one_there_can_be() {
    let hashes: Vec<Digest> = (0..100_u8).map(|byte| Digest::new([byte; 32])).collect();
    let sizes = hashes
        .iter()
        .enumerate()
        .map(|(at, hash)| (preview_key(hash), u64::try_from(at).unwrap() + 1))
        .collect();
    let objects = PreviewSizes {
        sizes,
        failing: preview_key(&hashes[3]),
        failing_all: false,
        asking: 0.into(),
        most_at_once: Arc::default(),
    };
    let most_at_once = Arc::clone(&objects.most_at_once);
    let folder = tempfile::tempdir().unwrap();
    let files = StoredFiles::with_objects(
        folder.path().to_path_buf(),
        Box::new(objects),
        PreviewCommand::in_process(),
    );
    let room = files.room(&hashes).await.unwrap();
    // 1 to 100, the fourth (4 bytes) counted as the biggest preview there can be.
    assert_eq!(room.previews, 5050 - 4 + preview::MAX_OUTPUT_BYTES);
    assert!(!room.in_place);
    let most_at_once = most_at_once.load(std::sync::atomic::Ordering::SeqCst);
    assert!(
        (2..=PREVIEW_SIZES_AT_ONCE).contains(&most_at_once),
        "{most_at_once} at once"
    );
}

#[tokio::test]
async fn ops_07_previews_whose_sizes_are_never_answered_do_not_stop_the_backup() {
    let hashes: Vec<Digest> = (0..3_u8).map(|byte| Digest::new([byte; 32])).collect();
    let objects = PreviewSizes {
        sizes: HashMap::new(),
        failing: String::new(),
        failing_all: true,
        asking: 0.into(),
        most_at_once: Arc::default(),
    };
    let folder = tempfile::tempdir().unwrap();
    let files = StoredFiles::with_objects(
        folder.path().to_path_buf(),
        Box::new(objects),
        PreviewCommand::in_process(),
    );
    let room = files.room(&hashes).await.unwrap();
    assert_eq!(room.previews, 3 * preview::MAX_OUTPUT_BYTES);
}
