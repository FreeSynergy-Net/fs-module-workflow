//! The seat of a RUN at the real door: what a clearance costs it, and that `may_run` never asks (a clearance would be charged twice).

mod support;

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Budget, Frame, Permit, Permits, ProfileRef, Reply, STEPS};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::{CommandKey, Utc};
use fs_kernel_way::Caller;
use fs_rpc::{FixedActor, FixedPerson, Ports, START_COMMAND, Seat};
use fs_workflow_client::RunWorkflow as _;
use fs_workflow_door::OwnerTable;
use fs_workflow_run::TaskRegistry;
use support::{Connection, ask, bound_word, targets};

/// Every profile lists `run.start` and has THREE steps: small enough to see every charge.
struct ThreeSteps;

impl Permits for ThreeSteps {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        Box::pin(std::future::ready(Permit::of(
            [START_COMMAND]
                .into_iter()
                .filter_map(|key| CommandKey::parse(key).ok()),
            Vec::new(),
            Budget::of([(STEPS, 3)]),
        )))
    }
}

/// A door over `ThreeSteps`, the seat of a person (no run) and the seat of a started run (a child run's own seat).
async fn run_and_person_seats() -> (Ports, Seat, Seat) {
    let ports = Ports::new(
        FixedActor(Actor::Person),
        FixedPerson(person("urn:uuid:018f0000-0000-7000-8000-000000000001")),
    )
    .with_permits(ThreeSteps);
    let person_seat = ports.seat(&Caller::in_process(), None).expect("a seat");
    let run = ports
        .start_run(
            &person_seat,
            ProfileRef::named("work").expect("a profile"),
            Frame::new("flow", "x"),
            Utc::from_millis(0),
        )
        .await
        .expect("a run");
    let run_seat = ports
        .seat(&Caller::in_process(), Some(run))
        .expect("a run seat");
    (ports, person_seat, run_seat)
}

/// The fact the rule `may_run` is for persons rests on: a clearance the door answers charges a RUN seat one step each time and a person seat nothing.
#[test]
fn a_clearance_charges_a_run_seat_a_step_and_a_person_seat_nothing() {
    futures_executor::block_on(async {
        let (ports, person_seat, run_seat) = run_and_person_seats().await;
        let at = Utc::from_millis(0);
        for _ in 0..10 {
            assert!(ports.clears(&person_seat, START_COMMAND, at).await.is_ok());
        }
        // `start_run` itself charged the starter nothing here (a person); the child run has its own three steps
        for _ in 0..3 {
            assert!(ports.clears(&run_seat, START_COMMAND, at).await.is_ok());
        }
        assert!(
            ports.clears(&run_seat, START_COMMAND, at).await.is_err(),
            "the fourth clearance of a three-step run is refused: every one charged a step"
        );
    });
}

/// The rule: `may_run` is for persons. On a RUN seat it refuses by itself, without asking the door, so asking it any number of
/// times leaves the run's steps untouched.
#[test]
fn may_run_on_a_run_seat_refuses_by_itself_and_charges_nothing() {
    futures_executor::block_on(async {
        let (ports, _person_seat, run_seat) = run_and_person_seats().await;
        let c = Connection {
            ports,
            seat: run_seat,
            owners: OwnerTable::default().owning("Object", bound_word(false)),
            tasks: TaskRegistry::standard(),
            targets: targets(),
        };
        for _ in 0..10 {
            assert_eq!(
                c.runner().may_run(&ask("object.update.direct"), None).await,
                Err(fs_workflow_client::Refused::Forbidden(
                    "may-run-is-for-persons"
                ))
            );
        }
        // the counter is where it was: all three steps are still there
        let at = Utc::from_millis(0);
        for _ in 0..3 {
            assert!(c.ports.clears(&c.seat, START_COMMAND, at).await.is_ok());
        }
        assert!(c.ports.clears(&c.seat, START_COMMAND, at).await.is_err());
    });
}
