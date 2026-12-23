//! Shared by the tests: the real door over a library in a temporary socket, and one page read through the wire.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::task::LocalSet;

use fs_kernel_interfaces::common_capnp::cursor;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_rpc::{Ports, Reach, SharedWay};
use fs_workflow_service::{Library, Sources, WorkflowCore, door, sample_owner};
use tokio::sync::oneshot;

/// A record: id, commands it may run, values by field name.
pub type Row = (String, Vec<String>, Vec<(String, String)>);

/// What one page said.
pub struct Shown {
    pub rows: Vec<Row>,
    pub may: Vec<String>,
    pub total: Option<u64>,
    pub next: String,
}

/// Serve the flow files of `sources` on `dir/workflow.sock` as the binary does: the core behind the door of its owner.
pub async fn serve(dir: &Path, sources: &Path) -> (Reach, oneshot::Sender<()>) {
    let library = Library::load(&Sources::new(sources)).unwrap();
    let me = sample_owner();
    let parts = WorkflowCore::new(Arc::new(library), me.clone());
    let service = door(parts, Ports::installation_owner(me)).unwrap();
    // the OS way of the test platform, named here and never picked by a program (the rule of fs-rpc's consumer gate is for src, not tests)
    let way: SharedWay = Arc::new(fs_os_unix_way::UnixWay);
    let reach = Reach::named(way, &dir.join("workflow.sock").to_string_lossy());
    let bound = reach.listen().await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::task::spawn_local(async move {
        let _ = fs_rpc::serve_callers(bound, service, async {
            let _ = stopped.await;
        })
        .await;
    });
    (reach, stop)
}

/// One page of `form` in `scope`, optionally searched for `text`.
pub async fn page(
    source: &form_source::Client,
    form: &str,
    scope: &str,
    cursor_text: &str,
    limit: u32,
    search: Option<&str>,
) -> Result<Shown, capnp::Error> {
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form(form);
        p.set_scope(scope);
        p.set_limit(limit);
        let mut c: cursor::Builder<'_> = p.reborrow().init_cursor();
        c.set_opaque(cursor_text.as_bytes());
        if let Some(text) = search {
            let mut spec = p.init_where();
            spec.set_kind("workflow.name");
            let mut args = spec.init_args(1);
            let mut arg = args.reborrow().get(0);
            arg.set_path("text");
            arg.set_text(text);
        }
    }
    let answer = request.send().promise.await?;
    let answer = answer.get()?;
    let next = String::from_utf8(answer.get_next()?.get_opaque()?.to_vec()).unwrap();
    let page = answer.get_page()?;
    let texts = |l: capnp::text_list::Reader<'_>| {
        l.iter()
            .map(|t| t?.to_string().map_err(capnp::Error::from))
            .collect::<capnp::Result<Vec<_>>>()
    };
    let mut rows = Vec::new();
    for r in page.get_records()? {
        let values = r
            .get_values()?
            .iter()
            .map(|v| Ok((v.get_path()?.to_string()?, v.get_text()?.to_string()?)))
            .collect::<capnp::Result<Vec<_>>>()?;
        rows.push((r.get_id()?.to_string()?, texts(r.get_may()?)?, values));
    }
    Ok(Shown {
        rows,
        may: texts(page.get_may()?)?,
        total: page.get_has_total().then(|| page.get_total()),
        next,
    })
}

/// What a command answered: whether it failed, the kind of the problem, and the short text of a success.
#[derive(Debug)]
pub struct Told {
    pub failed: bool,
    pub kind: String,
    pub text: String,
}

/// One `invoke` of `command` on `record` with `args` (path, text).
pub async fn invoke(
    source: &form_source::Client,
    command: &str,
    record: &str,
    args: &[(&str, &str)],
) -> Told {
    let mut request = source.invoke_request();
    request.get().set_command(command);
    request.get().set_record(record);
    let mut out = request.get().init_args(u32::try_from(args.len()).unwrap());
    for (i, (path, text)) in args.iter().enumerate() {
        let mut arg = out.reborrow().get(u32::try_from(i).unwrap());
        arg.set_path(path);
        arg.set_text(text);
    }
    let answer = request.send().promise.await.unwrap();
    let answer = answer.get().unwrap();
    Told {
        failed: answer.get_failed(),
        kind: answer
            .get_problem()
            .unwrap()
            .get_type()
            .unwrap()
            .to_string()
            .unwrap(),
        text: answer
            .get_result()
            .unwrap()
            .get_text()
            .unwrap()
            .to_string()
            .unwrap(),
    }
}

/// The first value of `name` in a row ("" if none).
pub fn field<'a>(row: &'a Row, name: &str) -> &'a str {
    row.2
        .iter()
        .find(|(p, _)| p == name)
        .map_or("", |(_, v)| v.as_str())
}

pub async fn with_client<F, Fut>(sources: PathBuf, body: F)
where
    F: FnOnce(form_source::Client) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (socket, _stop) = serve(dir.path(), &sources).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            body(c.client.clone()).await;
        })
        .await;
}

/// How many cards stand in `column`.
pub fn count(shown: &Shown, column: &str) -> usize {
    shown
        .rows
        .iter()
        .filter(|r| field(r, "column") == column)
        .count()
}

mod check;
#[allow(unused_imports)]
pub use check::check_program_new;
