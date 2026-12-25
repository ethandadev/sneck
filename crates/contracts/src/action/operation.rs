use std::collections::BTreeSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    ActionSpec, Caller, CheckedCall, Input, InputField, LinkKind, Outgoing, ResolvedCall, Target,
    TargetKind, Trigger,
};
use crate::names::{ActionId, Destination, ExtensionId, FieldName, HostName, OperationId};
use crate::problem::Problem;
use crate::system::{PerSystem, Permission};
use crate::value::Value;

/// Names one operation anywhere in Sneck.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct OperationRef {
    /// Set for an extension's AI tool, whose name is then the action.
    pub extension: Option<ExtensionId>,
    pub action: ActionId,
    pub operation: OperationId,
}

impl OperationRef {
    pub fn built_in(action: ActionId, operation: OperationId) -> Self {
        Self {
            extension: None,
            action,
            operation,
        }
    }
}

/// One operation by its whole name, together with its entry. The two are joined
/// only here, so that no call is held to the entry of another action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    name: OperationRef,
    spec: OperationSpec,
}

impl Operation {
    /// Nothing if the action has no such operation.
    pub fn of(action: &ActionSpec, id: &OperationId) -> Option<Self> {
        let spec = action.operation(id)?.clone();
        let name = OperationRef::built_in(action.id.clone(), id.clone());
        Some(Self { name, spec })
    }

    /// An extension's AI tool, with the entry that the launcher wrote for it.
    pub fn tool(extension: ExtensionId, tool: ActionId, spec: OperationSpec) -> Self {
        let name = OperationRef {
            extension: Some(extension),
            ..OperationRef::built_in(tool, spec.id.clone())
        };
        Self { name, spec }
    }

    pub fn name(&self) -> &OperationRef {
        &self.name
    }

    pub fn spec(&self) -> &OperationSpec {
        &self.spec
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(optional_fields = nullable)]
pub struct OperationSpec {
    pub id: OperationId,
    /// The words on its button. The first operation can go without and then
    /// uses the title of the action.
    #[serde(default)]
    pub title: Option<PerSystem<String>>,
    #[serde(default)]
    pub input: Vec<InputField>,
    #[serde(default)]
    pub output: OutputSpec,
    pub risk: Risk,
    /// Everything private that its code looks at. A cloud model never gets one
    /// of these without a question, and a source that is missing here answers
    /// `Blocked`. What the launcher fills in for a person does not belong here,
    /// so a source in `fill_from` is not repeated unless the code asks for it
    /// too.
    #[serde(default)]
    pub reads: Vec<ReadSource>,
    #[serde(default)]
    pub sends_to: Vec<SendsTo>,
    /// The kinds of links it opens, apart from web addresses, whose hosts are in
    /// `sends_to`. One that is offered to the AI can have only `mail`.
    #[serde(default)]
    pub opens: Vec<LinkKind>,
    #[serde(default)]
    pub permissions: Vec<PermissionNeed>,
    #[serde(default)]
    pub ai: AiUse,
    /// Tells the model what the operation does. The card of an operation without
    /// a `prepare` of its own shows it too, so it is for both.
    #[serde(default)]
    pub ai_description: Option<String>,
    /// How long `prepare` may take, and `execute` too, before it counts as stuck.
    /// At most `LONGEST_TIMEOUT`. While it waits for the person, for the end of
    /// speech or for the computer to wake, no time passes here, so this is only
    /// for the work itself. See `Context::waited`.
    pub timeout_ms: u32,
    pub state: State,
    /// Runs again after each key instead of waiting for Enter. Only for risk
    /// `read`, and it stays offline while it does.
    #[serde(default)]
    pub as_you_type: bool,
    #[serde(default)]
    pub launcher: LauncherWindow,
    /// Not in search and not among the buttons of the action. Only an undo or a
    /// screen of the action starts it.
    #[serde(default)]
    pub unlisted: bool,
}

pub const LONGEST_TIMEOUT: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Risk {
    /// Shows or calculates something.
    Read,
    /// Alters a setting, file, app or device, saves something, opens a program
    /// or types into another app.
    Change,
    /// Cannot be undone, or can lose work. The person holds to confirm.
    Destroy,
}

/// How far something reaches, which is the length of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Reach {
    /// It does nothing at all. The bar has no length.
    None,
    /// It only shows something. The bar stops short of the line.
    Here,
    /// It opens or changes something. The bar touches the line.
    Computer,
    /// Something leaves the computer, or can. A `mailto` link names no host, so
    /// a call that opens one can have nothing in `sends`. The bar crosses the
    /// line.
    Outside,
    /// Code of an extension runs, another app gets a link, or a file opens that
    /// only stands for something else, and Sneck cannot see what that sends. The
    /// bar crosses the line as a dashed one.
    Unseen,
}

/// Something private that an operation looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ReadSource {
    Selection,
    Clipboard,
    ClipboardHistory,
    /// What is inside files.
    Files,
    /// Which files there are, their names and sizes.
    FileNames,
    Screen,
    /// Which apps are open or installed, and which app and window were in front.
    Apps,
    Processes,
    Network,
    /// The model of the computer, and the names of its drives, speakers and
    /// microphones.
    Computer,
    /// To-dos, notes, reminders and other things saved in Sneck, and its
    /// settings.
    Saved,
}

impl ReadSource {
    /// Whether whoever may read this may read the other too. Who may look inside
    /// files may also know their names.
    pub fn covers(self, other: Self) -> bool {
        self == other || (self, other) == (Self::Files, Self::FileNames)
    }
}

/// A place an operation may contact. Any place sees the internet address of
/// this computer, so that goes without saying here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SendsTo {
    pub host: SendsHost,
    /// The inputs that go there. Empty if nothing typed is sent.
    #[serde(default)]
    pub inputs: Vec<FieldName>,
}

/// In `catalog.toml` that is `host = "api.example.com"` or
/// `host = { of_input = "link" }`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum SendsHost {
    Named(HostName),
    /// Wherever the web links in this input lead, and nowhere else.
    OfInput(OfInput),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OfInput {
    pub of_input: FieldName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PermissionNeed {
    pub permission: Permission,
    /// The operation still works without it, only with less to go on.
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AiUse {
    /// The model never sees it.
    #[default]
    No,
    /// Asks each time, unless the person relaxed the rule for reading.
    Offered,
    /// Asks each time, even then.
    AlwaysAsks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// Hidden from search and from the AI.
    Planned,
    /// Has handlers and a test.
    Ready,
}

/// What an operation gives back, for the AI and for the Copy and Paste buttons.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct OutputSpec {
    /// There is a text to copy or paste.
    #[serde(default)]
    pub text: bool,
    /// The names of further values, such as `removed`.
    #[serde(default)]
    pub values: Vec<FieldName>,
    /// The person sees it, but the AI is only told that it worked, and a copy
    /// is marked so that clipboard histories skip it.
    #[serde(default)]
    pub secret: bool,
}

/// What happens to the launcher's own window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LauncherWindow {
    #[default]
    Stays,
    /// It is cleared and hidden, and the app before it is in front again,
    /// before `execute` starts.
    HidesFirst,
}

impl OperationSpec {
    /// The farthest this operation can reach. One call can stop earlier, and it
    /// goes farther only if a file that it opens stands for something else.
    pub fn reach(&self) -> Reach {
        let links = self.opens.iter().map(|kind| kind.reach());
        links.fold(reach(self.risk, !self.sends_to.is_empty()), Reach::max)
    }

    pub fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms.into())
    }

    /// Fills in what was left out and refuses what does not fit. Everything
    /// from a form or a model goes through here before `prepare` sees it.
    pub fn accept(&self, mut input: Input) -> Result<Input, Problem> {
        if let Some(name) = input
            .values
            .keys()
            .find(|name| !self.input.iter().any(|field| field.name == **name))
        {
            return Err(Problem::input(name.as_str(), "There is no such input"));
        }
        input
            .sources
            .retain(|name, _| input.values.contains_key(name));
        for field in &self.input {
            field.accept(&mut input)?;
        }
        Ok(input)
    }

    /// Whether the person can know where this link of `call` leads: the host of a
    /// web address is in `sends`, and any other kind is in this entry.
    pub(super) fn says_where(&self, link: &str, call: &ResolvedCall) -> bool {
        match LinkKind::of(link) {
            None => false,
            Some(LinkKind::Web) => Destination::of_link(link)
                .is_some_and(|place| call.sends.iter().any(|outgoing| outgoing.to == place)),
            Some(kind) => self.opens.contains(&kind),
        }
    }

    pub(super) fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        let mut fault = |wrong: bool, text: &str| {
            if wrong {
                faults.push(text.to_owned());
            }
        };
        let described = self
            .ai_description
            .as_ref()
            .is_some_and(|text| !text.trim().is_empty());
        fault(
            (self.ai != AiUse::No) != described,
            "ai_description belongs to an operation offered to the AI, and only there",
        );
        fault(self.timeout_ms == 0, "timeout_ms is 0");
        fault(
            self.timeout() > LONGEST_TIMEOUT,
            "timeout_ms is over an hour, and waiting for the person does not count",
        );
        fault(
            self.as_you_type && self.risk != Risk::Read,
            "only an operation of risk read can run as you type",
        );
        let names: BTreeSet<_> = self.input.iter().map(|field| &field.name).collect();
        fault(names.len() < self.input.len(), "two inputs share a name");
        fault(
            self.sends_to
                .iter()
                .flat_map(|sends| &sends.inputs)
                .any(|name| !names.contains(name)),
            "sends_to names an input that does not exist",
        );
        fault(
            self.sends_to.iter().any(|sends| match &sends.host {
                SendsHost::Named(_) => false,
                SendsHost::OfInput(link) => !sends.inputs.contains(&link.of_input),
            }),
            "sends_to takes its host from an input that it does not list in inputs",
        );
        fault(
            self.opens.contains(&LinkKind::Web),
            "opens names web, but where a web address leads belongs in sends_to",
        );
        fault(
            self.risk == Risk::Read && !self.opens.is_empty(),
            "an operation of risk read cannot open a link",
        );
        fault(
            self.ai != AiUse::No && !self.opens.iter().all(|kind| kind.is_for_ai()),
            "a step of a model opens only web and mail addresses",
        );
        fault(
            self.unlisted && self.ai != AiUse::No,
            "an unlisted operation cannot be offered to the AI",
        );
        let hosts: BTreeSet<_> = self.sends_to.iter().map(|sends| &sends.host).collect();
        fault(
            hosts.len() < self.sends_to.len(),
            "sends_to names a host twice",
        );
        for field in &self.input {
            for text in field.faults() {
                fault(true, &format!("{}: {text}", field.name));
            }
        }
        faults
    }
}

impl Operation {
    /// Holds a resolved call to what the registry promises, or says how it goes
    /// beyond that. No call is shown or runs without this.
    pub fn check(
        &self,
        caller: &Caller,
        trigger: Trigger,
        call: ResolvedCall,
    ) -> Result<CheckedCall, String> {
        self.stays_within(caller, trigger, &call)?;
        Ok(CheckedCall::new(call, caller.clone(), trigger))
    }

    fn stays_within(
        &self,
        caller: &Caller,
        trigger: Trigger,
        call: &ResolvedCall,
    ) -> Result<(), String> {
        let spec = &self.spec;
        if call.operation != self.name || call.risk != spec.risk {
            return Err("it names another operation or another risk".into());
        }
        has_words(caller, call)?;
        if *caller != Caller::Person && spec.ai == AiUse::No {
            return Err("it is not offered to the AI".into());
        }
        if trigger == Trigger::Typing && !spec.as_you_type {
            return Err("it does not run while the person is typing".into());
        }
        if trigger == Trigger::Typing && call.reach() >= Reach::Outside {
            return Err("it wants to send while the person is typing".into());
        }
        match (&self.name.extension, &call.tool_input) {
            (None, None) => {}
            (Some(_), Some(input)) if !call.input.values.is_empty() || !is_exact(&input.0) => {
                return Err("its input could reach the extension changed".into());
            }
            (Some(_), Some(_)) => {}
            _ => return Err("only a tool of an extension has a tool input".into()),
        }
        for outgoing in &call.sends {
            self.check_outgoing(outgoing, call)?;
        }
        if spec.risk != Risk::Read && call.targets.is_empty() {
            return Err("it changes something without naming it".into());
        }
        // Without a fact the second look would have nothing to compare.
        let is_bare = |target: &&Target| target.known().next().is_none();
        let bare = call.targets.iter().find(is_bare);
        if let Some(bare) = bare.filter(|_| spec.risk == Risk::Destroy) {
            return Err(format!("it destroys {} without a fact about it", bare.name));
        }
        if let Some(extension) = &self.name.extension {
            let is_own = |target: &Target| {
                let commit = target.facts.get("commit");
                target.id == extension.as_str()
                    && matches!(commit, Some(Value::Text(commit)) if !commit.is_empty())
            };
            let named = call.targets.iter();
            let mut named = named.filter(|target| target.kind == TargetKind::Extension);
            if !named.next().is_some_and(is_own) || named.next().is_some() {
                return Err("it does not name its own extension with its commit".into());
            }
        }
        if let Some(link) = call
            .targets
            .iter()
            .find(|target| target.kind == TargetKind::Link && !spec.says_where(&target.id, call))
        {
            return Err(match LinkKind::of(&link.id) {
                None => format!("it opens {}, which nobody may open", link.name),
                Some(_) => format!("it opens {} without saying where that leads", link.name),
            });
        }
        let mut opened = call.targets.iter();
        if let Some(file) = opened.find(|target| target.opens_a_stand_in())
            && *caller != Caller::Person
        {
            return Err(format!(
                "it opens {}, which only stands for something else, so nobody sees what opens",
                file.name
            ));
        }
        if let Some(note) = call
            .reads
            .iter()
            .find(|note| !spec.reads.iter().any(|from| from.covers(note.from)))
        {
            return Err(format!("it reads {:?}, which is not declared", note.from));
        }
        let mut seen = BTreeSet::new();
        if let Some(twice) = call
            .targets
            .iter()
            .find(|target| !seen.insert((target.kind, &target.id)))
        {
            return Err(format!("it names {} twice", twice.name));
        }
        Ok(())
    }

    fn check_outgoing(&self, outgoing: &Outgoing, call: &ResolvedCall) -> Result<(), String> {
        let leads_there = |allowed: &&SendsTo| match &allowed.host {
            SendsHost::Named(host) => host.as_str() == outgoing.to.as_str(),
            SendsHost::OfInput(OfInput { of_input }) => call
                .input
                .values
                .get(of_input)
                .is_some_and(|links| has_link_to(links, &outgoing.to)),
        };
        let Some(allowed) = self.spec.sends_to.iter().find(leads_there) else {
            return Err(format!(
                "it sends to {}, which is not declared",
                outgoing.to
            ));
        };
        for name in &outgoing.inputs {
            if !allowed.inputs.contains(name) {
                return Err(format!("it sends {name}, which is not declared"));
            }
            if !call.input.has(name.as_str()) {
                return Err(format!("it sends {name}, which is empty"));
            }
        }
        let has = |name: &&FieldName| call.input.has(name.as_str());
        let mut filled = allowed.inputs.iter().filter(has);
        match filled.find(|name| !outgoing.inputs.contains(name)) {
            Some(name) => Err(format!("it does not say that it sends {name}")),
            None => Ok(()),
        }
    }
}

/// Whether the card has words for everything it shows. A person who only looks
/// something up sees the result and no card, unless the call asks something.
fn has_words(caller: &Caller, call: &ResolvedCall) -> Result<(), String> {
    let is_blank = |text: &str| text.trim().is_empty();
    let has_a_card = *caller != Caller::Person || call.risk != Risk::Read || call.confirm.is_some();
    if has_a_card && is_blank(&call.does) {
        return Err("it does not say what it does".into());
    }
    if call.confirm.as_deref().is_some_and(is_blank) {
        return Err("it asks an empty question".into());
    }
    if let Some(note) = call.reads.iter().find(|note| is_blank(&note.what)) {
        return Err(format!("it reads {:?} without saying what", note.from));
    }
    if let Some(target) = call.targets.iter().find(|target| is_blank(&target.name)) {
        return Err(format!("it names {} without a name to show", target.id));
    }
    Ok(())
}

pub(super) fn reach(risk: Risk, sends: bool) -> Reach {
    match risk {
        _ if sends => Reach::Outside,
        Risk::Read => Reach::Here,
        Risk::Change | Risk::Destroy => Reach::Computer,
    }
}

fn has_link_to(links: &Value, place: &Destination) -> bool {
    match links {
        Value::Text(link) => Destination::of_link(link).as_ref() == Some(place),
        Value::List(links) => links.iter().any(|link| has_link_to(link, place)),
        Value::Flag(_) | Value::Integer(_) => false,
    }
}

/// Whether JavaScript reads the same numbers that were approved.
fn is_exact(value: &serde_json::Value) -> bool {
    use serde_json::Value::{Array, Number, Object};
    match value {
        Number(number) => {
            number.is_f64()
                || number.as_i64().is_some_and(|number| {
                    (-Value::LARGEST_INTEGER..=Value::LARGEST_INTEGER).contains(&number)
                })
        }
        Array(items) => items.iter().all(is_exact),
        Object(fields) => fields.values().all(is_exact),
        _ => true,
    }
}
