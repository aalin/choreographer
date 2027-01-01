//! What an agent can ask, how it is answered, and how both are written for those who read them.

use crate::settled::SettledBy;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How many related questions can be asked together.
pub const MAX_PARTS: usize = 4;
/// So that every option, and the user's own answer, has a key of its own.
pub const MAX_OPTIONS: usize = 8;
/// Characters of the title of an option.
pub const MAX_TITLE: usize = 100;
/// Characters of the explanation of an option, and of the reason to recommend it.
pub const MAX_EXPLANATION: usize = 500;

/// Every question has its own, so that an answer never reaches another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct QuestionId(pub i64);

/// One of the questions that an agent asks together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub question: String,
    /// Without any, the answer is a text.
    #[serde(default)]
    pub options: Vec<Choice>,
    /// Several options can be chosen together.
    #[serde(default)]
    pub multiple: bool,
}

/// A possible answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub title: String,
    #[serde(default)]
    pub explanation: Option<String>,
    /// Why the agent recommends it. At most one option of a question has this.
    #[serde(default)]
    pub recommendation: Option<String>,
}

impl Choice {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }
}

impl Part {
    /// A question whose options have only a title.
    pub fn new(question: impl Into<String>, options: &[&str]) -> Self {
        Self {
            question: question.into(),
            options: options.iter().copied().map(Choice::new).collect(),
            multiple: false,
        }
    }
}

/// An option that the planner recommends. Both numbers count from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pointer {
    #[serde(default = "first")]
    pub question: usize,
    pub option: usize,
}

/// The answer to one of the questions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Answer {
    /// Counts from 1, like the options.
    #[serde(default = "first")]
    pub question: usize,
    #[serde(default)]
    pub options: Vec<usize>,
    /// An answer in own words. It replaces the options, or adds to them if several can be chosen.
    #[serde(default)]
    pub own: String,
    #[serde(default)]
    pub comment: String,
}

fn first() -> usize {
    1
}

impl Answer {
    /// An answer to the first question in own words.
    pub fn own(text: impl Into<String>) -> Self {
        Self {
            question: 1,
            own: text.into(),
            ..Self::default()
        }
    }

    /// Chooses an option of the first question.
    pub fn option(number: usize) -> Self {
        Self {
            question: 1,
            options: vec![number],
            ..Self::default()
        }
    }
}

/// Reads the arguments of `ask_question` and `ask_user`: `questions`, or a single `question` with `options`.
/// The agent reads the error, so it says what to write instead.
pub fn read(arguments: &Value) -> Result<Vec<Part>, String> {
    let object = arguments
        .as_object()
        .ok_or("the arguments must be an object")?;
    let parts = if let Some(questions) = object.get("questions") {
        known("the arguments", arguments, &["questions"])?;
        let questions = questions.as_array().ok_or(
            "`questions` must be a list of objects such as {\"question\": \"...\", \"options\": []}",
        )?;
        let parts = questions.iter().enumerate();
        let parts = parts.map(|(index, part)| read_part(&place(index, questions.len()), part));
        parts.collect::<Result<_, _>>()?
    } else {
        vec![read_part("the question", arguments)?]
    };
    check(&parts)?;
    Ok(parts)
}

fn place(index: usize, count: usize) -> String {
    match count {
        1 => "the question".into(),
        _ => format!("question {}", index + 1),
    }
}

fn read_part(place: &str, value: &Value) -> Result<Part, String> {
    known(place, value, &["question", "options", "multiple"])?;
    let multiple = match &value["multiple"] {
        Value::Null => false,
        Value::Bool(multiple) => *multiple,
        _ => return Err(format!("`multiple` of {place} must be true or false")),
    };
    let options = match &value["options"] {
        Value::Null => Vec::new(),
        Value::Array(options) => {
            let options = (1..).zip(options);
            let options = options.map(|(number, option)| {
                read_option(&format!("option {number} of {place}"), option)
            });
            options.collect::<Result<_, _>>()?
        }
        _ => return Err(format!("`options` of {place} must be a list")),
    };
    let question = text(place, value, "question")?;
    Ok(Part {
        question: question.ok_or_else(|| format!("{place} has no text in `question`"))?,
        options,
        multiple,
    })
}

fn read_option(place: &str, value: &Value) -> Result<Choice, String> {
    if let Value::String(title) = value {
        return Ok(Choice::new(title.trim()));
    }
    known(place, value, &["title", "explanation", "recommendation"])?;
    let title = text(place, value, "title")?;
    let title = title.ok_or_else(|| format!("{place} has no `title`"))?;
    let length = title.chars().count();
    if length > MAX_TITLE || title.contains('\n') {
        return Err(format!(
            "the title of {place} has {length} characters. Use one line of at most {MAX_TITLE}, \
             and put the rest into `explanation`"
        ));
    }
    Ok(Choice {
        title,
        explanation: text(place, value, "explanation")?,
        recommendation: text(place, value, "recommendation")?,
    })
}

/// A field with a text. An empty one counts as missing.
fn text(place: &str, value: &Value, field: &str) -> Result<Option<String>, String> {
    match &value[field] {
        Value::Null => Ok(None),
        Value::String(text) => {
            let text = text.trim();
            Ok((!text.is_empty()).then(|| text.to_owned()))
        }
        _ => Err(format!("`{field}` of {place} must be a text")),
    }
}

/// Refuses fields that would be lost without a word.
fn known(place: &str, value: &Value, fields: &[&str]) -> Result<(), String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("{place} must be an object with `{}`", fields.join("`, `")))?;
    match object.keys().find(|key| !fields.contains(&key.as_str())) {
        None => Ok(()),
        Some(key) => Err(format!(
            "{place} has an unknown field `{key}`. Use `{}`",
            fields.join("`, `")
        )),
    }
}

/// Refuses questions that cannot be shown or answered well.
pub fn check(parts: &[Part]) -> Result<(), String> {
    if !(1..=MAX_PARTS).contains(&parts.len()) {
        return Err(format!(
            "ask 1 to {MAX_PARTS} questions together, and not {}. Leave out what you can decide \
             yourself",
            parts.len()
        ));
    }
    for (index, part) in parts.iter().enumerate() {
        let place = place(index, parts.len());
        if part.question.trim().is_empty() {
            return Err(format!("the text of {place} is empty"));
        }
        if part.options.len() > MAX_OPTIONS {
            return Err(format!(
                "{place} has {} options. Give at most {MAX_OPTIONS}",
                part.options.len()
            ));
        }
        if part.multiple && part.options.is_empty() {
            return Err(format!("{place} has `multiple`, but no options"));
        }
        check_options(&place, &part.options)?;
    }
    Ok(())
}

fn check_options(place: &str, options: &[Choice]) -> Result<(), String> {
    for (index, option) in options.iter().enumerate() {
        let number = index + 1;
        let title = option.title.trim();
        if title.is_empty() {
            return Err(format!("option {number} of {place} is empty"));
        }
        let name = title.trim_end_matches(['.', '\u{2026}']);
        if name.eq_ignore_ascii_case("other") {
            return Err(format!(
                "leave out option {number} of {place}: the user can always write another answer"
            ));
        }
        if options[..index].iter().any(|one| one.title.trim() == title) {
            return Err(format!("two options of {place} have the title \"{title}\""));
        }
        for (field, text) in [
            ("explanation", &option.explanation),
            ("recommendation", &option.recommendation),
        ] {
            let length = text.as_ref().map_or(0, |text| text.chars().count());
            if length > MAX_EXPLANATION {
                return Err(format!(
                    "`{field}` of option {number} of {place} has {length} characters. Shorten it \
                     to at most {MAX_EXPLANATION}"
                ));
            }
        }
    }
    let recommended = options.iter().filter(|one| one.recommendation.is_some());
    if recommended.count() > 1 {
        return Err(format!("recommend at most one option of {place}"));
    }
    Ok(())
}

/// The texts of the questions without their options, as they are remembered with the answer.
pub fn short(parts: &[Part]) -> String {
    match parts {
        [part] => part.question.clone(),
        _ => {
            let parts = (1..).zip(parts);
            let parts = parts.map(|(number, part)| format!("{number}. {}", part.question));
            parts.collect::<Vec<_>>().join("\n")
        }
    }
}

/// The start of the questions, as a name for all of them. It is one line without marks of Markdown.
pub fn title(parts: &[Part]) -> String {
    let mut lines = parts.iter().flat_map(|part| part.question.lines());
    let line = lines.find(|line| !line.trim().is_empty());
    let line = line.unwrap_or_default().replace("**", "").replace('`', "");
    line.trim_start_matches('#').trim().to_owned()
}

/// The questions with everything that is known about their options. `who` recommends some.
pub fn describe(parts: &[Part], who: &str) -> String {
    let texts = (1..).zip(parts).map(|(number, part)| {
        let mut text = part.question.clone();
        if parts.len() > 1 {
            text = format!("Question {number} of {}: {text}", parts.len());
        }
        if !part.options.is_empty() {
            text += match part.multiple {
                true => "\n\nPossible answers, of which several can be chosen:",
                false => "\n\nPossible answers:",
            };
        }
        for (number, option) in (1..).zip(&part.options) {
            text += &format!("\n{number}. {}", option.title);
            if let Some(explanation) = &option.explanation {
                text += &format!("\n   {}", indented(explanation));
            }
            if let Some(reason) = &option.recommendation {
                text += &format!("\n   {who} recommends this: {}", indented(reason));
            }
        }
        text
    });
    texts.collect::<Vec<_>>().join("\n\n")
}

fn indented(text: &str) -> String {
    text.replace('\n', "\n   ")
}

/// Refuses recommendations of options that do not exist.
pub fn check_pointers(parts: &[Part], pointers: &[Pointer]) -> Result<(), String> {
    for pointer in pointers {
        option(parts, pointer.question, pointer.option)?;
    }
    for (index, part) in parts.iter().enumerate() {
        let named = pointers.iter().filter(|one| one.question == index + 1);
        if !part.multiple && named.count() > 1 {
            return Err(format!(
                "recommend only one option of {}",
                place(index, parts.len())
            ));
        }
    }
    Ok(())
}

fn option(parts: &[Part], question: usize, number: usize) -> Result<&Choice, String> {
    let index = question.checked_sub(1);
    let part = index.and_then(|index| parts.get(index));
    let part = part.ok_or_else(|| format!("there is no question {question}"))?;
    let found = number.checked_sub(1);
    let found = found.and_then(|index| part.options.get(index));
    found.ok_or_else(|| {
        let place = place(question - 1, parts.len());
        match part.options.len() {
            0 => format!("{place} has no options, so answer it with a text"),
            count => format!("{place} has no option {number}, only 1 to {count}"),
        }
    })
}

/// The answers of the planner, which can also be a single text. That is an answer in own words or
/// the number of an option.
pub fn from_planner(
    parts: &[Part],
    text: &str,
    answers: Vec<Answer>,
) -> Result<Vec<Answer>, String> {
    let text = text.trim();
    match (text.is_empty(), answers.is_empty()) {
        (true, true) => Err("the answer is empty".into()),
        (true, false) => Ok(answers),
        (false, false) => Err("use either `answer` or `answers`, and not both".into()),
        (false, true) if parts.len() > 1 => Err(format!(
            "there are {} questions. Use `answers` with one entry for each",
            parts.len()
        )),
        (false, true) => {
            let number = text.parse().ok();
            let count = parts.first().map_or(0, |part| part.options.len());
            let number = number.filter(|number| (1..=count).contains(number));
            Ok(vec![
                number.map_or_else(|| Answer::own(text), Answer::option),
            ])
        }
    }
}

/// The answers in the words that the worker reads. Refuses answers that do not fit the questions.
pub fn write(parts: &[Part], answers: &[Answer]) -> Result<String, String> {
    let text = write_some(parts, answers)?;
    let is_answered = |index: &usize| answers.iter().any(|answer| answer.question == index + 1);
    match (0..parts.len()).find(|index| !is_answered(index)) {
        None => Ok(text),
        Some(index) => Err(format!(
            "the answer to {} is missing",
            place(index, parts.len())
        )),
    }
}

/// The same if some answers may be missing. Empty without any.
pub fn write_some(parts: &[Part], answers: &[Answer]) -> Result<String, String> {
    if let Some(answer) = answers
        .iter()
        .find(|answer| !(1..=parts.len()).contains(&answer.question))
    {
        return Err(format!("there is no question {}", answer.question));
    }
    let mut texts = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let number = index + 1;
        let place = place(index, parts.len());
        let mut found = answers.iter().filter(|answer| answer.question == number);
        let Some(answer) = found.next() else {
            continue;
        };
        if found.next().is_some() {
            return Err(format!("there are two answers to {place}"));
        }
        let text = write_one(parts, &place, part, answer)?;
        if parts.len() == 1 {
            return Ok(text);
        }
        // The worker knows the rest of its question.
        let mut lines = part.question.lines().map(str::trim);
        let title = lines.find(|line| !line.is_empty()).unwrap_or_default();
        let gap = if text.starts_with("- ") { "\n" } else { " " };
        texts.push(format!("Question {number}: {title}\nAnswer:{gap}{text}"));
    }
    Ok(texts.join("\n\n"))
}

/// What the worker is told. `answer` comes from [`write`]. Leave out who answered only if the text
/// around it says so.
pub fn reply(parts: &[Part], answer: &str, by: Option<&SettledBy>) -> String {
    let from = by.map_or_else(String::new, |by| format!(", from {by}"));
    let text = match parts.len() {
        1 if answer.starts_with("- ") => format!("The answer to your question{from}:\n{answer}"),
        1 => format!("The answer to your question{from}: {answer}"),
        _ => format!("The answers to your questions{from}:\n\n{answer}"),
    };
    match by.and_then(SettledBy::explanation) {
        Some(explanation) => format!("{text}\n\n{explanation}"),
        None => text,
    }
}

fn write_one(parts: &[Part], place: &str, part: &Part, answer: &Answer) -> Result<String, String> {
    let mut chosen: Vec<&str> = Vec::new();
    for number in &answer.options {
        let title = option(parts, answer.question, *number)?.title.as_str();
        if chosen.contains(&title) {
            return Err(format!("option {number} of {place} is chosen twice"));
        }
        chosen.push(title);
    }
    let own = answer.own.trim();
    if !own.is_empty() {
        chosen.push(own);
    }
    let mut text = match chosen.as_slice() {
        [] => return Err(format!("the answer to {place} is empty")),
        [one] => (*one).to_owned(),
        _ if !part.multiple => {
            return Err(format!("choose only one answer to {place}"));
        }
        several => {
            let several = several.iter().map(|one| format!("- {one}"));
            several.collect::<Vec<_>>().join("\n")
        }
    };
    let comment = answer.comment.trim();
    if !comment.is_empty() {
        text += &format!("\nComment: {comment}");
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn storage() -> Vec<Part> {
        read(&json!({"questions": [
            {
                "question": "Where do we keep orders?\n\nThey must survive a restart.",
                "options": [
                    {"title": "SQLite", "explanation": "One file.", "recommendation": "Simple"},
                    "Postgres"
                ]
            },
            {"question": "What else?", "options": ["Search", "Export"], "multiple": true},
            {"question": "What is it called?"}
        ]}))
        .unwrap()
    }

    #[test]
    fn plain_and_explained_options_are_understood() {
        let parts = storage();
        assert_eq!(
            parts[0].options[0].explanation.as_deref(),
            Some("One file.")
        );
        assert_eq!(parts[0].options[1], Choice::new("Postgres"));
        assert!(parts[1].multiple && parts[2].options.is_empty());

        let old = json!({"question": "Continue?", "options": ["yes", "no"]});
        assert_eq!(read(&old), Ok(vec![Part::new("Continue?", &["yes", "no"])]));
        assert_eq!(
            read(&json!({"question": "Why?"})),
            Ok(vec![Part::new("Why?", &[])])
        );
    }

    #[test]
    fn mistakes_are_explained() {
        let long = "x".repeat(MAX_EXPLANATION + 1);
        let options = |options: Value| json!({"question": "Which?", "options": options});
        for (arguments, expected) in [
            (json!(3), "must be an object"),
            (json!({}), "has no text"),
            (json!({"question": " "}), "has no text"),
            (json!({"question": 3}), "must be a text"),
            (json!({"questions": []}), "ask 1 to 4"),
            (json!({"questions": "Which?"}), "must be a list"),
            (json!({"questions": ["Which?"]}), "must be an object with"),
            (
                json!({"questions": [{"question": "a"}, {"question": ""}]}),
                "question 2 has no text",
            ),
            (
                json!({"questions": vec![json!({"question": "a"}); 5]}),
                "not 5",
            ),
            (
                json!({"question": "a", "multiSelect": true}),
                "unknown field `multiSelect`",
            ),
            (json!({"question": "a", "multiple": true}), "but no options"),
            (json!({"question": "a", "multiple": "yes"}), "true or false"),
            (options(json!("yes")), "must be a list"),
            (options(json!([1])), "option 1 of the question must be"),
            (
                options(json!(["a", ""])),
                "option 2 of the question is empty",
            ),
            (options(json!([{"explanation": "x"}])), "has no `title`"),
            (
                options(json!([{"title": "a", "description": "x"}])),
                "unknown field `description`",
            ),
            (
                options(json!([{"title": "x".repeat(MAX_TITLE + 1)}])),
                "at most 100",
            ),
            (
                options(json!([{"title": "a", "explanation": long}])),
                "Shorten it",
            ),
            (options(json!(["a", "a"])), "two options"),
            (options(json!(["a", "Other..."])), "leave out option 2"),
            (
                options(json!(["a", "b", "c", "d", "e", "f", "g", "h", "i"])),
                "at most 8",
            ),
            (
                options(json!([
                    {"title": "a", "recommendation": "x"},
                    {"title": "b", "recommendation": "y"}
                ])),
                "at most one option",
            ),
        ] {
            let error = read(&arguments).unwrap_err();
            assert!(error.contains(expected), "{arguments}: {error}");
        }
    }

    #[test]
    fn the_planner_reads_numbers_and_explanations() {
        let text = describe(&storage(), "The worker");
        for expected in [
            "Question 1 of 3: Where do we keep orders?",
            "1. SQLite\n   One file.\n   The worker recommends this: Simple\n2. Postgres",
            "several can be chosen:\n1. Search\n2. Export",
            "Question 3 of 3: What is it called?",
        ] {
            assert!(text.contains(expected), "{text}");
        }
        let one = [Part::new("Continue?", &["yes"])];
        assert_eq!(
            describe(&one, "The worker"),
            "Continue?\n\nPossible answers:\n1. yes"
        );
    }

    #[test]
    fn the_worker_reads_titles_comments_and_the_questions_they_belong_to() {
        let second = Answer {
            question: 2,
            options: vec![1, 2],
            own: "Print".into(),
            ..Answer::default()
        };
        let third = Answer {
            question: 3,
            ..Answer::own("Shop")
        };
        let first = Answer {
            comment: "In data/".into(),
            ..Answer::option(1)
        };
        let answers = [second, first.clone(), third];
        assert_eq!(
            write(&storage(), &answers).unwrap(),
            "Question 1: Where do we keep orders?\nAnswer: SQLite\nComment: In data/\n\n\
             Question 2: What else?\nAnswer:\n- Search\n- Export\n- Print\n\n\
             Question 3: What is it called?\nAnswer: Shop"
        );
        let one = &storage()[..1];
        assert_eq!(write(one, &[first]).unwrap(), "SQLite\nComment: In data/");
        assert_eq!(write(one, &[Answer::own(" 2 ")]).unwrap(), "2");
    }

    #[test]
    fn answers_that_do_not_fit_are_refused() {
        let parts = storage();
        let first = |options: &[usize]| Answer {
            question: 1,
            options: options.to_vec(),
            ..Answer::default()
        };
        for (answer, expected) in [
            (first(&[]), "the answer to question 1 is empty"),
            (first(&[3]), "no option 3, only 1 to 2"),
            (first(&[0]), "no option 0"),
            (first(&[1, 2]), "choose only one"),
            (first(&[1, 1]), "chosen twice"),
            (first(&[1]), "the answer to question 2 is missing"),
            (
                Answer {
                    question: 4,
                    ..first(&[1])
                },
                "there is no question 4",
            ),
        ] {
            let error = write(&parts, &[answer]).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
        let twice = [first(&[1]), first(&[2])];
        assert!(write(&parts, &twice).unwrap_err().contains("two answers"));
    }

    #[test]
    fn the_planner_answers_with_a_text_a_number_or_all_answers() {
        let parts = storage();
        let one = &parts[..1];
        let from = |parts, text| from_planner(parts, text, Vec::new());
        assert_eq!(from(one, " 2 "), Ok(vec![Answer::option(2)]));
        assert_eq!(from(one, "3"), Ok(vec![Answer::own("3")]));
        assert_eq!(from(one, "Neither"), Ok(vec![Answer::own("Neither")]));
        assert!(from(one, " ").unwrap_err().contains("is empty"));
        assert!(from(&parts, "2").unwrap_err().contains("3 questions"));
        let both = from_planner(one, "2", vec![Answer::option(1)]);
        assert!(both.unwrap_err().contains("not both"));
    }

    #[test]
    fn a_recommendation_names_options_that_exist() {
        let parts = storage();
        let at = |question, option| Pointer { question, option };
        assert_eq!(
            check_pointers(&parts, &[at(1, 2), at(2, 1), at(2, 2)]),
            Ok(())
        );
        for wrong in [
            &[at(1, 3)][..],
            &[at(3, 1)],
            &[at(9, 1)],
            &[at(1, 1), at(1, 2)],
        ] {
            assert!(check_pointers(&parts, wrong).is_err());
        }
        let short: Pointer = serde_json::from_value(json!({"option": 2})).unwrap();
        assert_eq!(short, at(1, 2));
    }
}
