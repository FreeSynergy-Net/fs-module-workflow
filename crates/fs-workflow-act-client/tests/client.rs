//! The caller's half: no stamp and no host are answers, nothing is sent without a stamp of the connection.

#![cfg(unix)]

use std::os::unix::net::UnixStream;
use std::sync::Mutex;

use fs_core_command::{Command, CommandAnswer, Mode, Target, WorkflowName};
use fs_core_connector::{Hello, Signed};
use fs_workflow_act_client::{ActClient, ActStamps};

fn command() -> Command {
    let target = Target::Workflow {
        name: WorkflowName::parse("object.create.direct").unwrap(),
    };
    Command::new(Mode::Act, target, vec![]).unwrap()
}

fn code(answer: &CommandAnswer) -> String {
    match answer {
        CommandAnswer::Refused(refusal) => refusal.code.as_text(),
        other => panic!("not a refusal: {other:?}"),
    }
}

struct NoStamps(Mutex<Vec<[u8; 16]>>);

impl ActStamps for NoStamps {
    fn for_act(&self, connection: &[u8; 16]) -> Option<Signed> {
        self.0.lock().unwrap().push(*connection);
        None
    }
}

#[test]
fn a_host_that_cannot_be_opened_is_unreachable_and_asks_for_no_stamp() {
    let stamps = NoStamps(Mutex::default());
    let client = ActClient::new(|| -> std::io::Result<UnixStream> {
        Err(std::io::Error::other("no socket"))
    });
    assert_eq!(code(&client.act(&command(), &stamps)), "act-unreachable");
    assert!(stamps.0.lock().unwrap().is_empty());
}

#[test]
fn a_stamp_source_that_gives_none_means_nothing_is_sent() {
    // a host that says hello and then only waits: the client asks for the stamp of THAT connection and, given none, hangs up
    let (host, theirs) = UnixStream::pair().unwrap();
    let hello = std::thread::spawn(move || {
        let mut host = host;
        fs_core_connector::frame::write_frame(
            &mut host,
            &Hello(fs_core_contract::ConnectionId::from_bytes([7; 16])).to_bytes(),
        )
        .unwrap();
        host
    });
    let stamps = NoStamps(Mutex::default());
    let slot = Mutex::new(Some(theirs));
    let client = ActClient::new(|| Ok(slot.lock().unwrap().take().unwrap()));
    assert_eq!(code(&client.act(&command(), &stamps)), "act-no-stamp");
    assert_eq!(*stamps.0.lock().unwrap(), [[7u8; 16]]);
    drop(hello.join().unwrap());
}
