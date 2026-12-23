//! `GuardedRunLinks` makes the link of a started run over a real `Guarded` door: a live run's link answers, an ended run's link refuses.
//! Pattern: Test (in-process, the fake module of the interfaces; the rows of the seat itself (initiator, one budget) are the rows of
//! `fs-rpc` `guarded_run_link.rs`, this adds only what the adapter does: it hands out THAT link and nothing of its own).

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::module::fake::{CREATE, OwnerOnlyModule};
use fs_kernel_interfaces::object::{
    Budget, Command, Frame, KindName, Permit, Permits, ProfileRef, Reply, STEPS,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::{CheckedName as _, CommandKey, Utc};
use fs_kernel_way::Caller;
use fs_rpc::{FixedActor, FixedPerson, Guarded, Ports, START_COMMAND};
use fs_workflow_door::{GuardedRunLinks, RunLinks};

/// Every profile lists the start word and the create word of the fake module.
struct Lists;

impl Permits for Lists {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let keys = [START_COMMAND, CREATE]
            .into_iter()
            .filter_map(|k| CommandKey::parse(k).ok());
        Box::pin(std::future::ready(Permit::of(
            keys,
            Vec::new(),
            Budget::of([(STEPS, 10)]),
        )))
    }
}

fn ports() -> Ports {
    Ports::new(
        FixedActor(Actor::Person),
        FixedPerson(person("urn:uuid:018f0000-0000-7000-8000-000000000001")),
    )
    .with_permits(Lists)
}

fn create() -> Command {
    Command::new(
        KindName::parse("Note").expect("a kind"),
        "Create",
        &CommandKey::parse(CREATE).expect("a key"),
    )
    .arg("text", "hi")
}

async fn started(ports: &Ports) -> std::rc::Rc<fs_rpc::Run> {
    let seat = ports.seat(&Caller::in_process(), None).expect("a seat");
    let profile = ProfileRef::named("work").expect("a profile");
    ports
        .start_run(&seat, profile, Frame::new("flow", "x"), Utc::from_millis(0))
        .await
        .expect("a run")
}

#[test]
fn the_link_of_a_live_run_answers_and_the_link_of_an_ended_run_refuses() {
    futures_executor::block_on(async {
        let guarded = Guarded::new(OwnerOnlyModule::new(), ports());
        let run = started(guarded.ports()).await;
        let links = GuardedRunLinks::over(guarded);
        let live = links.link(run.clone());
        assert!(
            live.send(create()).await.is_ok(),
            "a live run's link answers"
        );
        run.end();
        let ended = links.link(run);
        assert!(
            ended.send(create()).await.is_err(),
            "an ended run's link refuses"
        );
    });
}

/// Card K1 of A4: a profile that lacks the command word of a step refuses THAT step (the run's link answers only what its profile lists).
struct ListsStartOnly;

impl Permits for ListsStartOnly {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let keys = [START_COMMAND]
            .into_iter()
            .filter_map(|k| CommandKey::parse(k).ok());
        Box::pin(std::future::ready(Permit::of(
            keys,
            Vec::new(),
            Budget::of([(STEPS, 10)]),
        )))
    }
}

#[test]
fn a_profile_without_the_step_word_refuses_that_step() {
    futures_executor::block_on(async {
        let ports = Ports::new(
            FixedActor(Actor::Person),
            FixedPerson(person("urn:uuid:018f0000-0000-7000-8000-000000000001")),
        )
        .with_permits(ListsStartOnly);
        let guarded = Guarded::new(OwnerOnlyModule::new(), ports);
        let run = started(guarded.ports()).await;
        let links = GuardedRunLinks::over(guarded);
        assert!(
            links.link(run).send(create()).await.is_err(),
            "the create word is not in the profile of the run"
        );
    });
}
