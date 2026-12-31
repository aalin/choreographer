//! The tool with which a connected agent recommends something to the user. It settles nothing.

use choreographer_core::question::MAX_PARTS;
use choreographer_core::recommended::MAX_TEXT;
use serde_json::{Value, json};

pub const NAME: &str = "recommend";

pub fn tool() -> Value {
    json!({
        "name": NAME,
        "description": "Recommend to the user how to answer an open question, or how to decide about an approach. The user sees it next to the question with your name and your reason, and decides. It settles nothing, wakes no agent and starts no work, so it needs no permission. It is also possible while the planner still has a worker's question. For a question, give answers. For an approach, give a decision, and answers to its questions if you want to. A new recommendation for the same question replaces your earlier one. If the question is settled, or the approach has a newer version, it is refused.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "asked": { "type": "string", "description": "The identifier from read_questions, such as worker-12, planner-34, idea-7 or approach-5-2." },
                "reason": { "type": "string", "maxLength": MAX_TEXT, "description": "Why you recommend this, for somebody who has not seen your work. Markdown is formatted." },
                "answers": {
                    "type": "array",
                    "maxItems": MAX_PARTS,
                    "description": "One entry for each question that you have a recommendation for. You can leave others out.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "question": { "type": "integer", "description": "The number of the question. 1 if it is the only one." },
                            "options": { "type": "array", "items": { "type": "integer" }, "description": "The numbers of the options that you recommend. More than one only if the question allows it." },
                            "own": { "type": "string", "maxLength": MAX_TEXT, "description": "An answer in your own words, if no option fits." }
                        },
                        "required": ["question"],
                        "additionalProperties": false
                    }
                },
                "decision": { "type": "string", "enum": ["approve", "request_changes"], "description": "Only for an approach, and required there." },
                "changes": { "type": "string", "maxLength": MAX_TEXT, "description": "What should be different in the approach. Required for request_changes." }
            },
            "required": ["asked", "reason"]
        }
    })
}
