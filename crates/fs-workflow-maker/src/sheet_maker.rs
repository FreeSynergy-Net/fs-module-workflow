//! The maker of a sheet module: a module that is only a sheet (`commands.toml`) is made by the host from its sheet, with no code of its own.
//!
//! `make` opens the module's object store in its own folder, registers the kinds of the sheet on an object host and serves the words
//! `create` and `list` of those kinds over the serving layer; the module contract's `hello` is answered with the level of the maker. The
//! caller is always the door's `Verified`: the maker serves nothing to an unchecked call.
//!
//! Pattern: Abstract Factory over the object host (one made module per sheet). Deviation: the serving layer wants `&'static str` names, so the
//! names of the sheet's module and kinds are leaked once per made module (a few short words, never more than one set per `make`).

use std::sync::Arc;

use fs_connection_local_serve::{Decide, Served, Serving};
use fs_core_connector::{Answer, Handler};
use fs_core_contract::{Word, hello_answer, split_call};
use fs_core_door_client::Verified;
use fs_core_object_host::{KindData, ObjectHost};
use fs_core_value::{CheckedName, ModuleName, Reference};
use fs_format_fsp::ModuleSheet;
use tokio::runtime::{Builder, Runtime};

use crate::maker::Maker;
use crate::maker_link::{MakeRefused, Serves, Start};

/// The maker of the module of one sheet.
pub struct SheetMaker {
    key: ModuleName,
    needs: Vec<ModuleName>,
    level: u32,
    sheet: ModuleSheet,
    decide: Arc<dyn Decide>,
}

impl SheetMaker {
    /// The maker of the sheet's module; `needs` are the modules it needs made first, `level` the contract level it says at `hello`, `decide`
    /// who may use which word (the door owns this; the one who wires the host supplies it until then).
    #[must_use]
    pub fn new(
        sheet: ModuleSheet,
        needs: Vec<ModuleName>,
        level: u32,
        decide: Arc<dyn Decide>,
    ) -> Self {
        Self {
            key: sheet.module.clone(),
            needs,
            level,
            sheet,
            decide,
        }
    }
}

impl Maker for SheetMaker {
    fn key(&self) -> &ModuleName {
        &self.key
    }
    fn needs(&self) -> &[ModuleName] {
        &self.needs
    }
}

/// The decision of the shared handle, for the serving layer that wants an owned one.
struct Shared(Arc<dyn Decide>);

impl Decide for Shared {
    fn may(&self, actor: &Reference, module: &str, word: &str, kind: &str) -> bool {
        self.0.may(actor, module, word, kind)
    }
}

/// A made module: `hello` here, every other word to the serving layer. The serving layer is dropped before the runtime it waits on.
struct Made {
    level: u32,
    serving: Serving,
    _runtime: Runtime,
}

impl Handler<Verified> for Made {
    fn handle(&self, call: &Verified, body: &[u8]) -> Answer {
        if matches!(split_call(body), Ok((Word::Hello, _))) {
            return Answer::Body(hello_answer(self.level, "sheet"));
        }
        self.serving.handle(call, body)
    }
}

fn now_millis() -> Option<i64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
}

impl Serves<Verified> for SheetMaker {
    fn make(&self, start: &Start) -> Result<Box<dyn Handler<Verified> + Send>, MakeRefused> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|_| MakeRefused("runtime"))?;
        let path = start.folder.join("objects.db");
        let text = path.to_str().ok_or(MakeRefused("folder-not-text"))?;
        let now = now_millis().ok_or(MakeRefused("clock"))?;
        let module: &'static str =
            Box::leak(self.sheet.module.as_str().to_owned().into_boxed_str());
        let served: Vec<Served> = self
            .sheet
            .kinds
            .iter()
            .map(|k| Served {
                module,
                kind: Box::leak(k.kind.clone().into_boxed_str()),
            })
            .collect();
        let host = runtime.block_on(async {
            let store = fs_objects::Store::open(text, 0)
                .await
                .map_err(|_| MakeRefused("store"))?;
            let host =
                ObjectHost::new(store, Vec::<KindData>::new()).map_err(|_| MakeRefused("host"))?;
            host.register_module(module, &self.sheet.kinds, now)
                .await
                .map_err(|_| MakeRefused("sheet"))?;
            Ok::<_, MakeRefused>(host)
        })?;
        let serving = Serving::new(
            host,
            runtime.handle().clone(),
            served,
            Box::new(Shared(Arc::clone(&self.decide))),
        );
        Ok(Box::new(Made {
            level: self.level,
            serving,
            _runtime: runtime,
        }))
    }
}
