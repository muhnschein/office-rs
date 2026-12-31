// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use netvfs_bridge_proto::fake::{Failure, FakeBridge};
use std::io::Write;
use tokio::time::advance;

const HOME: &str = "account:1";

async fn talk_with(fake: &FakeBridge, dir: &tempfile::TempDir) -> Talk {
    fake.add_account(1, "nextcloud", "Home", "cloud.example").await;
    talk_again(fake, dir).await
}

async fn talk_again(fake: &FakeBridge, dir: &tempfile::TempDir) -> Talk {
    let socket = dir.path().join("bridge.sock");
    let _listener = fake.listen(&socket).unwrap();
    Talk::start(&socket, "test", dir.path()).await.unwrap().0
}

async fn over(is_busy: impl Fn() -> bool) {
    while is_busy() {
        tokio::task::yield_now().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_belongs_to_earlier_work_is_not_taken_for_an_answer() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    fake.put_file(HOME, b"doc", b"old");
    fake.put_file(HOME, b"Work/plan", b"plan");
    let proxy = talk.proxy();
    let stop = Stop::default();

    proxy.list(HOME, b"", "", 0).await.unwrap();
    over(|| fake.active_requests() > 0).await;
    let work = talk.list(&Place::new(HOME, b"Work"), &stop).await.unwrap();
    assert_eq!(work.len(), 1);
    assert_eq!(work[0].name, b"plan");

    let file = holding(b"new");
    let fd = Fd::from(file.as_fd());
    let options = OptsBuilder::new().int("size", 3).build();
    let stale = proxy.upload(HOME, b"other", fd, &options).await.unwrap();
    over(|| fake.running_jobs() > 0).await;
    fake.set_chunk_size(1);
    let mut seen = Vec::new();
    let place = Place::new(HOME, b"copy");
    let mut progress = |done, _| seen.push(done);
    let sent = talk.upload(&place, &file, &options, &stop, &mut progress).await;
    assert!(sent.is_ok(), "after job {stale}");
    assert_eq!(seen, [1, 2, 3]);
}

#[tokio::test(start_paused = true)]
async fn work_that_does_not_stop_in_time_is_given_up_as_unclear() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    let stop = Stop::default();
    stop.now();
    let started = Instant::now();
    let given_up = talk.finish(77, &stop, &mut |_, _| ()).await.err().unwrap();
    assert!(given_up.may_have_landed && talk.is_over);
    assert_eq!(started.elapsed().as_secs(), STOPPING_TAKES_AT_MOST.as_secs());
}

#[test]
fn where_the_size_is_not_told_one_byte_too_many_shows_a_file_that_is_too_large() {
    assert_eq!([0, 7].map(|told| size_to_ask(told, 9)), [0, 7]);
    assert_eq!(size_to_ask(-1, 9), 10);
    assert_eq!(size_to_ask(-1, u64::MAX), i64::MAX);
    assert_eq!([0, 7].map(|told| is_whole(told, 7)), [false, true]);
    assert!(is_whole(-1, 7) && is_whole(0, 0));
}

#[tokio::test(start_paused = true)]
async fn a_bridge_that_no_longer_answers_holds_nobody_up_for_ever() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    fake.set_latency(Duration::from_secs(100_000));
    let stop = Stop::default();
    let started = Instant::now();
    let place = Place::new(HOME, b"doc");
    let file = tempfile::tempfile().unwrap();
    let options = OptsBuilder::new().build();
    let sent = talk.upload(&place, &file, &options, &stop, &mut |_, _| ()).await;
    assert!(sent.err().unwrap().may_have_landed);
    assert_eq!(started.elapsed().as_secs(), ANSWER_TAKES_AT_MOST.as_secs());

    stop.now();
    let started = Instant::now();
    let given_up = talk.finish(77, &stop, &mut |_, _| ()).await.err().unwrap();
    assert_eq!(Trouble::from(given_up), Trouble::Stopped);
    talk.clear_away(&place).await;
    let twice = 2 * STOPPING_TAKES_AT_MOST.as_secs();
    assert_eq!(started.elapsed().as_secs(), twice);
}

#[tokio::test(start_paused = true)]
async fn when_the_bridge_goes_away_the_save_is_unclear_and_works_with_the_next_one() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    let (place, stop, mine) = (Place::new(HOME, b"doc"), Stop::default(), holding(b"mine"));
    fake.put_file(HOME, b"doc", b"old");
    let mut known = Known::from(talk.version(&place, &stop).await.unwrap());
    fake.set_chunk_size(1);
    fake.set_latency(Duration::from_secs(1));
    let mut progress = |_, _| {
        let fake = fake.clone();
        tokio::spawn(async move {
            fake.disconnect_clients().await;
        });
    };
    let saved = talk.save(&place, &mine, &mut known, &stop, &mut progress).await;
    assert_eq!(saved, Err(NotSaved::Unclear(Trouble::Unreachable)));
    assert_eq!(fake.calls_of("Upload").len(), 1);
    assert_eq!(fake.file(HOME, b"doc").unwrap(), b"old");
    assert_eq!(talk.version(&place, &stop).await, Err(Trouble::Unreachable));

    fake.set_latency(Duration::ZERO);
    let mut talk = talk_again(&fake, &dir).await;
    let saved = talk.save(&place, &mine, &mut known, &stop, &mut |_, _| ()).await;
    assert_eq!(saved, Ok(()));
    assert_eq!(fake.file(HOME, b"doc").unwrap(), b"mine");
}

async fn stopped_in<T>(
    fake: &FakeBridge,
    (given_up, method): (Option<&str>, &str),
    stop: &Stop,
    work: impl Future<Output = T>,
) -> (T, u64) {
    fake.clear_calls();
    let stopping = async {
        if let Some(method) = given_up {
            over(|| fake.calls_of(method).is_empty()).await;
            advance(ANSWER_TAKES_AT_MOST).await;
        }
        over(|| fake.calls_of(method).is_empty()).await;
        stop.now();
        Instant::now()
    };
    let (answer, since) = tokio::join!(work, stopping);
    (answer, since.elapsed().as_secs())
}

#[tokio::test(start_paused = true)]
async fn after_a_stop_no_request_is_waited_for_much_longer() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    fake.set_latency(Duration::from_secs(100_000));
    let (part, place) = (Place::new(HOME, b"part"), Place::new(HOME, b"doc"));
    let (file, options) = (holding(b"ours"), OptsBuilder::new().build());
    let sent = (Version::default(), print_of(&file).unwrap());
    let shortly = STOPPING_TAKES_AT_MOST.as_secs();

    let stop = Stop::default();
    let progress = &mut |_, _| ();
    let work = talk.upload(&place, &file, &options, &stop, progress);
    let (uploaded, waited) = stopped_in(&fake, (None, "Upload"), &stop, work).await;
    let given_up = uploaded.err().unwrap();
    assert!(given_up.may_have_landed);
    assert_eq!((Trouble::from(given_up), waited), (Trouble::Stopped, shortly));

    let stop = Stop::default();
    let work = talk.download(&place, &file, 4, 4, &stop, progress);
    let downloaded = stopped_in(&fake, (None, "Download"), &stop, work).await;
    assert_eq!(downloaded, (Err(Trouble::Stopped), shortly));

    let stop = Stop::default();
    let work = talk.put_in_place(&part, &place, sent.clone(), &stop);
    let renamed = stopped_in(&fake, (None, "Rename"), &stop, Box::pin(work)).await;
    assert_eq!(renamed, (Err(NotSaved::Unclear(Trouble::Stopped)), shortly));

    let stop = Stop::default();
    let work = talk.put_in_place(&part, &place, sent, &stop);
    let looked_for = stopped_in(&fake, (Some("Rename"), "Stat"), &stop, Box::pin(work)).await;
    assert_eq!(
        looked_for,
        (Err(NotSaved::Unclear(Trouble::Unreachable)), shortly)
    );
}

fn holding(data: &[u8]) -> File {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(data).unwrap();
    file
}

#[tokio::test]
async fn a_new_file_whose_last_answer_got_lost_is_known_by_its_content() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    let (part, place) = (Place::new(HOME, b"part"), Place::new(HOME, b"doc"));
    let stop = Stop::default();
    let print = print_of(&holding(b"ours")).unwrap();
    let sent = (Version::default(), print);
    let unclear = Err(NotSaved::Unclear(Trouble::Missing));
    let gone = talk.put_in_place(&part, &place, sent.clone(), &stop).await;
    assert_eq!(gone, unclear);

    fake.put_file(HOME, b"doc", b"ours");
    let version = talk.version(&place, &Stop::default()).await.unwrap();
    let found = talk.put_in_place(&part, &place, sent.clone(), &stop).await;
    assert_eq!(found, Ok(version.clone()));

    fake.put_file(HOME, b"doc", b"peer");
    fake.set_mtime(HOME, b"doc", version.modified_ms);
    let theirs = talk.put_in_place(&part, &place, (version, print), &stop).await;
    assert_eq!(theirs, unclear);

    fake.fail(Failure::new("Stat", "ConnectionLost", "cut"));
    let unknown = talk.put_in_place(&part, &place, sent, &stop).await;
    assert_eq!(unknown, unclear);
}

#[tokio::test(flavor = "multi_thread")]
async fn looking_for_a_new_file_whose_last_answer_got_lost_can_be_stopped() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    let (part, place) = (Place::new(HOME, b"part"), Place::new(HOME, b"doc"));
    let ours = vec![b'o'; 100_000];
    let sent = (Version::default(), print_of(&holding(&ours)).unwrap());
    fake.put_file(HOME, b"doc", &ours);
    fake.set_chunk_size(1);
    let stop = Stop::default();
    let stopping = async {
        over(|| fake.running_jobs() == 0).await;
        stop.now();
    };
    let placing = talk.put_in_place(&part, &place, sent.clone(), &stop);
    let (placed, ()) = tokio::join!(placing, stopping);
    assert_eq!(placed, Err(NotSaved::Unclear(Trouble::Missing)));
    assert_eq!(fake.jobs_canceled(), 1);

    fake.put_file(HOME, b"part", &ours);
    fake.fail_next("Rename", "PermissionDenied", "no");
    let refused = talk.put_in_place(&part, &place, sent, &stop).await;
    assert_eq!(refused, Err(NotSaved::Trouble(Trouble::NotAllowed)));
}

#[tokio::test]
async fn a_new_file_replaced_at_once_with_the_same_size_and_date_is_not_ours() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    fake.put_file(HOME, b"part", b"peer");
    let (part, place) = (Place::new(HOME, b"part"), Place::new(HOME, b"doc"));
    let sent = Version {
        etag: b"ours".to_vec(),
        ..talk.version(&part, &Stop::default()).await.unwrap()
    };
    let (stop, print) = (Stop::default(), print_of(&holding(b"ours")).unwrap());
    let placed = talk.put_in_place(&part, &place, (sent, print), &stop).await;
    let mut known = Known::from(placed.unwrap());
    let from = holding(b"new");
    let saved = talk.save(&place, &from, &mut known, &stop, &mut |_, _| ()).await;
    assert_eq!(saved, Err(NotSaved::Changed));
    assert_eq!(fake.file(HOME, b"doc").unwrap(), b"peer");
}

#[tokio::test]
async fn a_part_that_arrived_short_never_becomes_the_file() {
    let (fake, dir) = (FakeBridge::new(), tempfile::tempdir().unwrap());
    let mut talk = talk_with(&fake, &dir).await;
    fake.put_file(HOME, b"part", b"our");
    let print = print_of(&holding(b"ours")).unwrap();
    let part = Place::new(HOME, b"part");
    let checked = talk.checked(&part, &print, &Stop::default()).await;
    assert_eq!(checked, Err(Trouble::Failed));
    fake.put_file(HOME, b"part", b"ours");
    talk.checked(&part, &print, &Stop::default()).await.unwrap();
}
