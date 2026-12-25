//! Action 96: Ask the rubber duck.

use std::fmt;

use thiserror::Error;

use super::a091_make_text_sarcastic::{Chance, Shown, draw, is_apostrophe, that_fit};

pub const HINT: &str = "Tell the duck, or press Enter to skip";
pub const NEXT_QUESTION: &str = "Next question";
pub const SOLVED_IT: &str = "Solved it";
pub const BELOW_THE_INPUT: &str = "Press Enter to answer. Esc ends the chat and clears it.";
/// At the top of a new chat.
pub const PRIVACY: [&str; 2] = [
    "Answers stay in memory and are never saved.",
    "Text you copy yourself still goes to clipboard history.",
];
/// Stands above the last question when the chat is opened again.
pub const WHERE_YOU_LEFT_OFF: &str = "Where you left off";
/// What a screen reader says for the drawing.
pub const LISTENING: &str = "A rubber duck, listening";
pub const TAKING_THE_CREDIT: &str = "A rubber duck, taking the credit";
/// The message when it is solved.
pub const SOLVED: &str = "Solved. The duck takes the credit.";

/// The editor's line about a duck that faces you is left out, because the drawing
/// shows the duck from the side.
const OPENINGS: [&str; 6] = [
    "The duck is listening. It has no other setting.",
    "The duck knows nothing about your code. Start there.",
    "One rubber duck. Small, hollow, qualified.",
    "The duck has been told only that something is wrong.",
    "State the problem. The duck has no other appointments.",
    "Begin anywhere. The duck will wait.",
];

/// One of these comes first.
const FIRST_QUESTIONS: [&str; 8] = [
    "What should have happened, in one sentence a duck could follow?",
    "What went wrong, without using the word \"somehow\"?",
    "What does the error say, word for word, including the dull part?",
    "When did it last work, and how do you know?",
    "What changed just before it broke, including the change that does not count?",
    "Can you make it happen again on purpose?",
    "What are the exact steps, for a duck starting from nothing?",
    "Does it fail every time, or only when shown to somebody?",
];
const QUESTIONS: [&str; 65] = [
    "What is the first thing that goes wrong, not the loudest?",
    "What works correctly, right up to the point where it does not?",
    "Is it wrong, or is it only late?",
    "Did it fail, or did it succeed at something else?",
    "Is the wrong thing running, or the right thing in the wrong order?",
    "Is this still the problem you started with?",
    "Is the file you are editing the file that runs?",
    "Is the file saved? The duck asks everyone.",
    "Is this the branch you think it is?",
    "Which line have you ruled out by reputation?",
    "Which function are you trusting by name alone?",
    "What does the line above the clever line do?",
    "If you took out the suspicious line, what would get worse?",
    "Does the comment describe the code, or an earlier tenant?",
    "If you read the code aloud, where do you slow down?",
    "When you say \"it\", which part is that?",
    "Where does the wrong value first appear? Go upstream. It is usually worth the swim.",
    "What is the value at that point? Not what it should be. What it is.",
    "Is there text in here dressed as a number?",
    "Is there a space at the end of a name? The duck has seen spaces.",
    "Does the count start at zero or at one, and do both sides agree?",
    "What does it do when the list is empty?",
    "What does the loop do on its last turn?",
    "What does it return when it has nothing to return?",
    "What happens if you run it twice?",
    "What happens on the last day of the month?",
    "Which time zone does this code believe it is in?",
    "Does the order matter, and what promises the order?",
    "Could two things be happening at once, each waiting politely for the other?",
    "Is the cache telling you about yesterday?",
    "Where does the caught error go? Does anyone visit it?",
    "When this fails, who is told?",
    "Is the log quiet because all is well, or because it is off?",
    "Is the log you are reading from today?",
    "Does the request leave? Does the answer arrive? Does anyone read it?",
    "Is this a permission problem wearing a different coat?",
    "Is the disk full? It is rarely the disk, which is why nobody looks.",
    "Is the setting where you think it is, or where it used to be?",
    "Which default is in use because nobody chose?",
    "Which version is installed, and which version are you reading about?",
    "Is the database you are looking at the one it writes to?",
    "Does it fail on another computer, or is this one special?",
    "Is there a second copy of this somewhere? There is often a second copy.",
    "What was renamed recently, and who was not told?",
    "What is still running from this morning?",
    "Which thing needs a restart? Did that one get it, or the one next to it?",
    "What is the smallest piece that still fails?",
    "Half of this code is innocent. Which half?",
    "Is the fix from an hour ago still in there?",
    "What did the previous fix fix?",
    "What have you ruled out, and what did you see that ruled it out?",
    "Which part do you believe is fine, and who told you?",
    "Which facts came from the code, and which came from a meeting?",
    "What are you assuming that nobody wrote down?",
    "Have you measured the slow part, or only accused it?",
    "Does the test fail for the reason it claims?",
    "Are you mending the cause, or the place where it shows?",
    "What would you see if your best guess were wrong?",
    "Which guess could you test in one minute?",
    "What is the most boring explanation still standing?",
    "What would you check first if this were not your code?",
    "How long could this have been broken without anyone noticing?",
    "Which file would you rather not open?",
    "Which question are you hoping the duck will not ask?",
    "Would you explain it once more, as if to a duck?",
];

const REPLIES: [&str; 14] = [
    "Noted. The notes are not kept.",
    "Go on. The duck is holding still, to help.",
    "The duck accepts this for now.",
    "The duck nods. It is weighted that way.",
    "The duck squeaks once. This is not a ruling.",
    "Interesting. The duck says that about everything.",
    "The duck had not thought of that, or of anything.",
    "The duck suspects you are close. It suspects this often.",
    "The duck agrees with part of that. It will not say which part.",
    "That rules something out. The duck will let you say what.",
    "That is more than the documentation says.",
    "The duck has no view on that, but wanted it said aloud.",
    "The duck has turned slightly. It may be the draft.",
    "The duck looks straight ahead, which is its method.",
];
/// For a word in the answer, at most once in a chat.
const WORDS: [(&str, &str); 4] = [
    (
        "just",
        "The duck stopped at the word \"just\". Things tend to live under it.",
    ),
    (
        "never",
        "The duck has heard \"never\" before and leaves some room after it.",
    ),
    (
        "obviously",
        "The duck would like to see the obvious part again.",
    ),
    (
        "should",
        "The duck noticed the word \"should\" and is looking at it.",
    ),
];
const NOTHING_SAID: [&str; 6] = [
    "Left blank. That is also information.",
    "No answer. The duck respects a quiet room.",
    "Skipped. The duck saw nothing.",
    "Not every question fits. Here is another.",
    "The duck can work with silence. It has had practice.",
    "No answer. The duck had no follow-up prepared either.",
];
const ALL_ASKED: &str = "The questions have run out. The duck has not.";
const ALL_ASKED_AND_SHUFFLED: [&str; 2] = [
    "The duck has asked everything it knows. It will now ask it in another order.",
    "The list is finished and the fault is not. Once more, shuffled.",
];
const TWENTY_MORE: [&str; 2] = [
    "That is {n} answers. The duck has learned nothing, which is its role.",
    "{n} answers so far. The duck has not moved, and neither has its confidence.",
];
const BACK_AGAIN: [&str; 2] = [
    "The duck kept your place. It did not touch anything.",
    "You are back. The duck did not work on it without you.",
];

const CREDIT: [&str; 11] = [
    "Credit: the duck. Labor: other.",
    "Please update the records to show a duck.",
    "The fix is yours to keep. The duck keeps the certificate.",
    "Your work is listed under \"other contributions\".",
    "The duck considers its method proven.",
    "The duck had a feeling about this one. It has one feeling.",
    "Being nearby was decisive, according to the duck.",
    "The duck will take questions about its success, but not answer them.",
    "The duck asks that no statue be put up. A small one is fine.",
    "The duck will now look modest for a while.",
    "The duck now signs as Senior Duck.",
];
const QUESTIONS_ASKED: &str = "The duck asked {n} questions and answered none.";
const SECOND_QUESTION: &str = "The duck suspected this from the second question.";
const CLEARED: &str = "The answers have been cleared. The credit has not.";
const NO_ANSWERS: [&str; 3] = [
    "No answers were needed. The duck calls this presence.",
    "The duck asked. That was enough, in its view.",
    "Solved in silence. The duck has filed this under teamwork.",
];
const MANY_ANSWERS: &str = "It took {n} answers. None of them were from the duck.";
const RARE: [&str; 2] = [
    "Another duck has claimed this one. The matter is being settled in private.",
    "The duck has asked for a larger desk.",
];
/// When the chat ends unsolved.
const ENDED: [&str; 3] = [
    "Chat cleared. The duck takes no credit at this stage.",
    "Chat cleared. The problem is where you left it.",
    "The duck has closed the file. It was empty, as promised.",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DuckError {
    #[error("The questions could not be shuffled, so the duck asks them in the usual order.")]
    NotShuffled,
    #[error("The duck could not be drawn. The questions still work without it.")]
    NotDrawn,
}

/// What the person told the duck. It must not end up in a log or a crash report,
/// so its debug form does not show it.
#[derive(Clone, PartialEq, Eq)]
pub struct Answer(String);

impl Answer {
    /// For the view and nothing else.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Answer(hidden)")
    }
}

/// One question that was answered or skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub question: &'static str,
    /// `None` if it was skipped.
    pub answer: Option<Answer>,
    /// What the duck said to it, if anything.
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    /// The line at the top.
    pub opening: &'static str,
    /// Everything so far, the oldest first.
    pub turns: Vec<Turn>,
    /// The one that waits for an answer.
    pub question: &'static str,
    /// Show it once near the top, if there is one.
    pub problem: Option<DuckError>,
    /// The questions to come, the next one last.
    to_come: Vec<&'static str>,
    answers: usize,
    noticed_a_word: bool,
}

/// The duck, for as long as Sneck runs. It is never saved, and only the view of
/// this action may read the chat. Hiding the launcher does nothing to it. That is
/// how the answers are still there when the person comes back from their code.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RubberDuck {
    chat: Option<Chat>,
    openings: Shown,
    replies: Shown,
    nothing_said: Shown,
    twenty_more: Shown,
    all_asked: Shown,
    back_again: Shown,
    credit: Shown,
    ended: Shown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solved {
    /// Always [`SOLVED`].
    pub message: &'static str,
    /// The smaller line under it.
    pub line: Option<String>,
}

impl RubberDuck {
    pub fn chat(&self) -> Option<&Chat> {
        self.chat.as_ref()
    }

    /// Opens the view. Starts a chat, or goes on with the one that is there. Then
    /// it gives a line that says so.
    pub fn open(&mut self, chance: &mut Chance<'_>) -> Option<&'static str> {
        if self.chat.is_some() {
            return self.back_again.next_of(&BACK_AGAIN, chance);
        }
        let mut to_come = FIRST_QUESTIONS.to_vec();
        let mut shuffled = shuffle(&mut to_come, chance);
        let question = to_come.remove(0);
        to_come.splice(0..0, QUESTIONS);
        shuffled &= shuffle(&mut to_come, chance);
        to_come.reverse();
        self.chat = Some(Chat {
            opening: self
                .openings
                .next_of(&OPENINGS, chance)
                .unwrap_or(OPENINGS[0]),
            turns: Vec::new(),
            question,
            problem: (!shuffled).then_some(DuckError::NotShuffled),
            to_come,
            answers: 0,
            noticed_a_word: false,
        });
        None
    }

    /// Takes the answer to the question and moves on to the next one. An empty
    /// answer skips the question.
    pub fn answer(&mut self, text: &str, chance: &mut Chance<'_>) {
        if self.chat.is_none() {
            self.open(chance);
        }
        let Some(chat) = &mut self.chat else {
            return;
        };
        let answer = (!text.trim().is_empty()).then(|| Answer(text.to_owned()));
        chat.answers += usize::from(answer.is_some());

        let word = said(text).filter(|_| !chat.noticed_a_word);
        let reply = if chat.to_come.is_empty() {
            let shuffled = chat.start_again(chance);
            let mut lines = vec![ALL_ASKED];
            if shuffled {
                lines.extend(ALL_ASKED_AND_SHUFFLED);
            }
            self.all_asked.next_of(&lines, chance)
        } else if answer.is_none() {
            self.nothing_said.next_of(&NOTHING_SAID, chance)
        } else if chat.answers.is_multiple_of(20) {
            self.twenty_more.next_of(&TWENTY_MORE, chance)
        } else if word.is_some() {
            chat.noticed_a_word = true;
            word
        } else if draw(3, chance) == Some(0) {
            self.replies.next_of(&REPLIES, chance)
        } else {
            None
        };
        let next = chat.to_come.pop().unwrap_or(chat.question);
        chat.turns.push(Turn {
            question: std::mem::replace(&mut chat.question, next),
            answer,
            reply: reply.map(|line| line.replace("{n}", &chat.answers.to_string())),
        });
    }

    /// Ends the chat with a success and clears it.
    pub fn solved(&mut self, chance: &mut Chance<'_>) -> Solved {
        let (asked, answers) = self
            .chat
            .take()
            .map_or((0, 0), |chat| (chat.turns.len() + 1, chat.answers));
        let mut fitting = that_fit(&[(answers >= 20, MANY_ANSWERS)]);
        if answers == 0 {
            fitting.extend(NO_ANSWERS);
        }
        let mut lines = CREDIT.to_vec();
        lines.extend(that_fit(&[
            (answers > 0, CLEARED),
            (asked > 1, QUESTIONS_ASKED),
            (asked > 1, SECOND_QUESTION),
        ]));
        let line = self.credit.next(&fitting, &RARE, &lines, chance);
        let count = if line == Some(MANY_ANSWERS) {
            answers
        } else {
            asked
        };
        Solved {
            message: SOLVED,
            line: line.map(|line| line.replace("{n}", &count.to_string())),
        }
    }

    /// Ends the chat with Esc and clears it. The line is for the launcher.
    pub fn leave(&mut self, chance: &mut Chance<'_>) -> Option<&'static str> {
        self.chat.take()?;
        self.ended.next_of(&ENDED, chance)
    }
}

impl Chat {
    /// All questions once more, in a new order that does not begin with the one
    /// that was just asked. Says whether they could be shuffled.
    fn start_again(&mut self, chance: &mut Chance<'_>) -> bool {
        self.to_come = FIRST_QUESTIONS.into_iter().chain(QUESTIONS).collect();
        let shuffled = shuffle(&mut self.to_come, chance);
        self.to_come.reverse();
        if self.to_come.last() == Some(&self.question) {
            self.to_come.rotate_right(1);
        }
        if !shuffled {
            self.problem = Some(DuckError::NotShuffled);
        }
        shuffled
    }
}

/// Puts the questions in a random order, all orders equally likely. Without random
/// numbers it leaves them as they are and says so.
fn shuffle(questions: &mut [&'static str], chance: &mut Chance<'_>) -> bool {
    let picks: Option<Vec<usize>> = (1..questions.len())
        .map(|at| draw(at + 1, chance))
        .collect();
    let Some(picks) = picks else {
        return false;
    };
    for (at, pick) in (1..).zip(picks) {
        questions.swap(at, pick);
    }
    true
}

/// The reply to the first word of the answer that the duck has something to say to.
fn said(answer: &str) -> Option<&'static str> {
    answer
        .split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .find_map(|word| {
            let found = WORDS
                .iter()
                .find(|(known, _)| word.eq_ignore_ascii_case(known));
            found.map(|(_, reply)| *reply)
        })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::a091_make_text_sarcastic::testing::*;
    use super::*;

    fn opened(chance: &mut Chance<'_>) -> RubberDuck {
        let mut duck = RubberDuck::default();
        assert_eq!(duck.open(chance), None);
        duck
    }

    fn question(duck: &RubberDuck) -> &'static str {
        duck.chat().unwrap().question
    }

    #[test]
    fn the_example_of_the_spec() {
        let mut chance = seeded(96);
        let mut duck = opened(&mut chance);
        for answer in ["zebra-7431", "it is zebra-7431", "zebra-7431, again"] {
            duck.answer(answer, &mut chance);
        }
        let before = duck.chat().cloned();
        let line = duck.open(&mut chance).unwrap();
        assert!(BACK_AGAIN.contains(&line));
        assert_eq!(duck.chat().cloned(), before);
        let answers: Vec<_> = duck
            .chat()
            .unwrap()
            .turns
            .iter()
            .map(|turn| turn.answer.as_ref().unwrap().as_str())
            .collect();
        assert_eq!(
            answers,
            ["zebra-7431", "it is zebra-7431", "zebra-7431, again"]
        );
        // Nothing that prints the state can leak an answer.
        let printed = format!("{duck:?} {duck:#?}");
        assert!(printed.contains("Answer(hidden)") && !printed.contains("zebra"));

        assert_eq!(
            duck.solved(&mut chance).message,
            "Solved. The duck takes the credit."
        );
        assert_eq!(duck.chat(), None);
        assert_eq!(duck.open(&mut chance), None);
        assert!(duck.chat().unwrap().turns.is_empty());
    }

    #[test]
    fn every_question_comes_once_before_any_comes_again() {
        let count = FIRST_QUESTIONS.len() + QUESTIONS.len();
        assert_eq!(count, 73);
        let all: HashSet<_> = FIRST_QUESTIONS.iter().chain(&QUESTIONS).collect();
        assert_eq!(all.len(), count);
        let mut first = HashSet::new();
        for seed in 0..200 {
            let mut chance = seeded(seed);
            let mut duck = opened(&mut chance);
            assert!(FIRST_QUESTIONS.contains(&question(&duck)));
            first.insert(question(&duck));
            let mut rounds = Vec::new();
            for _ in 0..3 {
                let mut round = Vec::new();
                for _ in 0..count {
                    round.push(question(&duck));
                    duck.answer("", &mut chance);
                }
                assert_eq!(round.iter().collect::<HashSet<_>>().len(), count);
                let reply = duck
                    .chat()
                    .unwrap()
                    .turns
                    .last()
                    .unwrap()
                    .reply
                    .clone()
                    .unwrap();
                assert!(reply == ALL_ASKED || ALL_ASKED_AND_SHUFFLED.contains(&reply.as_str()));
                assert_ne!(round.last(), Some(&question(&duck)));
                rounds.push(round);
            }
            assert_ne!(rounds[0], rounds[1]);
            assert_ne!(rounds[1], rounds[2]);
            assert_eq!(duck.chat().unwrap().problem, None);
        }
        assert_eq!(first.len(), FIRST_QUESTIONS.len());
    }

    #[test]
    fn it_works_without_random_numbers() {
        let mut duck = opened(&mut no_chance);
        assert_eq!(duck.chat().unwrap().problem, Some(DuckError::NotShuffled));
        let mut asked = Vec::new();
        for _ in 0..73 {
            asked.push(question(&duck));
            duck.answer("yes", &mut no_chance);
        }
        assert_eq!(asked[0], FIRST_QUESTIONS[0]);
        assert_eq!(asked[1..66], QUESTIONS);
        assert_eq!(asked[66..], FIRST_QUESTIONS[1..]);
        // It does not claim a new order that it does not have.
        assert_eq!(
            duck.chat().unwrap().turns[72].reply.as_deref(),
            Some(ALL_ASKED)
        );
        assert_eq!(question(&duck), FIRST_QUESTIONS[0]);

        // They run out in the middle of a shuffle.
        for left in 0..80 {
            let mut some = left;
            let mut duck = opened(&mut |_| {
                some -= 1;
                (some >= 0).then_some(0)
            });
            let questions: HashSet<_> = (0..73)
                .map(|_| {
                    let question = question(&duck);
                    duck.answer("", &mut no_chance);
                    question
                })
                .collect();
            assert_eq!(questions.len(), 73);
            assert_eq!(duck.chat().unwrap().problem, Some(DuckError::NotShuffled));
        }
    }

    #[test]
    fn a_new_round_does_not_begin_with_the_last_question() {
        // Zero every time turns the order by one, so any question can be the last.
        for last in FIRST_QUESTIONS.iter().chain(&QUESTIONS) {
            for chance in [&mut (|_| Some(0_u32)) as &mut Chance<'_>, &mut no_chance] {
                let mut duck = opened(chance);
                let chat = duck.chat.as_mut().unwrap();
                (chat.question, chat.to_come) = (last, Vec::new());
                duck.answer("", chance);
                assert_ne!(question(&duck), *last);
                assert_eq!(duck.chat().unwrap().to_come.len(), 72);
            }
        }
    }

    #[test]
    fn an_empty_answer_moves_on() {
        let mut chance = seeded(5);
        let mut duck = opened(&mut chance);
        let before = question(&duck);
        for text in ["", " ", "\n\t"] {
            duck.answer(text, &mut chance);
            let turn = duck.chat().unwrap().turns.last().unwrap();
            assert_eq!(turn.answer, None);
            assert!(NOTHING_SAID.contains(&turn.reply.as_deref().unwrap()));
        }
        assert_eq!(duck.chat().unwrap().turns[0].question, before);
        let line = duck.solved(&mut chance).line.unwrap();
        assert!(NO_ANSWERS.contains(&line.as_str()));
    }

    #[test]
    fn replies() {
        let mut chance = seeded(6);
        let mut replies = 0;
        for _ in 0..300 {
            let mut duck = opened(&mut chance);
            for _ in 0..10 {
                duck.answer("The answer {n}", &mut chance);
            }
            let turns = &duck.chat().unwrap().turns;
            replies += turns.iter().filter(|turn| turn.reply.is_some()).count();
        }
        assert!((850..1_150).contains(&replies), "{replies}");

        let mut duck = opened(&mut chance);
        for number in 1..=60 {
            duck.answer("yes", &mut chance);
            let reply = duck
                .chat()
                .unwrap()
                .turns
                .last()
                .unwrap()
                .reply
                .clone()
                .unwrap_or_default();
            assert_eq!(
                reply.contains(&format!("{number} answers")),
                number % 20 == 0
            );
        }
        assert_eq!(
            duck.solved(&mut chance).line.unwrap(),
            "It took 60 answers. None of them were from the duck."
        );
    }

    #[test]
    fn some_words_get_a_reply_once() {
        for (word, reply) in WORDS {
            for text in [
                word.to_owned(),
                format!("It {} works.", word.to_uppercase()),
                format!("({word})"),
            ] {
                assert_eq!(said(&text), Some(reply), "{text}");
            }
            assert_eq!(said(&format!("x{word}")), None);
        }
        for text in [
            "shouldn't",
            "shouldn\u{2019}t",
            "justice",
            "nevertheless",
            "obvious",
        ] {
            assert_eq!(said(text), None);
        }
        let mut chance = seeded(7);
        let mut duck = opened(&mut chance);
        for _ in 0..19 {
            duck.answer("It should never just break, obviously", &mut chance);
        }
        let turns = &duck.chat().unwrap().turns;
        assert_eq!(turns[0].reply.as_deref(), Some(WORDS[3].1));
        let replies = turns.iter().filter_map(|turn| turn.reply.as_deref());
        let about_words = replies.filter(|reply| WORDS.iter().any(|(_, known)| known == reply));
        assert_eq!(about_words.count(), 1);
    }

    #[test]
    fn the_line_under_the_solution_fits() {
        let lines = |answers: usize, skipped: usize| -> HashSet<String> {
            (0..600)
                .filter_map(|seed| {
                    let mut chance = seeded(seed);
                    let mut duck = opened(&mut chance);
                    for number in 0..answers + skipped {
                        duck.answer(if number < answers { "yes" } else { "" }, &mut chance);
                    }
                    let solved = duck.solved(&mut chance);
                    assert_eq!((solved.message, duck.chat()), (SOLVED, None));
                    solved.line
                })
                .collect()
        };
        let one = lines(1, 1);
        assert!(one.contains("The duck asked 3 questions and answered none."));
        assert!(one.contains(SECOND_QUESTION) && one.contains(CLEARED));
        assert_eq!(one.len(), CREDIT.len() + 3 + RARE.len());
        assert_eq!(lines(0, 30), NO_ANSWERS.map(str::to_owned).into());
        assert!(!lines(19, 0).iter().any(|line| line.contains("It took")));
        assert_eq!(
            lines(20, 1),
            HashSet::from(["It took 20 answers. None of them were from the duck.".to_owned()])
        );
        // Later chats of the same kind get other lines, each of them true.
        for (answers, first, others) in [(0, NO_ANSWERS.len(), 2), (25, 1, 3)] {
            let mut chance = seeded(96);
            let mut duck = RubberDuck::default();
            let mut seen = Vec::new();
            assert_all_come_once(first + CREDIT.len() + others, || {
                for number in 0..25 {
                    duck.answer(if number < answers { "yes" } else { "" }, &mut chance);
                }
                seen.push(duck.solved(&mut chance).line.unwrap());
                seen[seen.len() - 1].clone()
            });
            assert_eq!(seen.contains(&CLEARED.to_owned()), answers > 0);
            assert!(seen.contains(&"The duck asked 26 questions and answered none.".to_owned()));
        }
        // Nobody hears that answers were cleared if there were none.
        let mut chance = seeded(97);
        let mut duck = RubberDuck::default();
        for _ in 0..300 {
            assert_ne!(duck.solved(&mut chance).line.as_deref(), Some(CLEARED));
        }
        // Without a chat there is still an answer.
        assert_eq!(RubberDuck::default().solved(&mut no_chance).message, SOLVED);
    }

    #[test]
    fn esc_clears_the_chat() {
        let mut chance = seeded(8);
        let mut duck = opened(&mut chance);
        duck.answer("zebra-7431", &mut chance);
        assert!(ENDED.contains(&duck.leave(&mut chance).unwrap()));
        assert_eq!(duck.chat(), None);
        assert_eq!(duck.leave(&mut chance), None);
        duck.answer("no chat was open", &mut chance);
        assert_eq!(duck.chat().unwrap().turns.len(), 1);
    }

    #[test]
    fn odd_answers_are_kept_as_they_are() {
        let mut chance = seeded(9);
        let mut duck = opened(&mut chance);
        for _ in 0..5_000 {
            let text = odd_text(&["just", "should", " "], &mut chance);
            duck.answer(&text, &mut chance);
            let turn = duck.chat().unwrap().turns.last().unwrap();
            let kept = turn.answer.as_ref().map(Answer::as_str);
            assert_eq!(kept, (!text.trim().is_empty()).then_some(text.as_str()));
        }
    }

    #[test]
    fn everything_is_well_written() {
        for list in [
            &OPENINGS[..],
            &PRIVACY,
            &FIRST_QUESTIONS,
            &QUESTIONS,
            &REPLIES,
            &NOTHING_SAID,
            &ALL_ASKED_AND_SHUFFLED,
            &TWENTY_MORE,
            &BACK_AGAIN,
            &CREDIT,
            &NO_ANSWERS,
            &RARE,
            &ENDED,
            &WORDS.map(|(_, reply)| reply),
        ] {
            assert_well_written(list);
        }
        assert!(
            FIRST_QUESTIONS
                .iter()
                .chain(&QUESTIONS)
                .all(|question| question.contains('?'))
        );
        assert_well_written(&[
            HINT,
            NEXT_QUESTION,
            SOLVED_IT,
            BELOW_THE_INPUT,
            WHERE_YOU_LEFT_OFF,
            LISTENING,
            TAKING_THE_CREDIT,
            SOLVED,
            ALL_ASKED,
            QUESTIONS_ASKED,
            SECOND_QUESTION,
            CLEARED,
            MANY_ANSWERS,
        ]);
        assert_well_written(&[
            &DuckError::NotShuffled.to_string(),
            &DuckError::NotDrawn.to_string(),
        ]);
    }
}
