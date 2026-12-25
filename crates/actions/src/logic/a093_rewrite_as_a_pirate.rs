//! Action 93: Rewrite as a pirate.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use linkify::LinkFinder;
use regex::Regex;
use thiserror::Error;
use unicode_normalization::char::is_combining_mark;

use super::a091_make_text_sarcastic::{
    Chance, MAX_BYTES, Remarks, Shown, TOO_LONG, TYPE_SOMETHING, is_apostrophe, lines, that_fit,
    with_commas,
};

pub const HINT: &str = "Type a sentence that has never been to sea";
pub const COPIED: &str = "Copied, lightly salted.";

const SWAPPED: &str = "{n} words went to sea. The rest stayed ashore.";
const SWAPPED_ONE: &str = "1 word went to sea. The rest stayed ashore.";
const LINES: [&str; 14] = [
    "The ship is implied.",
    "The tone is now coastal.",
    "Salt was applied by hand.",
    "The words come from a fixed list. No pirate was hired.",
    "The grammar went over the side early.",
    "Nothing was plundered. The original is where you left it.",
    "Do not use this text for navigation.",
    "The text lists slightly to port.",
    "Barnacles should be expected by Thursday.",
    "A small flag has been considered.",
    "The filing cabinet is now listed as cargo.",
    "The office plant has been reclassified as land.",
    "Seaworthy in light winds and short replies.",
    "The text left the harbor at walking pace.",
];
const EVERY_WORD: &str = "Every word went to sea. Nobody is minding the shore.";
/// Lines for a result that has these words in it.
const ABOUT_WORDS: [(&str, &str); 5] = [
    (
        "doubloons",
        "Doubloons are a figure of speech. The amount owed is unchanged.",
    ),
    ("paper cannon", "The paper cannon is still out of toner."),
    (
        "bilge pump",
        "The bilge pump is the server. Please continue to report leaks.",
    ),
    (
        "chart o' small boxes",
        "The chart is still a spreadsheet underneath.",
    ),
    (
        "hardtack",
        "Hardtack keeps for years, which is its main quality.",
    ),
];
const PARLEY: &str = "A parley is still a meeting. Bring notes.";
const BARRELS: &str = "Most of the office is now barrels. This is normal at sea.";
const APOSTROPHES: &str = "The apostrophes are holding the rigging together.";
const PARROT: &str = "The position of parrot remains open.";
const GULL: &str = "A gull has been seen near the second word.";
const STOWAWAY: &str = "One word was found to be a stowaway and was allowed to stay.";
/// It cannot promise that code still works, because not all code looks like code.
const KEPT_DRY: &str = "Links, email addresses and what looks like code were kept dry. Put code between backticks to keep all of it.";

/// Where a phrase can only mean what is on the list. Everywhere else the words that
/// were typed stay, because they are never wrong. As a sentence of its own, every
/// phrase fits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Anywhere,
    /// "Hello, thank you for this", but not "we thank you for this".
    Start,
    /// "It is broken again", but not "he has broken the printer".
    End,
    /// "The app is not working", but not "we are not working today".
    Last,
    /// "The rent", but not "we rent a car".
    AfterArticle,
    /// "He's the boss", but not "he's told the boss", which is short for has.
    BeforeArticle,
    /// "What's the plan?", but not "what's the boss done?".
    Question,
    /// "Please look at this", but not "have a look at this".
    Deed,
    /// "Can you let me know by Monday?", but not "he let me know the price".
    Request,
    /// "The app crashed.", but not "has the app crashed?".
    ShortSentence,
    Alone,
}

/// Everyday words and what a pirate says. The entries that start with a, an, the,
/// my or your keep the article right, so do not merge them.
static WORDS: [(&str, &str); 493] = [
    ("hello", "ahoy"),
    ("hi", "ahoy"),
    ("hey", "ahoy"),
    ("hi all", "ahoy, all hands"),
    ("hi everyone", "ahoy, all hands"),
    ("hello everyone", "ahoy, all hands"),
    ("dear all", "ahoy, all hands"),
    ("hi team", "ahoy, crew"),
    ("dear team", "ahoy, crew"),
    ("to whom it may concern", "ahoy, whoever be on watch"),
    ("good night", "quiet watch"),
    ("goodbye", "fair winds"),
    ("bye", "fair winds"),
    ("best regards", "fair winds and dry socks"),
    ("kind regards", "fair winds and dry biscuits"),
    ("see you", "spy ye"),
    ("see you later", "spy ye on a later tide"),
    ("talk to you later", "parley with ye on a later tide"),
    ("talk to you soon", "parley with ye within a few tides"),
    ("congratulations", "three cheers from the deck"),
    ("happy birthday", "happy launchin' day"),
    ("nice to meet you", "good to have ye alongside"),
    ("have a good weekend", "enjoy yer shore leave"),
    ("have a great weekend", "enjoy yer shore leave"),
    ("a hello", "an ahoy"),
    ("yes", "aye"),
    ("a yes", "an aye"),
    ("yeah", "aye"),
    ("yep", "aye"),
    ("nope", "nay"),
    ("no problem", "calm water"),
    ("no problem at all", "calm water"),
    ("no worries", "calm water"),
    ("no worries at all", "calm water"),
    ("to thank you", "to give ye me thanks"),
    ("please", "kindly"),
    ("understood", "fathomed"),
    ("fyi", "hear ye"),
    ("for your information", "hear ye"),
    ("in my opinion", "by me compass"),
    ("as soon as possible", "before the tide turns"),
    ("asap", "before the tide turns"),
    ("oops", "that were a wave"),
    ("wow", "well, polish the anchor"),
    ("maybe", "if the wind allows"),
    ("a maybe", "an if the wind allows"),
    ("perhaps", "if the wind allows"),
    ("probably", "by most charts"),
    ("definitely", "by every chart"),
    ("is", "be"),
    ("are", "be"),
    ("i am", "I be"),
    ("am i", "be I"),
    ("i'm", "I be"),
    ("you're", "ye be"),
    ("we're", "we be"),
    ("they're", "they be"),
    ("it's been", "it has been"),
    ("it's got", "it has got"),
    ("that's been", "that has been"),
    ("there's been", "there has been"),
    ("isn't", "be not"),
    ("aren't", "be not"),
    ("is being", "be bein'"),
    ("are being", "be bein'"),
    ("you", "ye"),
    ("your", "yer"),
    ("yours", "yers"),
    ("yourself", "yerself"),
    ("you'll", "ye'll"),
    ("you've", "ye've"),
    ("you'd", "ye'd"),
    ("my", "me"),
    ("myself", "meself"),
    ("them", "'em"),
    ("of", "o'"),
    ("for", "fer"),
    ("before", "afore"),
    ("between", "betwixt"),
    ("never", "ne'er"),
    ("nothing", "naught"),
    ("very", "mighty"),
    ("over there", "yonder"),
    ("friend", "matey"),
    ("friends", "mateys"),
    ("guys", "mateys"),
    ("everyone", "all hands"),
    ("everybody", "all hands"),
    ("people", "hands"),
    ("someone", "some hand"),
    ("somebody", "some hand"),
    ("nobody", "not one hand"),
    ("team", "crew"),
    ("teams", "crews"),
    ("colleague", "crewmate"),
    ("colleagues", "crewmates"),
    ("coworker", "crewmate"),
    ("coworkers", "crewmates"),
    ("boss", "captain"),
    ("manager", "captain"),
    ("managers", "captains"),
    ("an intern", "a cabin hand"),
    ("interns", "cabin hands"),
    ("an accountant", "a purser"),
    ("accountant", "purser"),
    ("customer", "passenger"),
    ("customers", "passengers"),
    ("neighbor", "ship alongside"),
    ("neighbors", "ships alongside"),
    ("company", "fleet"),
    ("companies", "fleets"),
    ("at work", "aboard"),
    ("an office", "a ship"),
    ("office", "ship"),
    ("offices", "ships"),
    ("desk", "chart table"),
    ("desks", "chart tables"),
    ("tables", "flat barrels"),
    ("fridge", "cold barrel"),
    ("computer", "thinkin' barrel"),
    ("computers", "thinkin' barrels"),
    ("laptop", "foldin' barrel"),
    ("laptops", "foldin' barrels"),
    ("headphones", "ear barrels"),
    ("door", "hatch"),
    ("doors", "hatches"),
    ("room", "cabin"),
    ("rooms", "cabins"),
    ("meeting room", "parley cabin"),
    ("meeting rooms", "parley cabins"),
    ("floor", "deck"),
    ("floors", "decks"),
    ("wall", "bulkhead"),
    ("walls", "bulkheads"),
    ("window", "porthole"),
    ("windows", "portholes"),
    ("kitchen", "galley"),
    ("stairs", "ladder"),
    ("upstairs", "aloft"),
    ("downstairs", "below decks"),
    ("an elevator", "a hoist"),
    ("elevator", "hoist"),
    ("bed", "hammock"),
    ("couch", "wide hammock"),
    ("an umbrella", "a hand sail"),
    ("umbrella", "hand sail"),
    ("at home", "in home port"),
    ("from home", "from home port"),
    ("go home", "make fer home port"),
    ("going home", "makin' fer home port"),
    ("went home", "made fer home port"),
    ("city", "port"),
    ("cities", "ports"),
    ("town", "small port"),
    ("the store", "the tradin' post"),
    ("restaurant", "shore galley"),
    ("restaurants", "shore galleys"),
    ("an airport", "a high harbor"),
    ("airport", "high harbor"),
    ("car", "longboat"),
    ("cars", "longboats"),
    ("bikes", "two-wheeled dinghies"),
    ("bus", "ferry"),
    ("bus stop", "ferry landin'"),
    ("parked", "moored"),
    ("parking lot", "dry harbor"),
    ("traffic", "crowded water"),
    ("trips", "crossin's"),
    ("flight", "crossin' by air"),
    ("flights", "crossin's by air"),
    ("meetings", "parleys"),
    ("video call", "hail by lantern"),
    ("video calls", "hails by lantern"),
    ("call", "hail"),
    ("calls", "hails"),
    ("called", "hailed"),
    ("calling", "hailin'"),
    ("talk to", "parley with"),
    ("talk about", "parley about"),
    ("talked to", "parleyed with"),
    ("talking about", "parleyin' about"),
    ("small talk", "harbor talk"),
    ("an agenda", "an order o' sailin'"),
    ("agenda", "order o' sailin'"),
    ("calendar", "tide table"),
    ("calendars", "tide tables"),
    ("my schedule", "me tide table"),
    ("your schedule", "yer tide table"),
    ("the schedule", "the tide table"),
    ("deadline", "turn o' the tide"),
    ("deadlines", "turns o' the tide"),
    ("the plan", "the headin'"),
    ("a plan", "a headin'"),
    ("our plan", "our headin'"),
    ("good plan", "seaworthy headin'"),
    ("great plan", "fully seaworthy headin'"),
    ("an idea", "a notion"),
    ("idea", "notion"),
    ("ideas", "notions"),
    ("projects", "voyages"),
    ("goal", "distant shore"),
    ("goals", "distant shores"),
    ("task", "deck chore"),
    ("tasks", "deck chores"),
    ("to-do list", "manifest o' chores"),
    ("the list", "the manifest"),
    ("a list", "a manifest"),
    ("work", "toil"),
    ("works", "toils"),
    ("worked", "toiled"),
    ("working", "toilin'"),
    ("an interview", "a crew inspection"),
    ("a promotion", "a bigger hat"),
    ("promotion", "bigger hat"),
    ("a raise", "a larger share o' the haul"),
    ("salary", "share o' the haul"),
    ("bonus", "second helpin' o' the haul"),
    ("resign", "hand back the hat"),
    ("resigned", "handed back the hat"),
    ("the weekend", "shore leave"),
    ("weekend", "shore leave"),
    ("vacation", "long shore leave"),
    ("a vacation", "a long shore leave"),
    ("monday", "Swabbin' Day"),
    ("friday", "Shore Leave Eve"),
    ("money", "doubloons"),
    ("dollar", "doubloon"),
    ("dollars", "doubloons"),
    ("an expensive", "a doubloon-heavy"),
    ("expensive", "doubloon-heavy"),
    ("cheap", "doubloon-light"),
    ("prices", "tolls"),
    ("for free", "without toll"),
    ("for good", "fer good"),
    ("taxes", "harbor dues"),
    ("budgets", "ration books"),
    ("an invoice", "a bill o' ladin'"),
    ("invoices", "bills o' ladin'"),
    ("rules", "ship's orders"),
    ("questions", "queries fer the captain"),
    ("good question", "seaworthy query"),
    ("news", "word from shore"),
    ("an email", "a bottled letter"),
    ("an email address", "a harbor address"),
    ("email address", "harbor address"),
    ("an inbox", "a bottle beach"),
    ("inbox", "bottle beach"),
    ("an attachment", "a parcel on a string"),
    ("attachment", "parcel on a string"),
    ("attachments", "parcels on strings"),
    ("the attached", "the tied-on"),
    ("please find attached", "kindly find, tied on with string,"),
    ("message", "signal"),
    ("messages", "signals"),
    ("reply", "hail back"),
    ("replied", "hailed back"),
    ("folder", "sea chest"),
    ("folders", "sea chests"),
    ("paper", "parchment"),
    ("pen", "quill"),
    ("notebook", "logbook"),
    ("a report", "a logbook entry"),
    ("the report", "the logbook entry"),
    ("my report", "me logbook entry"),
    ("your report", "yer logbook entry"),
    ("this report", "this logbook entry"),
    ("spreadsheet", "chart o' small boxes"),
    ("spreadsheets", "charts o' small boxes"),
    ("presentation", "lantern show"),
    ("presentations", "lantern shows"),
    ("phones", "speakin' trumpets"),
    ("screens", "glowin' portholes"),
    ("printer", "paper cannon"),
    ("printers", "paper cannons"),
    ("keyboard", "tray o' small planks"),
    ("keyboards", "trays o' small planks"),
    ("mouse", "ship's rat"),
    ("battery", "powder store"),
    ("cable", "rope"),
    ("cables", "ropes"),
    ("password", "secret knock"),
    ("passwords", "secret knocks"),
    ("website", "small island"),
    ("websites", "small islands"),
    ("the internet", "the open sea"),
    ("internet", "open sea"),
    ("the cloud", "the fog bank"),
    ("the wi-fi", "the signal flag"),
    ("the wifi", "the signal flag"),
    ("wi-fi", "signal flag"),
    ("wifi", "signal flag"),
    ("an app", "a contraption"),
    ("app", "contraption"),
    ("apps", "contraptions"),
    ("software", "riggin'"),
    ("server", "bilge pump"),
    ("servers", "bilge pumps"),
    ("database", "cargo hold"),
    ("databases", "cargo holds"),
    ("backup", "spare hull"),
    ("backups", "spare hulls"),
    ("problem", "leak"),
    ("problems", "leaks"),
    ("problem with", "leak in"),
    ("problems with", "leaks in"),
    ("an issue", "a leak"),
    ("an issue with", "a leak in"),
    ("issue with", "leak in"),
    ("issues with", "leaks in"),
    ("an error", "a wrong turn"),
    ("error", "wrong turn"),
    ("errors", "wrong turns"),
    ("mistake", "wrong turn"),
    ("mistakes", "wrong turns"),
    ("an update", "a fresh coat o' tar"),
    ("the update", "the fresh coat o' tar"),
    ("fix", "patch"),
    ("fixed", "patched"),
    ("fixing", "patchin'"),
    ("restart", "re-rig"),
    ("restarted", "re-rigged"),
    ("save", "stow"),
    ("saved", "stowed"),
    ("saving", "stowin'"),
    ("delete", "heave overboard"),
    ("delete it", "heave it overboard"),
    ("delete them", "heave 'em overboard"),
    ("deleted", "heaved overboard"),
    ("deleted it", "heaved it overboard"),
    ("deleted them", "heaved 'em overboard"),
    ("download it", "haul it aboard"),
    ("download them", "haul 'em aboard"),
    ("downloaded", "hauled aboard"),
    ("downloaded it", "hauled it aboard"),
    ("downloaded them", "hauled 'em aboard"),
    ("downloading", "haulin' aboard"),
    ("downloading it", "haulin' it aboard"),
    ("downloading them", "haulin' 'em aboard"),
    ("install it", "bolt it to the deck"),
    ("install them", "bolt 'em to the deck"),
    ("installed", "bolted to the deck"),
    ("an installed", "a bolted-down"),
    ("installed it", "bolted it to the deck"),
    ("installed them", "bolted 'em to the deck"),
    ("cancel", "scuttle"),
    ("canceled", "scuttled"),
    ("delayed", "becalmed"),
    ("a delay", "a lack o' wind"),
    ("the delay", "the lack o' wind"),
    ("buy", "barter fer"),
    ("bought", "bartered fer"),
    ("take the", "make off with the"),
    ("took the", "made off with the"),
    ("take a break", "take to the hammock"),
    ("take place", "come about"),
    ("takes place", "comes about"),
    ("took place", "came about"),
    ("take a look at", "train the spyglass on"),
    ("borrow", "briefly plunder"),
    ("borrowed", "briefly plundered"),
    ("write", "ink"),
    ("wrote", "inked"),
    ("written", "inked"),
    ("a written", "an inked"),
    ("writing", "inkin'"),
    ("a writing", "an inkin'"),
    ("find out", "learn by spyglass"),
    ("found out", "learned by spyglass"),
    ("found", "sighted"),
    ("looking at", "trainin' the spyglass on"),
    ("looking for", "scourin' the charts fer"),
    ("searching for", "scourin' the charts fer"),
    ("look forward to", "keep a weather eye out fer"),
    ("looking forward to", "keepin' a weather eye out fer"),
    ("think", "reckon"),
    ("thinks", "reckons"),
    ("want", "be wantin'"),
    ("wants", "be wantin'"),
    ("no need", "no call"),
    ("in need of", "short o'"),
    ("going to", "bound to"),
    ("waiting", "lyin' at anchor"),
    ("stopped", "belayed"),
    ("hurry up", "hoist more sail"),
    ("in a hurry", "under full sail"),
    ("slow down", "ease the sails"),
    ("arrive", "make port"),
    ("arrived", "made port"),
    ("clean the", "swab the"),
    ("clean my", "swab me"),
    ("clean your", "swab yer"),
    ("clean up", "swab down"),
    ("cleaning", "swabbin'"),
    ("a broken", "a grounded"),
    ("the broken", "the grounded"),
    ("a missing", "a wandered-off"),
    ("the missing", "the wandered-off"),
    ("a busy", "a heavy-weather"),
    ("a late", "a slow-tide"),
    ("the late reply", "the slow-tide hail back"),
    ("an early", "a first-tide"),
    ("on time", "with the tide"),
    ("today", "this tide"),
    ("tomorrow", "next tide"),
    ("tomorrow morning", "first light"),
    ("yesterday", "last tide"),
    ("tonight", "by lantern light"),
    ("as soon as", "the moment"),
    ("too soon", "ahead o' the tide"),
    ("right now", "this very bell"),
    ("an hour", "a turn o' the glass"),
    ("hour", "turn o' the glass"),
    ("hours", "turns o' the glass"),
    ("half an hour", "half a turn o' the glass"),
    ("minute", "grain o' sand"),
    ("minutes", "grains o' sand"),
    ("good", "seaworthy"),
    ("great", "fully seaworthy"),
    ("perfect", "watertight"),
    ("a bad", "an unseaworthy"),
    ("bad", "unseaworthy"),
    ("terrible", "deeply unseaworthy"),
    ("an awful", "a deeply unseaworthy"),
    ("awful", "deeply unseaworthy"),
    ("nice", "well-caulked"),
    ("beautiful", "handsomely rigged"),
    ("an important", "a flag-worthy"),
    ("important", "flag-worthy"),
    ("an urgent", "a gale-force"),
    ("urgent", "gale-force"),
    ("an easy", "a fair-weather"),
    ("easy", "fair-weather"),
    ("difficult", "rough-water"),
    ("slow", "becalmed"),
    ("a new", "a freshly tarred"),
    ("the new", "the freshly tarred"),
    ("my new", "me freshly tarred"),
    ("your new", "yer freshly tarred"),
    ("our new", "our freshly tarred"),
    ("big", "three-masted"),
    ("huge", "four-masted"),
    ("small", "dinghy-sized"),
    ("tiny", "thimble-sized"),
    ("a lot of", "a full hold o'"),
    ("lots of", "a full hold o'"),
    ("everything", "the whole cargo"),
    ("something", "some cargo"),
    ("stuff", "loose cargo"),
    ("thing", "piece o' cargo"),
    ("things", "pieces o' cargo"),
    ("gift", "bit o' treasure"),
    ("gifts", "bits o' treasure"),
    ("a surprise", "an uncharted rock"),
    ("packages", "crates"),
    ("song", "shanty"),
    ("songs", "shanties"),
    ("music", "shanties"),
    ("story", "yarn"),
    ("stories", "yarns"),
    ("cat", "ship's cat"),
    ("cats", "ship's cats"),
    ("dog", "ship's dog"),
    ("dogs", "ship's dogs"),
    ("bird", "parrot"),
    ("birds", "parrots"),
    ("food", "rations"),
    ("breakfast", "first biscuit"),
    ("lunch", "midday biscuit"),
    ("dinner", "last biscuit"),
    ("bread", "hardtack"),
    ("cake", "soft hardtack"),
    ("sandwich", "stacked hardtack"),
    ("sandwiches", "stacked hardtack"),
    ("pizza", "round hardtack"),
    ("coffee", "hot tar"),
    ("tea", "pale tar"),
    ("soup", "warm harbor"),
    ("turn left", "turn to port"),
    ("turn right", "turn to starboard"),
    ("in front of", "off the bow o'"),
    ("is behind the", "be astern o' the"),
    ("are behind the", "be astern o' the"),
    ("next to", "alongside"),
    ("outside the", "over the side o' the"),
    ("you're welcome to", "ye be welcome to"),
    ("you are welcome to", "ye be welcome to"),
    ("isn't it", "be it not"),
    ("isn't there", "be there not"),
    ("aren't you", "be ye not"),
    ("aren't they", "be they not"),
    ("aren't we", "be we not"),
    ("my plan", "me headin'"),
    ("your plan", "yer headin'"),
];

/// The same for words that mean two things.
static WORDS_IN_PLACE: [(Place, &[(&str, &str)]); 10] = [
    (
        Place::Start,
        &[
            ("good morning", "fair winds this mornin'"),
            ("good afternoon", "fair winds this afternoon"),
            ("good evening", "fair winds this evenin'"),
            ("good luck", "steady wind to ye"),
            ("happy new year", "fair winds fer the year"),
            ("okay", "aye"),
            ("of course", "aye"),
            ("of course not", "nay"),
            ("no thanks", "nay, with me thanks"),
            ("no thank you", "nay, with me thanks"),
            ("thanks", "me thanks"),
            ("many thanks", "me thanks"),
            ("thanks a lot", "me thanks, by the barrel"),
            ("thank you", "ye have me thanks"),
            (
                "thank you very much",
                "ye have me thanks and a spare biscuit",
            ),
            ("sorry", "beggin' pardon"),
            ("welcome to", "welcome aboard"),
            ("isn't that", "be that not"),
        ],
    ),
    (
        Place::End,
        &[
            ("in the office", "aboard"),
            ("at the office", "aboard"),
            ("on the left", "to port"),
            ("on the right", "to starboard"),
            ("let's start", "let's cast off"),
            ("email me", "send me a bottle"),
            ("email you", "send ye a bottle"),
            ("email us", "send us a bottle"),
            ("leaving", "weighin' anchor"),
            ("attached", "tied on with string"),
            ("postponed", "put back in harbor"),
            ("broken", "run aground"),
            ("cash", "loose doubloons"),
            ("has crashed", "has run aground"),
            ("have crashed", "have run aground"),
            ("busy", "up to the gunwales"),
            ("late", "behind the tide"),
            ("early", "ahead o' the tide"),
            ("soon", "within a few tides"),
            ("quickly", "under full sail"),
            ("slowly", "at half sail"),
        ],
    ),
    (
        Place::Last,
        &[
            ("let's go", "let's cast off"),
            // Only with "it", which is never a person. Sam does not work, but floats.
            ("it doesn't work", "it won't float"),
            ("it does not work", "it will not float"),
            ("it didn't work", "it did not float"),
            ("not working", "adrift"),
            ("isn't working", "be adrift"),
        ],
    ),
    (
        Place::AfterArticle,
        &[
            ("email", "bottled letter"),
            ("emails", "bottled letters"),
            ("rent", "moorin' fee"),
            ("meeting", "parley"),
            ("intern", "cabin hand"),
            ("person", "hand"),
            ("project", "voyage"),
            ("budget", "ration book"),
            ("price", "toll"),
            ("bank", "treasure house"),
            ("trip", "crossin'"),
            ("bike", "two-wheeled dinghy"),
            ("phone", "speakin' trumpet"),
            ("screen", "glowin' porthole"),
            ("microwave", "hot barrel"),
            ("table", "flat barrel"),
            ("chair", "sittin' barrel"),
            ("chairs", "sittin' barrels"),
            ("pencil", "dry quill"),
            ("package", "crate"),
            ("trash", "ballast"),
            ("invoice", "bill o' ladin'"),
            ("question", "query fer the captain"),
            ("interview", "crew inspection"),
            ("interviews", "crew inspections"),
            ("updates", "fresh coats o' tar"),
            ("slides", "lantern panes"),
            ("file", "scroll"),
            ("files", "scrolls"),
            ("document", "parchment"),
            ("documents", "parchments"),
            ("link", "towline"),
            ("links", "towlines"),
            ("issue", "leak"),
            ("issues", "leaks"),
            ("bug", "barnacle"),
            ("bugs", "barnacles"),
            ("code", "riggin'"),
            ("rule", "ship's order"),
            ("spam", "driftwood"),
        ],
    ),
    (
        Place::BeforeArticle,
        &[
            ("he's", "he be"),
            ("she's", "she be"),
            ("it's", "it be"),
            ("that's", "that be"),
            ("there's", "there be"),
            ("here's", "here be"),
        ],
    ),
    (
        Place::Question,
        &[
            ("what's", "what be"),
            ("where's", "where be"),
            ("who's", "who be"),
        ],
    ),
    (
        Place::Request,
        &[
            ("quit", "jump ship"),
            ("let me know", "send word"),
            ("wait", "lie at anchor"),
            ("hurry", "hoist more sail"),
        ],
    ),
    (
        Place::Deed,
        &[
            ("need", "be needin'"),
            ("needs", "be needin'"),
            ("stop", "belay"),
            ("look at", "train the spyglass on"),
            ("search for", "scour the charts fer"),
            ("download", "haul aboard"),
            ("install", "bolt to the deck"),
        ],
    ),
    (
        Place::ShortSentence,
        &[
            ("crashed", "ran aground"),
            ("is missing", "be off the chart"),
            ("are missing", "be off the chart"),
        ],
    ),
    (
        Place::Alone,
        &[
            ("i quit", "I be jumpin' ship"),
            ("take care", "mind the rocks"),
            ("you're welcome", "no trouble at all, matey"),
            ("you are welcome", "no trouble at all, matey"),
            ("missing", "off the chart"),
            ("behind", "astern o'"),
        ],
    ),
];

static TABLE: LazyLock<HashMap<&str, (Place, &str)>> = LazyLock::new(|| {
    let in_place = WORDS_IN_PLACE.iter().flat_map(|(place, pairs)| {
        let pairs = pairs.iter();
        pairs.map(|(everyday, pirate)| (*everyday, (*place, *pirate)))
    });
    let anywhere = WORDS.iter();
    let anywhere = anywhere.map(|(everyday, pirate)| (*everyday, (Place::Anywhere, *pirate)));
    anywhere.chain(in_place).collect()
});
/// How many words the longest phrase has.
static LONGEST: LazyLock<usize> = LazyLock::new(|| {
    let lengths = TABLE.keys().map(|phrase| phrase.split(' ').count());
    lengths.max().unwrap_or(1)
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PirateError {
    #[error("{}", TYPE_SOMETHING)]
    Empty,
    #[error("{}", TOO_LONG)]
    TooLong,
    #[error(
        "None of these words is on the list, which is in English only. Try hello, money or meeting."
    )]
    NothingToTranslate,
    /// There may be such words in the links and in what looks like code, or some that
    /// mean something else here.
    #[error(
        "Links, email addresses, what looks like code and words that can mean two things stay as they are. No other word here is on the list. Add a sentence with hello, money or friend."
    )]
    NothingElseToTranslate,
}

impl PirateError {
    /// Shown first, with the text of the error under it. A text that is too long
    /// has none.
    pub fn title(self) -> Option<&'static str> {
        match self {
            Self::Empty => Some("Nothing has gone to sea yet"),
            Self::TooLong => None,
            Self::NothingToTranslate | Self::NothingElseToTranslate => Some("Nothing to translate"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pirated {
    pub text: String,
    /// How many of the words that were typed are gone. A phrase of three counts
    /// as three.
    pub swapped: usize,
    /// How many words are left as they were.
    kept: usize,
    barrels: usize,
    has_meeting: bool,
    has_link_or_code: bool,
}

/// Swaps every word and phrase on the list, the longest first and in one pass, so
/// that a new word is never swapped again.
pub fn rewrite(text: &str) -> Result<Pirated, PirateError> {
    if text.len() > MAX_BYTES {
        return Err(PirateError::TooLong);
    }
    if text.trim().is_empty() {
        return Err(PirateError::Empty);
    }
    let untouched = links_and_code(text);
    let words = words(text, &untouched);
    let mut result = Pirated {
        text: String::with_capacity(text.len() + text.len() / 4),
        swapped: 0,
        kept: 0,
        barrels: 0,
        has_meeting: false,
        has_link_or_code: untouched.iter().any(|found| found.certain),
    };
    let mut known_word_stayed = false;
    let mut copied = 0;
    let mut at = 0;
    while let Some(word) = words.get(at) {
        let Some((count, pirate)) = phrase_at(text, &words, at, &mut known_word_stayed) else {
            result.kept += usize::from(word.plain.contains(char::is_alphabetic));
            at += 1;
            continue;
        };
        let typed = word.range.start..words[at + count - 1].range.end;
        result.text.push_str(&text[copied..typed.start]);
        copied = typed.end;
        result.text.push_str(&in_the_case_of(&text[typed], pirate));
        result.barrels += usize::from(pirate.contains("barrel") && !pirate.contains("thanks"));
        result.has_meeting |= matches!(pirate, "parley" | "parleys");
        result.swapped += count;
        at += count;
    }
    if result.swapped == 0 {
        return Err(if result.has_link_or_code || known_word_stayed {
            PirateError::NothingElseToTranslate
        } else {
            PirateError::NothingToTranslate
        });
    }
    result.text.push_str(&text[copied..]);
    Ok(result)
}

impl Pirated {
    pub fn remarks(&self, shown: &mut Shown, chance: &mut Chance<'_>) -> Remarks {
        let notices = that_fit(&[(self.has_link_or_code, KEPT_DRY)]);

        let small = self.text.to_lowercase();
        let mut fitting = that_fit(&[
            (self.kept == 0 && self.swapped > 1, EVERY_WORD),
            (self.has_meeting, PARLEY),
            (self.barrels >= 3, BARRELS),
            (
                small.chars().filter(|c| is_apostrophe(*c)).count() >= 4,
                APOSTROPHES,
            ),
        ]);
        let about = ABOUT_WORDS.iter().filter(|(word, _)| small.contains(word));
        fitting.extend(about.map(|(_, line)| *line));
        let mut lines = LINES.to_vec();
        lines.extend(that_fit(&[
            (self.kept > 0 && self.swapped > 1, SWAPPED),
            (self.kept > 0 && self.swapped == 1, SWAPPED_ONE),
        ]));
        let rare = that_fit(&[
            (true, PARROT),
            (self.kept + self.swapped > 1, GULL),
            (self.kept > 0, STOWAWAY),
        ]);
        let line = shown.next(&fitting, &rare, &lines, chance);
        Remarks {
            notices: notices.into_iter().map(str::to_owned).collect(),
            line: line.map(|line| line.replace("{n}", &with_commas(self.swapped))),
        }
    }
}

struct Word {
    range: Range<usize>,
    /// In small letters, with straight apostrophes and plain hyphens.
    plain: String,
    /// Part of a link, an address or code.
    untouched: bool,
}

/// Splits text into words. An apostrophe or a hyphen between two letters belongs
/// to the word, so today's and well-known are one word each.
fn words(text: &str, untouched: &[Untouched]) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut untouched = untouched.iter().peekable();
    let mut characters = text.char_indices().peekable();
    let mut open = false;
    while let Some((at, c)) = characters.next() {
        let next = characters.peek().map(|(_, next)| *next);
        let joins = open && (is_apostrophe(c) || is_hyphen(c)) && next.is_some_and(is_part_of_word);
        let end = at + c.len_utf8();
        if !joins && !is_part_of_word(c) {
            open = false;
            continue;
        }
        if !open {
            while untouched.next_if(|found| found.range.end <= at).is_some() {}
            words.push(Word {
                range: at..end,
                plain: String::new(),
                untouched: untouched
                    .peek()
                    .is_some_and(|found| found.range.start <= at),
            });
            open = true;
        }
        if let Some(word) = words.last_mut() {
            word.range.end = end;
            match c {
                _ if is_apostrophe(c) => word.plain.push('\''),
                _ if is_hyphen(c) => word.plain.push('-'),
                _ => word.plain.extend(c.to_lowercase()),
            }
        }
    }
    words
}

/// Accents and the invisible joiners of some scripts belong to the letter before.
fn is_part_of_word(c: char) -> bool {
    c.is_alphanumeric()
        || is_combining_mark(c)
        || matches!(c, '\u{ad}' | '\u{200c}' | '\u{200d}' | '\u{2060}')
}

fn is_hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}' | '\u{2011}')
}

/// The longest phrase that starts with this word, and how many words it has.
fn phrase_at(
    text: &str,
    words: &[Word],
    at: usize,
    known_word_stayed: &mut bool,
) -> Option<(usize, &'static str)> {
    let mut phrase = String::new();
    let mut found = None;
    for count in 1..=*LONGEST {
        let last = at + count - 1;
        // A phrase has one space between its words.
        let is_joined = count == 1 || gap_after(text, words, last - 1) == " ";
        let Some(word) = words.get(last).filter(|_| is_joined) else {
            break;
        };
        phrase.push_str(&word.plain);
        if let Some((place, pirate)) = TABLE.get(phrase.as_str()) {
            if !word.untouched && fits(*place, text, words, at..at + count) {
                found = Some((count, *pirate));
            } else {
                *known_word_stayed = true;
            }
        }
        if word.untouched {
            break;
        }
        phrase.push(' ');
    }
    found
}

/// Everything between a word and the next one, or the end of the text.
fn gap_after<'a>(text: &'a str, words: &[Word], at: usize) -> &'a str {
    let start = words.get(at).map_or(text.len(), |word| word.range.end);
    let end = words
        .get(at + 1)
        .map_or(text.len(), |next| next.range.start);
    &text[start..end]
}

/// Whether these words stand where the place says.
fn fits(place: Place, text: &str, words: &[Word], phrase: Range<usize>) -> bool {
    let is_joined = |at: usize| gap_after(text, words, at) == " ";
    // The nearest word is the first one, and all have one space between them.
    let before = |count: usize| {
        let at = phrase.start.checked_sub(count)?;
        (at..phrase.start)
            .all(is_joined)
            .then(|| words[at].plain.as_str())
    };
    let after = |count: usize| {
        let word = words.get(phrase.end + count - 1)?;
        (phrase.end..phrase.end + count)
            .all(|at| is_joined(at - 1))
            .then_some(word.plain.as_str())
    };
    let is_article = |word: Option<&str>| word.is_some_and(|word| ARTICLES.contains(&word));
    let starts_sentence = |at: usize| {
        let before = at.checked_sub(1);
        before.is_none_or(|before| ends_sentence(gap_after(text, words, before)))
    };
    // A name in quotes or the next line may still belong to what stands before.
    let nothing_after = |last: usize| {
        let gap = gap_after(text, words, last);
        last + 1 == words.len() || !gap.starts_with(char::is_whitespace) || ends_sentence(gap)
    };
    let is_start = starts_sentence(phrase.start);
    let last = phrase.end - 1;
    if is_start && (phrase.end == words.len() || ends_sentence(gap_after(text, words, last))) {
        return true;
    }
    let is_end = after(1).map_or_else(|| nothing_after(last), |next| CAN_FOLLOW.contains(&next));
    let is_after_subject = before(1).is_some_and(|word| SUBJECTS.contains(&word));
    // Did he quit, and please quit.
    let is_after_helper = before(1 + usize::from(is_after_subject))
        .is_some_and(|word| HELPERS.contains(&word) || word.ends_with("'ll"));
    match place {
        Place::Anywhere => true,
        Place::Start => is_start || gap_after(text, words, phrase.start - 1).contains(is_pause),
        Place::End => is_end && !before(1).is_some_and(|word| NOT_BEFORE_END.contains(&word)),
        Place::Last => is_end && after(1).is_none(),
        Place::AfterArticle => is_article(before(1)),
        Place::BeforeArticle => is_article(after(1)),
        Place::Question => {
            is_article(after(1)) && after(2).is_some() && nothing_after(phrase.end + 1)
        }
        Place::Deed => is_start || is_after_subject || is_after_helper,
        Place::Request => is_end && (is_start || is_after_helper),
        Place::ShortSentence => {
            is_end && is_article(before(2)) && starts_sentence(phrase.start - 2)
        }
        Place::Alone => false,
    }
}

/// One line break alone may stand in the middle of a sentence.
fn ends_sentence(gap: &str) -> bool {
    gap.contains(['.', '!', '?', ':', ';', '\u{2026}'])
        || lines(gap)
            .filter(|(_, line_break)| !line_break.is_empty())
            .count()
            > 1
}

/// A comma, or a dash of any length.
fn is_pause(c: char) -> bool {
    matches!(c, ',' | '-' | '\u{2012}'..='\u{2015}')
}

/// Not "this", because of "is this meeting your needs".
const ARTICLES: [&str; 6] = ["a", "an", "my", "our", "the", "your"];
const SUBJECTS: [&str; 7] = ["he", "i", "it", "she", "they", "we", "you"];
/// The verb after one of these is never in the past.
const HELPERS: [&str; 19] = [
    "can", "can't", "could", "did", "didn't", "do", "does", "doesn't", "don't", "let's", "might",
    "must", "please", "shall", "should", "to", "will", "won't", "would",
];
/// None of these is what somebody has broken, or what should be emailed.
const CAN_FOLLOW: [&str; 21] = [
    "about",
    "after",
    "again",
    "at",
    "because",
    "before",
    "but",
    "by",
    "for",
    "from",
    "if",
    "in",
    "now",
    "to",
    "today",
    "tomorrow",
    "tonight",
    "until",
    "when",
    "with",
    "yesterday",
];
/// How soon it is, but not how within a few tides it is, and never of behind the tide.
const NOT_BEFORE_END: [&str; 10] = [
    "as", "how", "more", "of", "pretty", "quite", "really", "so", "too", "very",
];

/// HELLO gives AHOY and Hello gives Ahoy. A single letter such as I is only a
/// capital, not a shout.
fn in_the_case_of(typed: &str, pirate: &str) -> String {
    let mut letters = typed.chars().filter(|c| c.is_alphabetic());
    let starts_big = letters.next().is_some_and(char::is_uppercase);
    let mut others = letters.peekable();
    if !starts_big {
        pirate.to_owned()
    } else if others.peek().is_some() && others.all(char::is_uppercase) {
        pirate.to_uppercase()
    } else {
        let first = pirate.find(char::is_alphabetic).unwrap_or(0);
        let (before, rest) = pirate.split_at(first);
        let mut rest = rest.chars();
        let first = rest.next().map(|c| c.to_ascii_uppercase());
        before.chars().chain(first).chain(rest).collect()
    }
}

/// A piece of text that would no longer work if its letters changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Untouched {
    pub range: Range<usize>,
    /// Not just two words with a slash between them, such as and/or.
    pub certain: bool,
}

/// Finds links, email addresses and code, in the order of the text. Code is what
/// stands between backticks or in a tag, a line that reads like a program, and any
/// piece without spaces that looks like a path, a name in a program or a flag.
pub(super) fn links_and_code(text: &str) -> Vec<Untouched> {
    let mut marked = between_backticks(text);
    marked.extend(between_rows_of_tildes(text));
    let links = LinkFinder::new();
    marked.extend(links.links(text).map(|link| link.start()..link.end()));
    // Signs inside a piece that is found already say nothing about the rest.
    let rest = without(text, &mut marked);
    let pieces = [&LINK_TARGET, &TAG, &PLACEHOLDER];
    let pieces = pieces.iter().flat_map(|piece| piece.find_iter(&rest));
    let several_paragraphs = |piece: &str| lines(piece).any(|(line, _)| line.trim().is_empty());
    marked.extend(
        pieces
            .filter(|piece| !several_paragraphs(piece.as_str()))
            .map(|piece| piece.range()),
    );
    let rest = without(text, &mut marked);
    marked.extend(calls_and_lines_of_code(&rest));
    marked.sort_by_key(|range| range.start);
    marked.push(text.len()..text.len());

    let mut found: Vec<Untouched> = Vec::new();
    let mut done = 0;
    for range in marked {
        let gap = done..range.start.max(done);
        let mut at = gap.start;
        for piece in text[gap].split_inclusive(char::is_whitespace) {
            let chunk = piece.trim_end();
            if looks_like_code(chunk) {
                found.push(Untouched {
                    range: at..at + chunk.len(),
                    certain: !could_be_words(chunk),
                });
            }
            at += piece.len();
        }
        let range = range.start.max(done)..range.end;
        if !range.is_empty() {
            done = range.end;
            let certain = true;
            found.push(Untouched { range, certain });
        }
    }
    found
}

fn pattern(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is fixed and used in a test")
}

/// Where a link in Markdown goes, with everything between its parentheses.
static LINK_TARGET: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\]\(<[^<>\r\n]*>[^()\r\n]*\)|\]\((?:[^()\r\n]|\([^()\r\n]*\))*\)"));
/// A tag of HTML, or a type with its parameters, such as `Vec<File>`.
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r#"(?:[\w:]+<\p{Lu}|<[/!?]?[A-Za-z])(?:[^<>=]|="[^"]*"|='[^']*'|=)*>"#)
});
/// What a template or a shell fills in, such as `{{ name }}` and `${name}`.
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| pattern(r"[{$]\{[^{}\r\n]*\}+"));

/// Pieces without spaces that look like code but may well be words: he/she/they,
/// child(ren), a word with the number of a footnote, two words with no space after
/// the period or the colon between them, and a word in quotes before a colon.
static COULD_BE_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?x) ^ ["'(\[*_\u{201c}\u{2018}]*
        [\p{L}\p{N}] [\p{L}\p{M}\p{N}'\u{2019}-]*
        (?: (?: / [\p{L}\p{M}'\u{2019}-]+ )+ /?
          | (?: \( [\p{L}\p{N}]{1,3} \) | \[ [\p{L}1-9] [\p{L}\p{N}]{0,2} \] )+
          | \. \p{Lu} [\p{L}\p{M}\p{N}'\u{2019}-]*
          | : [\p{L}\p{M}\p{N}'\u{2019}-]+
          | ":
        ) ["')\]*_.,:;!?\u{201d}\u{2019}\u{2026}]* $"#,
    )
});

/// Any of these makes a whole line code: a name in quotes with a value, as in JSON,
/// a brace with a space beside it or at an end of the line, a text in quotes that
/// is assigned, a parenthesis that opens at the end of the line, the sign that a
/// terminal shows before a command, and a line that imports something from a file.
static LINE_OF_CODE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?x) ^ [\s\[{(,]* "[^"]*" \s* : \s* (?: ["\[{\d-] | true | false | null | $ )
        | (?: ^ | [\s\w()\[=,>$] ) \{ (?: \s | $ )
        | (?: ^ | \s ) \}
        | [\w)\]\s] = \s* ["']
        | [\w$] \( \s* $
        | ^ \s* \$ \s+ \p{L}
        | ^ \s* (?: import | export ) \s+ (?: type \s+ )?
            (?: [\w$]+ \s* ,? \s* )? (?: \* (?: \s+ as \s+ [\w$]+ )? | \{ [^{}]* \} )? \s*
            from \s+ (?: "[^"]*" | '[^']*' ) \s* ;? \s* $
        | ^ \s* from \s+ [\w.]+ \s+ import \s+
            (?: [(*] | \w+ (?: \s+ as \s+ \w+ )? \s* (?: [,;\#] | $ ) )"#,
    )
});
/// People end the items of a list with a semicolon too.
static LIST_ITEM: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\s*(?:[-*+\u{2022}]|\w{1,3}[.)])\s"));
/// These lines and the ones below are code only if they hold one sentence. People
/// write whole paragraphs on one line, and a command in one of them does not make it
/// all code. A sign such as += or == does, and so do two commands in a row.
static OPERATOR_OR_COMMANDS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?x) ^ \s* (?: [\p{L}_$@] [^\s=;,!?"']* \s+ ){1,4}
            [-+*/%&|^.:!<>=]{1,2} = (?: \s | $ )
        | \s (?: && | \|\| ) \s"#,
    )
});
/// People write time = money too, so this needs another sign of code.
static ASSIGNMENT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"^\s*(?:[\p{L}_$@][^\s=;,!?"']*\s+){1,4}=(?:\s|$)"#));
static DECLARATION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^\s*(?:let|const|var)\s+[\w$]+\s"));
/// People end the lines of a poem with a semicolon. It makes a line code only after
/// a statement, a calculation, a condition, a type and a name, or a query, or with a
/// star, a pipe, a flag or a sign of C++. Types such as double and long are words too,
/// so they need a private or a const before them. The name of a class starts with a
/// capital, and a type with parameters is a row of fillers by now.
static STATEMENT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?x) (?:
            ^ \s* (?: return | throw | use | import | export | let | const | var ) \s+
                (?: (?: new | await | default ) \s+ )? \S+
          | ^ \s* (?: return | throw ) \s+ (?: "[^"]*" | [^\s,;]+ )
                (?: \s+ (?: [-+*/%?:<>] | [=!<>]==? | \?\? ) \s+ (?: "[^"]*" | [^\s,;]+ ) )+
          | ^ \s* (?: if | for | while | switch ) \s* \( .*
          | ^ \s* (?: int | float | bool | boolean | char | String ) \s+ \w+
          | ^ \s* (?: (?: public | private | protected | static | final | const | readonly
                    | unsigned ) \s+ )+
                (?: (?: [\p{Lu}~] [\w.~]* (?: < [^;]* > )? | int | float | bool | boolean | char
                        | string | double | long | short | byte ) [?\[\]]* \s+ \w+
                  | \w+ \?? : \s* [\p{Lu}~] \S* )
                (?: \s* = \s .* )?
          | ^ \s* (?: let | const | var ) \s+ \w+ \s* : \s* \S+
          | ^ \s* (?: SELECT | INSERT | UPDATE | DELETE | CREATE | DROP | ALTER ) \s
                (?: .* \s )? (?: FROM | INTO | SET | TABLE ) \s .*
          | \s (?: [*|] | --?[A-Za-z][\w-]* ) \s .*
          | \s (?: \* | --? ) [A-Za-z][\w-]*
          | .* (?: \w::\w | \s<<\s ) .*
        ) \s* ; \s* $"#,
    )
});
static SENTENCES: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"[\p{L}\p{N}][.!?]["')]*\s+\p{Lu}"#));
/// Not a number below zero.
static FLAG: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\s(?:--[a-z][\w-]*|-[a-z][a-z\d]*|-[A-Z])(?:[\s=;]|$)"));
/// A flag alone could also be a dash without its space. One of these settles it: a
/// semicolon, a pipe, an arrow, a variable, a path, a file name or a quote.
static BESIDE_A_FLAG: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?x) ;\s | \s[|]\s | \s\d?> | \$\w | \s(?:~|\.{1,2})?/\w
        | \w\.[a-z\d]{2,4}(?:\s|$) | \s--?[\w-]+\s+["']"#,
    )
});

const FILLER: char = '~';

/// The text with signs that mean nothing in place of the ranges, so that every
/// position stays the same. Puts the ranges in order.
fn without(text: &str, ranges: &mut [Range<usize>]) -> String {
    ranges.sort_by_key(|range| range.start);
    let mut rest = String::with_capacity(text.len());
    for range in ranges {
        if range.end > rest.len() {
            rest.push_str(&text[rest.len()..range.start.max(rest.len())]);
            rest.extend(std::iter::repeat_n(FILLER, range.end - rest.len()));
        }
    }
    rest.push_str(&text[rest.len()..]);
    rest
}

fn calls_and_lines_of_code(text: &str) -> Vec<Range<usize>> {
    struct Line {
        range: Range<usize>,
        is_code: bool,
        /// It could be text, but not right above or below a line of code.
        goes_with_code: bool,
    }

    let mut found = Vec::new();
    let mut all: Vec<Line> = Vec::new();
    let mut at = 0;
    for (line, line_break) in lines(text) {
        let calls = calls(line);
        let is_list_item = LIST_ITEM.is_match(line);
        let ends_with_semicolon = line.trim_end().ends_with(';');
        let is_assignment = ASSIGNMENT.is_match(line);
        let is_code = is_a_call(line, &calls)
            || LINE_OF_CODE.is_match(line)
            || !SENTENCES.is_match(line)
                && (OPERATOR_OR_COMMANDS.is_match(line)
                    || FLAG.is_match(line) && BESIDE_A_FLAG.is_match(line)
                    || !is_list_item && STATEMENT.is_match(line)
                    || is_assignment
                        && (ends_with_semicolon
                            || !calls.is_empty()
                            || DECLARATION.is_match(line)
                            || line
                                .split_whitespace()
                                .any(|piece| looks_like_code(piece) && !could_be_words(piece))));
        let is_indented = line.starts_with(['\t', ' ']) && !line.trim().is_empty();
        all.push(Line {
            range: at..at + line.len(),
            is_code,
            goes_with_code: !is_list_item && (is_indented || is_assignment || ends_with_semicolon),
        });
        found.extend(calls.iter().map(|call| at + call.start..at + call.end));
        at += line.len() + line_break.len();
    }
    for at in 1..all.len() {
        all[at].is_code |= all[at].goes_with_code && all[at - 1].is_code;
    }
    for at in (1..all.len()).rev() {
        all[at - 1].is_code |= all[at - 1].goes_with_code && all[at].is_code;
    }
    let code = all.into_iter().filter(|line| line.is_code);
    found.extend(code.map(|line| line.range));
    found
}

/// Whether the line is only a call, or ends with one and a colon or a semicolon.
fn is_a_call(line: &str, calls: &[Range<usize>]) -> bool {
    let end = line.trim_end().len();
    let start = end - line[..end].trim_start().len();
    calls.iter().any(|call| {
        let after = line[call.end..end].trim_start();
        (call.start <= start && after.is_empty()) || matches!(after, ":" | ";")
    })
}

/// Every name with parentheses right after it, up to the one that closes them. The
/// ends of friend(s) and child(ren) are none.
fn calls(line: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut open = Vec::new();
    let mut name = 0;
    let mut before = None;
    for (at, c) in line.char_indices() {
        match c {
            '(' => {
                let has_name =
                    before.is_some_and(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$'));
                open.push((has_name.then_some(name), at + 1));
                name = at + 1;
            }
            ')' => {
                if let Some((Some(name), start)) = open.pop() {
                    let inside = &line[start..at];
                    // The length in bytes comes first. Counting the characters between
                    // every pair would take too long when thousands of pairs stand
                    // inside each other.
                    let is_ending = inside.len() <= 3 * char::MAX.len_utf8()
                        && (1..=3).contains(&inside.chars().count())
                        && inside.chars().all(char::is_alphanumeric);
                    if !is_ending {
                        found.push(name..at + 1);
                    }
                }
            }
            '"' | '\'' | '[' | '{' | ',' | ';' => name = at + 1,
            _ if c.is_whitespace() => name = at + c.len_utf8(),
            _ => {}
        }
        before = Some(c);
    }
    found
}

/// Rows of at least three tildes, each on a line of its own, the other way to mark
/// code in Markdown. A row without a second one is only an ornament.
fn between_rows_of_tildes(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    let mut at = 0;
    for (line, line_break) in lines(text) {
        let row = line.trim_start();
        let after = row.trim_start_matches('~');
        let count = row.len() - after.len();
        match open {
            Some((start, least)) if count >= least && after.trim().is_empty() => {
                found.push(start..at + line.len());
                open = None;
            }
            // A language may stand after the first row.
            None if count >= 3 && !after.contains('~') => open = Some((at, count)),
            _ => {}
        }
        at += line.len() + line_break.len();
    }
    found
}

/// Pairs of equally many backticks, on one line. Three or more may hold several
/// lines, and without a second row of them they reach the end of the text.
fn between_backticks(text: &str) -> Vec<Range<usize>> {
    let mut rows: Vec<Range<usize>> = Vec::new();
    for (at, _) in text.match_indices('`') {
        match rows.last_mut() {
            Some(row) if row.end == at => row.end += 1,
            _ => rows.push(at..at + 1),
        }
    }
    let mut found = Vec::new();
    let mut at = 0;
    // Looked for again only on the next line, because one line can hold thousands.
    let mut line_end = 0;
    while let Some(open) = rows.get(at) {
        at += 1;
        let several_lines = open.len() >= 3;
        if line_end < open.end {
            let end = text[open.end..].find('\n');
            line_end = end.map_or(text.len(), |end| open.end + end);
        }
        let end = if several_lines { text.len() } else { line_end };
        let close = rows[at..]
            .iter()
            .take_while(|row| row.start < end)
            .position(|row| row.len() == open.len());
        if let Some(close) = close {
            at += close + 1;
            found.push(open.start..rows[at - 1].end);
        } else if several_lines {
            found.push(open.start..text.len());
            break;
        }
    }
    found
}

/// Whether a piece without spaces is more than words, punctuation and faces such as
/// :D. In doubt it says yes, because a word that stays is better than a path that
/// breaks.
fn looks_like_code(piece: &str) -> bool {
    if !piece.contains(char::is_alphabetic) {
        return false;
    }
    let is_letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut before = None;
    let mut two_before = None;
    let mut has_word = false;
    let mut rest = piece.chars();
    while let Some(c) = rest.next() {
        let mut ahead = rest.clone();
        let (after, two_after) = (ahead.next(), ahead.next());
        let starts = !is_word(before) && before != Some(c);
        let is_sign = match c {
            '{' | '}' => true,
            '\\' => is_word(after),
            // Not a time, such as @5pm.
            '@' => is_word(before) || !after.is_some_and(char::is_numeric),
            '=' => is_word(before) || is_word(two_after),
            '"' => after == Some(':'),
            '/' => is_letter(before) || is_letter(after),
            '_' => is_word(before) && is_word(after),
            // Not the dots of e.g. and U.S., which stand between single letters, and
            // not the one of Ph.D.
            '.' if is_letter(after) => {
                let is_longer = is_word(two_before) && !after.is_some_and(char::is_uppercase);
                starts || (is_word(before) && (is_longer || is_word(two_after)))
            }
            ':' if is_letter(after) => {
                !before.is_some_and(char::is_numeric) && (is_word(before) || is_word(two_after))
            }
            '#' | '$' | '%' => starts && is_letter(after),
            '-' if matches!(before, Some(':' | ';' | '=')) => is_word(two_after),
            // A flag stands at the start. After a word it is a dash without its spaces.
            '-' => starts && !has_word && (is_letter(after) || after == Some('-')),
            '<' => {
                is_letter(after)
                    || (matches!(after, Some('/' | '!' | '?'))
                        && !two_after.is_some_and(char::is_numeric))
            }
            '>' => before == Some('-') && is_letter(after),
            '(' => {
                let rest = rest.as_str();
                is_word(before) && !rest.starts_with("s)") && !rest.starts_with("es)")
            }
            '[' => is_word(before) && !starts_with_footnote(rest.as_str()),
            _ => false,
        };
        if is_sign {
            return true;
        }
        has_word |= is_word(Some(c));
        two_before = before;
        before = Some(c);
    }
    false
}

fn could_be_words(piece: &str) -> bool {
    COULD_BE_WORDS.is_match(piece) || !looks_like_code(&piece.replacen('/', ",", 1))
}

/// Whether this goes on like the number of a footnote, such as 12]. They start at 1,
/// while a program starts to count at 0.
fn starts_with_footnote(rest: &str) -> bool {
    let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = rest.len() - after.len();
    (1..=3).contains(&digits) && !rest.starts_with('0') && after.starts_with(']')
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    use super::super::a091_make_text_sarcastic::testing::*;
    use super::*;

    fn pirate(text: &str) -> String {
        match rewrite(text) {
            Ok(result) => result.text,
            Err(error) => error.title().unwrap_or_default().to_owned(),
        }
    }

    #[test]
    fn the_example_of_the_spec() {
        assert_eq!(
            pirate("Hello, my friend. Where is your mythical money?"),
            "Ahoy, me matey. Where be yer mythical doubloons?"
        );
    }

    #[test]
    fn the_examples_of_the_editor() {
        assert_eq!(
            pirate("The printer is broken again"),
            "The paper cannon be run aground again"
        );
        assert_eq!(
            pirate("Sorry for the late reply"),
            "Beggin' pardon fer the slow-tide hail back"
        );
        assert_eq!(pirate("Friday"), "Shore Leave Eve");
        assert_eq!(pirate("see you on monday"), "spy ye on Swabbin' Day");
    }

    #[test]
    fn whole_words_only() {
        for text in [
            "mythical",
            "this",
            "Hi5",
            "friend's",
            "today's",
            "off-code",
            "isn",
            "tea\u{301}",
            "te\u{301}a",
            "\u{6211}my\u{670b}",
            "my\u{200c}thing",
        ] {
            assert_eq!(
                rewrite(text),
                Err(PirateError::NothingToTranslate),
                "{text}"
            );
        }
        assert_eq!(
            pirate("(my) \"friend\"s? *hello* friends' _money_ friend(s)"),
            "(me) \"matey\"s? *ahoy* mateys' _doubloons_ matey(s)"
        );
        assert_eq!(pirate("hello--my friend...is"), "ahoy--me matey...be");
    }

    fn assert_pirate(pairs: &[(&str, &str)]) {
        for (text, expected) in pairs {
            let result = match rewrite(text) {
                Ok(result) => result.text,
                Err(error) => {
                    assert_eq!(error, PirateError::NothingElseToTranslate, "{text}");
                    (*text).to_owned()
                }
            };
            assert_eq!(result, *expected);
        }
    }

    #[test]
    fn the_longest_phrase_wins_in_one_pass() {
        assert_pirate(&[
            ("have a good weekend", "enjoy yer shore leave"),
            ("a good weekend", "a seaworthy shore leave"),
            ("hi all", "ahoy, all hands"),
            ("isn't it is", "be it not be"),
            ("Take a look at this.", "Train the spyglass on this."),
            ("an installed app", "a bolted-down contraption"),
            ("a written rule", "an inked rule"),
            (
                "Is that a yes or a maybe?",
                "Be that an aye or an if the wind allows?",
            ),
            (
                "Say a hello at my writing desk, a writing desk.",
                "Say an ahoy at me inkin' chart table, an inkin' chart table.",
            ),
            (
                "No problem at all. No worries at all!",
                "Calm water. Calm water!",
            ),
            ("Let's go home.", "Let's make fer home port."),
            (
                "Your email address is wrong.",
                "Yer harbor address be wrong.",
            ),
            ("See the attached file.", "See the tied-on file."),
            ("Did you delete it?", "Did ye heave it overboard?"),
            ("He left for good.", "He left fer good."),
            ("My late boss", "Me late captain"),
            ("The late boss", "The late captain"),
            ("It's been a long day.", "It has been a long day."),
            (
                "If the app has crashed",
                "If the contraption has run aground",
            ),
            // A phrase has one space between its words.
            ("thank  you", "thank  ye"),
            ("thank\nyou", "thank\nye"),
            ("thank, you", "thank, ye"),
        ]);
    }

    /// Each of these words has two meanings. Where the other one is possible, it stays.
    #[test]
    fn greetings_stand_at_the_start() {
        assert_pirate(&[
            (
                "Good morning, thanks for the coffee.",
                "Fair winds this mornin', me thanks fer the hot tar.",
            ),
            (
                "Hi Sam,\nthank you for this. Sorry!",
                "Ahoy Sam,\nye have me thanks fer this. Beggin' pardon!",
            ),
            ("Hello - welcome to us", "Ahoy - welcome aboard us"),
            ("Isn't that great?", "Be that not fully seaworthy?"),
            // Not here.
            (
                "We thank you for your patience.",
                "We thank ye fer yer patience.",
            ),
            (
                "Have a good evening and special thanks to Sam.",
                "Have a seaworthy evening and special thanks to Sam.",
            ),
            (
                "I feel sorry for the printer.",
                "I feel sorry fer the paper cannon.",
            ),
            ("It isn't that hard.", "It be not that hard."),
            ("You are welcome to join.", "Ye be welcome to join."),
            ("Is it okay to ask?", "Be it okay to ask?"),
            ("We\nthank you", "We\nthank ye"),
        ]);
    }

    #[test]
    fn some_words_need_the_end() {
        assert_pirate(&[
            ("We are late again.", "We be behind the tide again."),
            (
                "I'm in the office today, email me!",
                "I be aboard this tide, send me a bottle!",
            ),
            ("Can I email you?", "Can I send ye a bottle?"),
            ("It is on the right.", "It be to starboard."),
            (
                "The app has crashed 🙂",
                "The contraption has run aground 🙂",
            ),
            // With something behind them, they mean something else.
            (
                "He's broken the printer, and she has broken \"Notes\".",
                "He's broken the paper cannon, and she has broken \"Notes\".",
            ),
            ("Email me the file.", "Email me the scroll."),
            ("Email me  the file", "Email me  the scroll"),
            ("Email me\nthe file", "Email me\nthe scroll"),
            (
                "Email me and Sam the plan.",
                "Email me and Sam the headin'.",
            ),
            ("I'm leaving the company.", "I be leaving the fleet."),
            ("You are on the right track.", "Ye be on the right track."),
            ("in the office kitchen", "in the ship galley"),
            ("I attached the file.", "I attached the scroll."),
            ("Let's go over the plan.", "Let's go over the headin'."),
            // The next line may be what is broken or sent, also in a list.
            ("Email me\n- the file", "Email me\n- the scroll"),
            (
                "He has broken\n- the printer",
                "He has broken\n- the paper cannon",
            ),
            (
                "- Sam is late\n- Bob is late",
                "- Sam be late\n- Bob be behind the tide",
            ),
            // Not how within a few tides.
            (
                "How soon? As quickly as you can.",
                "How soon? As quickly as ye can.",
            ),
        ]);
        for degree in NOT_BEFORE_END {
            assert!(pirate(&format!("not {degree} busy, my")).ends_with(" busy, me"));
        }
        for next in CAN_FOLLOW {
            assert!(pirate(&format!("it broken {next}")).starts_with("it run aground "));
        }
    }

    #[test]
    fn a_machine_floats_and_a_person_works() {
        assert_pirate(&[
            (
                "It doesn't work. The wifi is not working!",
                "It won't float. The signal flag be adrift!",
            ),
            (
                "We tried, but it didn't work.",
                "We tried, but it did not float.",
            ),
            ("My mother doesn't work.", "Me mother doesn't toil."),
            ("Sam didn't work.", "Sam didn't toil."),
            (
                "The printer does not work.",
                "The paper cannon does not toil.",
            ),
            (
                "It doesn't work for us, and we are not working today.",
                "It doesn't toil fer us, and we be not toilin' this tide.",
            ),
        ]);
    }

    #[test]
    fn an_article_shows_a_thing() {
        for article in ARTICLES {
            assert!(pirate(&format!("Sam has {article} meeting")).ends_with(" parley"));
            assert!(pirate(&format!("It's {article} plan")).starts_with("It be "));
        }
        assert_pirate(&[
            (
                "The rent is due, so read your email.",
                "The moorin' fee be due, so read yer bottled letter.",
            ),
            // Also something to do.
            ("Did you email Sam?", "Did ye email Sam?"),
            (
                "We could rent a summer house.",
                "We could rent a summer house.",
            ),
            ("Rent a car.", "Rent a longboat."),
            ("I pay rent this week.", "I pay rent this week."),
            ("Pay plan A. Rent a car.", "Pay plan A. Rent a longboat."),
            (
                "Is the team meeting tomorrow?",
                "Be the crew meeting next tide?",
            ),
            ("I can't rule out an issue.", "I can't rule out a leak."),
            ("Learn to code in person.", "Learn to code in person."),
            (
                "The spam is back, so please don't spam.",
                "The driftwood be back, so kindly don't spam.",
            ),
            ("Is this meeting your needs?", "Be this meeting yer needs?"),
            (
                "The app updates itself and documents the bugs.",
                "The contraption updates itself and documents the barnacles.",
            ),
            (
                "The meeting you missed is in my report.",
                "The parley ye missed be in me logbook entry.",
            ),
        ]);
    }

    #[test]
    fn a_short_is_is_not_a_short_has() {
        assert_pirate(&[
            ("He\u{2019}s my boss.", "He be me captain."),
            (
                "There's a bug, and it is behind the door.",
                "There be a barnacle, and it be astern o' the hatch.",
            ),
            ("What's the plan?", "What be the headin'?"),
            ("Where's my money", "Where be me doubloons"),
            ("It's got a leak.", "It has got a leak."),
            // These could be short for has, or are.
            ("What's the boss done?", "What's the captain done?"),
            ("What's the boss\ndone?", "What's the captain\ndone?"),
            ("Where's my friend been?", "Where's me matey been?"),
            ("Who's he?", "Who's he?"),
            ("What's the", "What's the"),
            ("What's happened today?", "What's happened this tide?"),
            ("He's convinced her to stay.", "He's convinced her to stay."),
            (
                "She's considered your offer.",
                "She's considered yer offer.",
            ),
            ("She's read the email.", "She's read the bottled letter."),
            (
                "She's worried the meeting is late.",
                "She's worried the parley be behind the tide.",
            ),
            ("It's fixed.", "It's patched."),
            // The mess is not behind anything.
            ("I left behind a mess.", "I left behind a mess."),
        ]);
    }

    #[test]
    fn a_deed_needs_someone_to_do_it() {
        assert_pirate(&[
            (
                "Look at this. We need it, so hurry!",
                "Train the spyglass on this. We be needin' it, so hurry!",
            ),
            ("You'll need it.", "Ye'll be needin' it."),
            ("It needs paper.", "It be needin' parchment."),
            ("Did Sam and I stop?", "Did Sam and I belay?"),
            // Also things.
            ("Have a look at this.", "Have a look at this."),
            ("There is no hurry.", "There be no hurry."),
            ("The need for speed", "The need fer speed"),
            ("I know your needs.", "I know yer needs."),
            ("The download is slow.", "The download be becalmed."),
            (
                "Fix these\n- Download page\n- Stop button",
                "Patch these\n- Download page\n- Stop button",
            ),
        ]);
        for subject in SUBJECTS {
            assert!(pirate(&format!("If {subject} need tea")).ends_with(" be needin' pale tar"));
        }
    }

    /// Quit and let look the same in the past, but jump ship and send word do not.
    #[test]
    fn a_request_is_not_in_the_past() {
        assert_pirate(&[
            ("Quit!", "Jump ship!"),
            ("Hello. Quit if you can.", "Ahoy. Jump ship if ye can."),
            ("Should we quit?", "Should we jump ship?"),
            ("Did he quit?", "Did he jump ship?"),
            ("They'll quit today.", "They'll jump ship this tide."),
            (
                "Can you let me know by Friday?",
                "Can ye send word by Shore Leave Eve?",
            ),
            ("Please let me know.", "Kindly send word."),
            ("Please let me know\n\nSam", "Kindly send word\n\nSam"),
            ("I quit!", "I be jumpin' ship!"),
            // It may be in the past.
            ("My boss quit yesterday.", "Me captain quit last tide."),
            ("I quit yesterday.", "I quit last tide."),
            ("Can Sam quit?", "Can Sam quit?"),
            ("The app has quit.", "The contraption has quit."),
            ("He let me know.", "He let me know."),
            (
                "My boss, Sam, let me know.",
                "Me captain, Sam, let me know.",
            ),
            ("Please wait for me.", "Kindly lie at anchor fer me."),
            (
                "Hurry, we are late!",
                "Hoist more sail, we be behind the tide!",
            ),
            // None fits what is quit, what should be sent, or who should hurry.
            ("Quit your job.", "Quit yer job."),
            ("You should quit working.", "Ye should quit toilin'."),
            (
                "Please check it and let me know your thoughts.",
                "Kindly check it and let me know yer thoughts.",
            ),
            ("Let me know the day before.", "Let me know the day afore."),
            ("Don't hurry me.", "Don't hurry me."),
            (
                "Wait times are long today.",
                "Wait times be long this tide.",
            ),
        ]);
        for helper in HELPERS {
            for text in [format!("Sam {helper} quit"), format!("{helper} we quit")] {
                assert!(pirate(&text).ends_with(" jump ship"), "{text}");
            }
        }
    }

    #[test]
    fn short_sentences_leave_no_doubt() {
        assert_pirate(&[
            (
                "The server crashed again.",
                "The bilge pump ran aground again.",
            ),
            (
                "Hello. My files are missing!",
                "Ahoy. Me scrolls be off the chart!",
            ),
            // He may have crashed it, and it may be missing something.
            (
                "The boss crashed the car.",
                "The captain crashed the longboat.",
            ),
            ("Has the server crashed?", "Has the bilge pump crashed?"),
            ("Has it crashed?", "Has it crashed?"),
            (
                "The app has just crashed.",
                "The contraption has just crashed.",
            ),
            (
                "I know what the file is missing.",
                "I know what the scroll be missing.",
            ),
            ("What are we missing?", "What be we missing?"),
            (
                "Send me the files we are missing.",
                "Send me the scrolls we be missing.",
            ),
        ]);
    }

    #[test]
    fn some_phrases_need_a_sentence_of_their_own() {
        assert_pirate(&[
            ("Bye. Take care!", "Fair winds. Mind the rocks!"),
            ("You're welcome.\n\nSam", "No trouble at all, matey.\n\nSam"),
            ("Take care\n\nSam", "Mind the rocks\n\nSam"),
            ("Take care of it.", "Take care o' it."),
            ("Take care\nof it", "Take care\no' it"),
            ("You're welcome here.", "Ye be welcome here."),
        ]);
    }

    #[test]
    fn every_entry_gives_its_right_side() {
        let in_place = WORDS_IN_PLACE.iter().flat_map(|(_, pairs)| *pairs);
        let all: Vec<_> = WORDS.iter().chain(in_place).collect();
        assert_eq!(TABLE.len(), all.len(), "a left side appears twice");
        for (everyday, expected) in all {
            assert_eq!(pirate(everyday), *expected);
            assert_eq!(
                rewrite(everyday).unwrap().swapped,
                everyday.split(' ').count()
            );
            assert_eq!(*everyday, everyday.to_lowercase());
            assert_well_written(&[everyday, expected]);
        }
    }

    #[test]
    fn the_case_is_kept() {
        for (typed, expected) in [
            ("hello", "ahoy"),
            ("Hello", "Ahoy"),
            ("HELLO", "AHOY"),
            ("hELLO", "ahoy"),
            ("I am here", "I be here"),
            ("I AM HERE", "I BE HERE"),
            ("I'm", "I be"),
            ("I'M", "I BE"),
            ("Am I", "Be I"),
            ("I quit", "I be jumpin' ship"),
            ("Them", "'Em"),
            ("THEM", "'EM"),
            ("MY", "ME"),
            ("A plan", "A headin'"),
            ("A PLAN", "A HEADIN'"),
            ("MONDAY", "SWABBIN' DAY"),
        ] {
            assert_eq!(pirate(typed), expected);
        }
        // No single letter is on the list today.
        assert_eq!(in_the_case_of("I", "me matey"), "Me matey");
    }

    #[test]
    fn both_apostrophes_and_hyphens_match() {
        for mark in ["'", "\u{2019}"] {
            assert_eq!(pirate(&format!("It{mark}s my")), "It be me");
            assert_eq!(pirate(&format!("isn{mark}t it")), "be it not");
        }
        for hyphen in ["-", "\u{2010}", "\u{2011}"] {
            assert_eq!(pirate(&format!("Wi{hyphen}Fi")), "Signal flag");
        }
    }

    #[test]
    fn links_addresses_and_code_stay() {
        for text in [
            "https://example.com/my/friend?is=your#money",
            "my.friend@your.example",
            "my@friend",
            "`my friend is`",
            "``my `friend` is``",
            "```\nmy friend\nis\n```",
            "is.gd",
            "www.friend.example/my",
            "files/code",
            "/my/files",
            "~/code",
            "C:\\files\\my",
            "../code",
            ".code",
            "code.txt",
            "my_code",
            "code()",
            "code(my)",
            "files[0]",
            "--my-code",
            "--code",
            "[--code]",
            "-code",
            "#code",
            "$code",
            "%code%",
            "@friend",
            "{code}",
            "${code}",
            "my=code",
            "std::code",
            ":code:",
            "<code>",
            "</code>",
            "ptr->code",
            "{\"code\":1}",
            "\"code\":",
            "yes/no",
            "my/friend/is",
            "code(my file, `is`)",
            "$(my file)",
            "[](<https://x.example/my file>)",
            "[](my file.txt \"my friend\")",
            "[](https://x.example/my_(file)?is=(my))",
            "<a href=\"my file\">",
            "<a\n title='my > friend'\n>",
            "Code<File, String>",
            "{{ my file }}",
            "${my file}",
        ] {
            assert_eq!(pirate(text), "Nothing to translate", "{text}");
            let around = format!("Hello {text} hello");
            assert_eq!(pirate(&around), format!("Ahoy {text} ahoy"));
        }
        assert_eq!(
            pirate("[my friend](https://example.com/my) (https://example.com/is), my `is`"),
            "[me matey](https://example.com/my) (https://example.com/is), me `is`"
        );
        assert_eq!(
            pirate("Hello\n```\nmy `` friend ` is"),
            "Ahoy\n```\nmy `` friend ` is"
        );
        assert_eq!(
            pirate("a ` friend\nmy ` money"),
            "a ` matey\nme ` doubloons"
        );
        assert_eq!(
            pirate("my `my` my\nmy ``my`` my\n\n`my` my"),
            "me `my` me\nme ``my`` me\n\n`my` me"
        );
    }

    #[test]
    fn whole_lines_of_code_stay() {
        for text in [
            "brew install my-app && open file.txt",
            "ls -la; cat my file",
            "git commit -m \"my message\"",
            "$ install my app",
            "const file = open(path);",
            "my file == code",
            "file += my_code + 1",
            "FILE=\"my file\"",
            "SELECT * FROM people WHERE people.name = 'my'",
            "return files;",
            "throw new Error;",
            "import code;",
            "if (code) return;",
            "private String message;",
            "char *file;",
            "SELECT code FROM files;",
            "DROP TABLE files;",
            "print code * 2;",
            "cat file | sort;",
            "ls -la files;",
            "app::File file;",
            "cout << file << code;",
            "file = code;",
            "private Customer customer;",
            "private final Email email;",
            "const File file;",
            "private readonly File file;",
            "public static final File file = null;",
            "public static final int PRICE = 5;",
            "private string money;",
            "static unsigned int price;",
            "private List<File> files;",
            "protected File[] files;",
            "private Map<String, List<File>> files;",
            "private File? file;",
            "private file?: File;",
            "let message: string;",
            "return money + price;",
            "return friend ? money : cash;",
            "return (money + price) / hours;",
            "return money + price + cash >= budget;",
            "return file ?? code;",
            "return \"my file\" + file;",
            "export default file;",
            "import file from \"file\";",
            "import file from 'file'",
            "import {file} from \"file\";",
            "import type File from \"file\"",
            "import file, * as code from \"file\"",
            "from files import code",
            "from files import code, money",
            "from files import file as money",
            "from files import *",
            "files = $(shell ls)",
            "let file = code",
            "file = my_code",
            "file = app.code",
            "while code in files(path):",
            "code = open(files)\nfile = code\ndelete file;",
            "print(my file)",
            "if (code) { return file; }",
            "def save(file):\n    for code in files:\n        print(code)",
            "save(\n  my file,\n  my code\n)",
            "    my files\n    code = open(files)",
            "{\n  \"name\": \"my app\",\n  \"message\": \"hello friend\"\n}",
            "~~~\nmy friend is\n~~~",
            "~~~~ code\nmy\n~~~\n\nfriend\n ~~~~~ ",
        ] {
            assert_eq!(
                rewrite(text),
                Err(PirateError::NothingElseToTranslate),
                "{text}"
            );
            // The lines around it are still text.
            let around = format!("Hello friend\n{text}\nmy money\n\n  my friend");
            assert_eq!(
                pirate(&around),
                format!("Ahoy matey\n{text}\nme doubloons\n\n  me matey")
            );
        }
        assert_eq!(
            pirate("<a href=\"my file\">my file</a>"),
            "<a href=\"my file\">me scroll</a>"
        );
        assert_eq!(
            pirate("[docs](<https://x.example/my file>), my friend"),
            "[docs](<https://x.example/my file>), me matey"
        );
    }

    #[test]
    fn text_with_signs_of_code_is_still_text() {
        for (text, expected) in [
            ("Dear friend(s):", "Dear matey(s):"),
            (
                "1 hour = 60 minutes",
                "1 turn o' the glass = 60 grains o' sand",
            ),
            (
                "My friend said x = 5 is good. He is my boss.",
                "Me matey said x = 5 be seaworthy. He be me captain.",
            ),
            (
                "Run cd x && make, my friend. Hurry!",
                "Run cd x && make, me matey. Hoist more sail!",
            ),
            (
                "We need coffee (hot); tea; cake",
                "We be needin' hot tar (hot); pale tar; soft hardtack",
            ),
            (
                "- coffee;\n2. tea;\n  a) cake;\n  * bread;",
                "- hot tar;\n2. pale tar;\n  a) soft hardtack;\n  * hardtack;",
            ),
            (
                "code = open(files);\n  - my friend\nmy file",
                "code = open(files);\n  - me matey\nme scroll",
            ),
            // A poem and a letter.
            (
                "Roses are red,\nmy money is gone;\nmy boss is late,",
                "Roses be red,\nme doubloons be gone;\nme captain be behind the tide,",
            ),
            (
                "Hello, my friend. I need money;",
                "Ahoy, me matey. I be needin' doubloons;",
            ),
            (
                "Please buy coffee (hot), tea and bread;",
                "Kindly barter fer hot tar (hot), pale tar and hardtack;",
            ),
            (
                "My friend will call open(files)",
                "Me matey will hail open(files)",
            ),
            ("return my call, friend;", "return me hail, matey;"),
            (
                "return the car - my friend needs it;",
                "return the longboat - me matey needs it;",
            ),
            (
                "Return the money to my boss;",
                "Return the doubloons to me captain;",
            ),
            ("private message;", "private signal;"),
            ("final meeting today;", "final meeting this tide;"),
            ("let Sam know today;", "let Sam know this tide;"),
            ("Private Customer meeting;", "Private Passenger meeting;"),
            (
                "I import coffee from \"home\"",
                "I import hot tar from \"home\"",
            ),
            (
                "export the report from \"home\"",
                "export the logbook entry from \"home\"",
            ),
            (
                "from Monday import taxes rise",
                "from Swabbin' Day import harbor dues rise",
            ),
            ("return coffee & milk;", "return hot tar & milk;"),
            (
                "return the money - please;",
                "return the doubloons - kindly;",
            ),
            ("time = money and/or work", "time = doubloons and/or toil"),
            (
                "It is -10 outside; my friend is cold",
                "It be -10 outside; me matey be cold",
            ),
            ("Time = money", "Time = doubloons"),
            (
                "Good coffee = good meeting (my rule)",
                "Seaworthy hot tar = seaworthy meeting (me ship's order)",
            ),
            (
                "My salary = 5000 dollars\nmy friend",
                "Me share o' the haul = 5000 doubloons\nme matey",
            ),
            ("\"Hello\" : my friend", "\"Ahoy\" : me matey"),
            ("hello :-{ my friend", "ahoy :-{ me matey"),
            ("my <3 is > money", "me <3 be > doubloons"),
            ("hello -my-friend is", "ahoy -my-friend be"),
            ("a <b my\n\nfriend > is", "a <b me\n\nmatey > be"),
            // An ornament has no second row of tildes.
            ("Hello\n~~~~~\nmy friend", "Ahoy\n~~~~~\nme matey"),
            ("~~~ hello ~~~\n~~~ my ~~~", "~~~ ahoy ~~~\n~~~ me ~~~"),
            ("~~my~~ friend", "~~me~~ matey"),
        ] {
            assert_eq!(pirate(text), expected);
        }
    }

    #[test]
    fn plain_text_is_not_code() {
        for text in [
            "e.g.",
            "U.S.",
            "10:30pm",
            "friend(s)",
            "hello...friend",
            "...friend",
            "word--and",
            "Thanks!--my",
            "(3)--my",
            "Thanks!-my",
            "24/7",
            "$5",
            "100%",
            "#1",
            "Q&A",
            "(my)",
            "\"my\"",
            "C#",
            "my:",
            "-",
            "[my",
            "Ph.D.",
            "Bob.I",
            "@5pm",
            ":D",
            ":-P",
            "=D",
            "</3x",
            "\u{af}\\_(\u{30c4})_/\u{af}",
        ] {
            assert!(!looks_like_code(text), "{text}");
        }
        for text in ["boss(es)", "money[1]", "money[12][120]"] {
            assert!(!looks_like_code(text), "{text}");
        }
        assert_eq!(pirate("boss(es)"), "captain(es)");
        assert_eq!(pirate("money[1] is good"), "doubloons[1] be seaworthy");
    }

    #[test]
    fn what_may_be_words_stays_without_a_notice() {
        let certain = |text| links_and_code(text).iter().any(|found| found.certain);
        for text in [
            "yes/no w/ friend",
            "he/she/they",
            "(and/or/not).",
            "child(ren) are",
            // Three letters outside English, which take more than one byte each.
            "Lehrer(\u{f6}\u{f6}\u{f6})",
            "note[a]",
            "done.Please",
            "Hello:world",
            "\"friend\": is",
            "\"don\u{2019}t.Stop\"",
        ] {
            assert!(!certain(text), "{text}");
        }
        for text in [
            "/src/my/code",
            "src/code.rs",
            "me@example.com",
            "`code`",
            "code()",
            "code(file)",
            "files[0]",
            "std::code",
            ":code:",
            "code.txt",
            "app.my.Code",
            "my_code",
        ] {
            assert!(certain(text), "{text}");
        }
        assert_eq!(pirate("he/she/they is good"), "he/she/they be seaworthy");
    }

    #[test]
    fn nothing_to_translate() {
        for text in [
            "Zebra crossing",
            "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}",
            "42",
            "\u{1f600}",
        ] {
            assert_eq!(pirate(text), "Nothing to translate");
        }
        assert_eq!(rewrite(" \n"), Err(PirateError::Empty));
        // A word on the list that stayed is not called unknown.
        for text in [
            "friend/boss",
            "Zebra my.friend",
            "return files;",
            "Sam quit",
            "Sam let me know",
        ] {
            assert_eq!(rewrite(text), Err(PirateError::NothingElseToTranslate));
        }
        for text in ["he/she/they", "Zebra crossing"] {
            assert_eq!(rewrite(text), Err(PirateError::NothingToTranslate));
        }
        // Whoever does what a message says gets a translation. A word to try stands
        // alone, but one to add can stand in any place.
        let message = PirateError::NothingToTranslate.to_string();
        for word in ["hello", "money", "meeting"] {
            assert!(message.contains(word) && rewrite(word).is_ok(), "{word}");
        }
        let message = PirateError::NothingElseToTranslate.to_string();
        assert!(message.ends_with("Add a sentence with hello, money or friend."));
        for word in ["hello", "money", "friend"] {
            assert!(TABLE[word].0 == Place::Anywhere, "{word}");
        }
    }

    #[test]
    fn too_much_text_is_refused() {
        let text = "my money ".repeat(MAX_BYTES / 9) + " ";
        assert!(rewrite(&text).is_ok());
        assert_eq!(rewrite(&(text + "a")), Err(PirateError::TooLong));
    }

    #[test]
    fn whatever_is_not_on_the_list_stays() {
        let mut chance = seeded(93);
        let own = [
            "hello",
            "my",
            "Friend",
            "MONEY",
            "is",
            "isn't",
            "it",
            " ",
            "`",
            "```",
            "https://a.example/",
            "@",
            ".",
        ];
        for _ in 0..20_000 {
            let text = odd_text(&own, &mut chance);
            let spans = links_and_code(&text);
            assert!(
                spans
                    .windows(2)
                    .all(|two| two[0].range.end <= two[1].range.start),
                "{text:?}"
            );
            let Ok(result) = rewrite(&text) else {
                continue;
            };
            assert!(result.swapped > 0);
            for span in spans {
                assert!(result.text.contains(&text[span.range]), "{text:?}");
            }
            let breaks = |text: &str| text.matches(['\n', '\r', '\t']).count();
            assert_eq!(breaks(&result.text), breaks(&text));
        }
    }

    #[test]
    fn long_and_hostile_text_is_fast() {
        for piece in [
            "<a ",
            "<a=\"",
            "<a='<b=\"",
            "a:<B",
            "](",
            "](a(",
            "](<",
            "a(",
            "a(b)",
            ")",
            "{{a",
            "a = ",
            "a.B ",
            "a; -b ",
            "\"a",
            "a &&\n  ",
            "~~~\n",
            "a/",
            "`",
            "`a ",
            "`a` ``b\n",
            "``` ` `` ",
            "my ",
            "a.",
            "://",
            "@a",
            "hello-",
            "'a",
            "(",
            "to whom it may ",
            "did they quit ",
            "return a + ",
            "private A<B, ",
            "import a from \"",
        ] {
            let text = piece.repeat(300_000 / piece.len());
            let _ = rewrite(&text);
        }
        // Many pairs inside each other, and many calls after a wide margin. These take
        // about a second, but would take much longer than the limit if every pair or
        // every call were read from its beginning to its end.
        for text in [
            "a(".repeat(330_000) + &")".repeat(330_000),
            " ".repeat(500_000) + &"a(code) ".repeat(60_000),
        ] {
            let start = Instant::now();
            let _ = rewrite(&text);
            assert!(start.elapsed() < Duration::from_secs(12));
        }
    }

    #[test]
    fn the_lines_fit_the_result() {
        let line = |text: &str| -> HashSet<String> {
            let result = rewrite(text).unwrap();
            (0..200)
                .filter_map(|seed| {
                    result
                        .remarks(&mut Shown::default(), &mut seeded(seed))
                        .line
                })
                .collect()
        };
        assert_eq!(line("Hello friend"), HashSet::from([EVERY_WORD.to_owned()]));
        // One word alone has no second one, and none that stayed.
        let one = line("Hello");
        assert!(
            one.contains(PARROT) && one.len() == LINES.len() + 1,
            "{one:?}"
        );
        assert!(line("Hello Bob").is_superset(&HashSet::from([GULL, STOWAWAY].map(str::to_owned))));
        assert!(line("Hello Bob").contains(SWAPPED_ONE));
        assert!(line("thank you Bob").contains("2 words went to sea. The rest stayed ashore."));
        assert!(!line("thank you Bob").contains(EVERY_WORD));
        for (word, expected) in [
            ("money", 0),
            ("printer", 1),
            ("server", 2),
            ("spreadsheet", 3),
            ("bread", 4),
        ] {
            assert_eq!(
                line(&format!("Bob: {word}")),
                HashSet::from([ABOUT_WORDS[expected].1.to_owned()]),
                "{word}"
            );
        }
        for text in ["Bob: meeting", "The meetings, Bob"] {
            assert_eq!(line(text), HashSet::from([PARLEY.to_owned()]), "{text}");
        }
        assert!(!line("I talked to Bob").contains(PARLEY));
        assert!(line("Bob, my chair, my table, fridge").contains(BARRELS));
        assert!(!line("Bob, thanks a lot, my chair, my table").contains(BARRELS));
        assert!(line("Bob don't can't won't shan't hello").contains(APOSTROPHES));
        let notices = |text| {
            rewrite(text)
                .unwrap()
                .remarks(&mut Shown::default(), &mut no_chance)
                .notices
        };
        assert_eq!(notices("Hello `is`"), [KEPT_DRY]);
        for text in [
            "Hello yes/no",
            "he/she/they is",
            "child(ren) are here",
            "hello.Please is",
        ] {
            assert_eq!(notices(text), [""; 0], "{text}");
        }
    }

    #[test]
    fn lines_do_not_repeat() {
        let result = rewrite("Hello Bob").unwrap();
        let mut shown = Shown::default();
        let mut chance = seeded(5);
        assert_all_come_once(LINES.len() + 1, || {
            result.remarks(&mut shown, &mut chance).line.unwrap()
        });
    }

    #[test]
    fn everything_is_well_written() {
        assert_eq!(*LONGEST, 5);
        assert_well_written(&LINES);
        assert_well_written(&ABOUT_WORDS.map(|(_, line)| line));
        assert_well_written(&[
            HINT,
            COPIED,
            SWAPPED,
            SWAPPED_ONE,
            EVERY_WORD,
            PARLEY,
            BARRELS,
            PARROT,
            GULL,
            STOWAWAY,
            APOSTROPHES,
            KEPT_DRY,
        ]);
        for error in [
            PirateError::Empty,
            PirateError::TooLong,
            PirateError::NothingToTranslate,
            PirateError::NothingElseToTranslate,
        ] {
            assert_well_written(&[&error.to_string()]);
            assert_well_written(error.title().as_slice());
        }
    }
}
