//! Makes something in the folder in front and can take it back, but only as long
//! as nobody has changed it.

use std::collections::BTreeMap;
use std::sync::Mutex;

use sneck_contracts::action::{
    ActionHandlers, Context, Handler, Input, InputSource, Invocation, OperationRef, Outcome,
    ReadSource, ResolvedCall, TargetKind, Trigger, UncheckedCall, Undo,
};
use sneck_contracts::capability::{
    AppInfo, CapabilityError, FileInfo, FileKind, FileManager, Files, Front, FrontFolder, Later,
    MayAsk, RunningApp, Trash,
};
use sneck_contracts::names::{AppId, OperationId};
use sneck_contracts::problem::Problem;
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;
use sneck_contracts::value::Timestamp;

use crate::harness::{Bench, Fake, entry, model};

const CATALOG: &str = r#"
number = 41
id = "create-a-file-here"
title = "Create a file here"
does = "Adds an empty file you name to the front Finder or File Explorer folder"
enter = "Create"
icon = "file-plus"
keywords = ["new file", "touch"]
kind = "useful"
group = "files"
view = "form"
reach = "computer"
platforms = ["macos", "windows"]
undo = true

[[operations]]
id = "create"
risk = "change"
reads = ["apps", "file-names"]
permissions = [{ permission = "automation-finder" }]
ai = "always-asks"
ai_description = "Creates an empty text file in the folder that is open in front."
timeout_ms = 10000
state = "ready"

[[operations.input]]
name = "name"
label = "Name"
accepts = { kind = "text", longest = 255 }

[[operations]]
id = "undo-create"
title = "Remove the new file"
risk = "change"
reads = ["file-names"]
timeout_ms = 10000
state = "ready"
unlisted = true

[[operations.input]]
name = "file"
label = "File"
accepts = { kind = "text" }
"#;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("create-a-file-here")
        .on("create", CreateFile)
        .on("undo-create", UndoCreate)
}

struct CreateFile;

async fn find(context: &Context<'_>, path: &str) -> Result<FileInfo, Problem> {
    let found = context.platform().files().info(path).await?;
    found.ok_or_else(|| Problem::NothingToDo {
        message: format!("{path} is not there anymore"),
    })
}

impl Handler for CreateFile {
    fn prepare<'a>(
        &'a self,
        input: Input,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<ResolvedCall, Problem>> {
        Box::pin(async move {
            let name = input.text("name")?;
            if name.contains(['/', '\\', ':']) {
                return Err(Problem::input("name", "Use a name without / \\ and :"));
            }
            let manager = context.platform().file_manager();
            let front = manager.front_folder(context.front()?, MayAsk::No).await?;
            let folder = match front {
                FrontFolder::Folder(path) => path,
                FrontFolder::NoWindow => manager.desktop().await?,
                FrontFolder::NotAFolder { name } => {
                    let message = format!("{name} is not a folder on this computer");
                    return Err(Problem::Unsupported { message });
                }
            };
            let folder = find(context, &folder).await?;
            let path = format!("{}/{name}", folder.path);
            if context.platform().files().info(&path).await?.is_some() {
                return Err(Problem::input("name", format!("{name} already exists")));
            }
            let does = format!("Creates {path}");
            Ok(context
                .call(input)
                .does(does)
                .read(ReadSource::Apps, "Which window is in front")
                .read(ReadSource::FileNames, "The names in its folder")
                .target(folder.target()))
        })
    }

    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            let folder = call.wanted().next().map(|(_, id)| id.to_owned());
            let folder = find(context, &folder.unwrap_or_default()).await?;
            let call = call.recheck(&[folder.target()])?;
            let path = format!("{}/{}", folder.path, call.input.text("name")?);
            let file = context.platform().files().create(&path, b"").await?;
            let mut outcome = Outcome::message(format!("Created {}", file.name));
            let undo = Invocation {
                operation: OperationRef {
                    operation: OperationId::fixed("undo-create"),
                    ..call.operation
                },
                input: Input::default().with("file", path, InputSource::Earlier),
            };
            outcome.undo = Some(Undo {
                call: undo,
                left: vec![file.target()],
            });
            Ok(outcome)
        })
    }
}

struct UndoCreate;

impl Handler for UndoCreate {
    fn prepare<'a>(
        &'a self,
        input: Input,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<ResolvedCall, Problem>> {
        Box::pin(async move {
            let file = find(context, input.text("file")?).await?;
            Ok(context
                .call(input)
                .does(format!("Moves {} to the trash", file.name))
                .read(ReadSource::FileNames, "The name of the new file")
                .target(file.target()))
        })
    }

    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            let path = call.wanted().next().map(|(_, id)| id.to_owned());
            let file = find(context, &path.unwrap_or_default()).await?;
            call.recheck(&[file.target()])?;
            context.platform().trash().put(&file).await?;
            Ok(Outcome::message(format!(
                "Moved {} to the trash",
                file.name
            )))
        })
    }
}

/// The folders `here` and `Desktop`, and a time that moves with every change.
struct Disk {
    files: Mutex<BTreeMap<String, FileInfo>>,
    now: Mutex<i64>,
    front: FrontFolder,
}

const HERE: &str = "/Users/me/here";
const DESKTOP: &str = "/Users/me/OneDrive/Desktop";

impl Disk {
    fn with(front: FrontFolder) -> &'static Self {
        let disk = Self {
            files: Mutex::default(),
            now: Mutex::new(0),
            front,
        };
        for folder in [HERE, DESKTOP] {
            disk.write(folder, FileKind::Folder, 0);
        }
        disk.write("/Users/me/here/notes.txt", FileKind::File, 4);
        Box::leak(Box::new(disk))
    }

    fn write(&self, path: &str, kind: FileKind, bytes: u64) -> FileInfo {
        let mut now = self.now.lock().unwrap();
        *now += 1;
        let mut files = self.files.lock().unwrap();
        let (folder, name) = path.rsplit_once('/').unwrap();
        if let Some(folder) = files.get_mut(folder) {
            folder.changed_at = Timestamp(*now);
        }
        let file = FileInfo {
            path: path.to_owned(),
            name: name.to_owned(),
            kind,
            id: Some(path.to_owned()),
            links: 1,
            leads_to: None,
            package: false,
            bytes,
            disk_bytes: bytes,
            changed_at: Timestamp(*now),
            cloud_only: false,
        };
        files.insert(path.to_owned(), file.clone());
        file
    }

    fn names(&self) -> Vec<String> {
        let files = self.files.lock().unwrap();
        let files = files.values().filter(|one| one.kind == FileKind::File);
        files.map(|file| file.path.clone()).collect()
    }

    fn fake(&'static self) -> Fake {
        let mut fake = Fake::on(System::Macos);
        fake.file_manager = Box::new(self);
        fake.files = Box::new(self);
        fake.trash = Box::new(self);
        fake
    }
}

fn answer<'a, T: Send + 'a>(value: T) -> Later<'a, T> {
    Box::pin(std::future::ready(Ok(value)))
}

impl FileManager for &'static Disk {
    fn front_folder<'a>(&'a self, front: &'a Front, _may_ask: MayAsk) -> Later<'a, FrontFolder> {
        assert_eq!(front.app, finder().app);
        answer(self.front.clone())
    }

    fn desktop(&self) -> Later<'_, String> {
        answer(DESKTOP.to_owned())
    }
}

impl Files for &'static Disk {
    fn info<'a>(&'a self, path: &'a str) -> Later<'a, Option<FileInfo>> {
        answer(self.files.lock().unwrap().get(path).cloned())
    }

    fn create<'a>(&'a self, path: &'a str, contents: &'a [u8]) -> Later<'a, FileInfo> {
        if self.files.lock().unwrap().contains_key(path) {
            let taken = CapabilityError::Blocked("This name is taken".to_owned());
            return Box::pin(std::future::ready(Err(taken)));
        }
        answer(self.write(path, FileKind::File, contents.len() as u64))
    }
}

impl Trash for &'static Disk {
    fn put<'a>(&'a self, file: &'a FileInfo) -> Later<'a, Option<FileInfo>> {
        self.files.lock().unwrap().remove(&file.path);
        answer(None)
    }
}

fn finder() -> Front {
    Front {
        app: Some(RunningApp {
            app: AppInfo {
                id: AppId::fixed("com.apple.finder"),
                name: "Finder".to_owned(),
                path: None,
            },
            process: 1,
            started_at: Timestamp(1),
            elevated: false,
        }),
        ..Front::default()
    }
}

fn named(name: &str) -> Input {
    Input::default().with("name", name, InputSource::Typed)
}

/// Creates `notes 2.txt` with what is in front and returns the undo.
fn create(disk: &'static Disk) -> Undo {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "create");
    let fake = disk.fake();
    let context = bench.context(&fake).in_front(finder());
    let outcome = bench.run(named("notes 2.txt"), &context).unwrap();
    outcome.undo.unwrap()
}

fn take_back(disk: &'static Disk, undo: &Undo) -> Result<Outcome, Problem> {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "undo-create");
    bench.undo(undo, &bench.context(&disk.fake()))
}

#[test]
fn creates_next_to_what_is_there_and_never_over_it() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "create");
    let disk = Disk::with(FrontFolder::Folder(HERE.to_owned()));
    let fake = disk.fake();
    let context = bench.context(&fake).in_front(finder());
    let taken = bench.prepare(named("notes.txt"), &context).unwrap_err();
    assert_eq!(taken, Problem::input("name", "notes.txt already exists"));
    assert!(bench.prepare(named("../notes 2.txt"), &context).is_err());

    // Something else lands in the folder before the person says yes to a model.
    let by_model = bench
        .context(&fake)
        .in_front(finder())
        .started_by(model(), Trigger::Enter);
    let call = bench.prepare(named("notes 2.txt"), &by_model).unwrap();
    assert_eq!(call.does, "Creates /Users/me/here/notes 2.txt");
    disk.write("/Users/me/here/download.zip", FileKind::File, 9);
    bench.execute(call, &by_model).unwrap();
    assert_eq!(
        disk.names(),
        [
            "/Users/me/here/download.zip",
            "/Users/me/here/notes 2.txt",
            "/Users/me/here/notes.txt",
        ]
    );
}

#[test]
fn uses_the_desktop_only_without_a_window() {
    let undo = create(Disk::with(FrontFolder::NoWindow));
    let file = &undo.left[0];
    assert_eq!(file.kind, TargetKind::File);
    assert_eq!(file.id, "/Users/me/OneDrive/Desktop/notes 2.txt");

    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "create");
    let recents = FrontFolder::NotAFolder {
        name: "Recents".to_owned(),
    };
    let fake = Disk::with(recents).fake();
    let context = bench.context(&fake).in_front(finder());
    let refused = bench.prepare(named("a.txt"), &context).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Recents is not a folder on this computer"
    );
}

#[test]
fn undo_takes_back_only_an_untouched_file() {
    let disk = Disk::with(FrontFolder::Folder(HERE.to_owned()));
    let undo = create(disk);
    disk.write("/Users/me/here/download.zip", FileKind::File, 9);
    let outcome = take_back(disk, &undo).unwrap();
    assert_eq!(
        outcome.message.as_deref(),
        Some("Moved notes 2.txt to the trash")
    );
    assert_eq!(disk.names().len(), 2);

    // Three hours of work later.
    let undo = create(disk);
    disk.write("/Users/me/here/notes 2.txt", FileKind::File, 9000);
    let stopped = take_back(disk, &undo);
    assert!(
        matches!(stopped, Err(Problem::Changed { .. })),
        "{stopped:?}"
    );
    assert_eq!(disk.names().len(), 3);
}
