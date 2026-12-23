//! The prompts of the built-in actions, which people may rewrite. Only the action's instruction
//! changes: the AI still gets WheelAI's fixed rules around it, and every answer is still checked
//! the way the action's own answers are.

/// Where Translate's prompt puts the language.
pub const LANGUAGE: &str = "{language}";
/// The longest prompt, leaving room for a language within an instruction's 4,096 bytes.
pub const PROMPT_MAX: usize = 4000;
/// The built-in actions whose prompt can be rewritten, with the prompt each ships with. The AI
/// gets WheelAI's fixed rules around it, which say how to answer, so a prompt says only what to
/// do with the text.
pub const DEFAULTS: [(&str, &str); 7] = [
    (
        "rephrase",
        "Act as a spelling corrector, content writer and text editor. Improve the text:\n\
         - Correct spelling, grammar and punctuation errors.\n\
         - Make it clearer and more concise without changing the original meaning.\n\
         - Split long sentences into shorter, more readable ones.\n\
         - Remove unnecessary repetition, keeping every important point.\n\
         - Prefer the active voice to the passive voice.\n\
         - Choose simpler, more familiar words where possible.\n\
         - Replace awkward phrases with what a fluent writer would say.\n\
         - Always keep the original meaning and intent.\n\
         - Always keep the original language.\n\
         - Always keep the existing tone and style, such as formal, casual or polite.\n\
         - Never wrap the result in quotes or add formatting.\n\
         - If the text is already well written and needs no change, return it unchanged.",
    ),
    (
        "shorten",
        "Say the same in far fewer words, about two thirds of the original, and correct any \
         errors. Correcting is not enough: make every sentence and list item shorter, unless it \
         is already as short as it can be:\n\
         - \"It is on hold because we don't have the signed form yet\" becomes \"On hold until \
         the form is signed\".\n\
         - \"Sorry I missed your call, I was travelling all day and could not pick up\" becomes \
         \"Sorry I missed your call; I was travelling\".\n\
         - \"Could you please have a look at it and tell us if you find any problem\" becomes \
         \"Please flag any problems\".\n\
         - \"As I mentioned earlier, here is the list of what is left\" becomes \"What's \
         left\".\n\
         Keep every request, condition, warning, name, number and date, and the original tone. \
         Never change how far something has got: \"looking into it\" is not \"fixing it\". Then \
         go through your answer once more and cut every word a busy reader wouldn't miss.",
    ),
    (
        "grammar",
        "Correct every spelling, grammar and punctuation error, and change nothing else:\n\
         - Fix wrong words that sound right, wrong tenses, and missing small words such as \
         \"the\".\n\
         - Never leave two full sentences joined by only a comma. \"Sorry for the delay, I was \
         away\" becomes \"Sorry for the delay. I was away\". \"The page is slow, Sam is \
         checking it\" becomes \"The page is slow, and Sam is checking it\". Check every comma \
         for this, in lists too.\n\
         - Make the smallest change that corrects each error. Don't swap correct words for \
         others, reword correct sentences, or change the tone or formatting.\n\
         - Keep the writer's regional spelling and expressions. Leave short notes, headings and \
         list items as short as they are: \"Budget approved\" needs no \"The\" or \"is\".\n\
         - If there are no errors, return the text unchanged.",
    ),
    (
        "professional",
        "Rewrite the text as a capable, confident colleague would write it at work: clear, \
         polite and direct.\n\
         - Replace slang, filler, emotional wording and awkward phrases with what a fluent \
         professional would say. \"Costs till now, pls see once\" becomes \"Please review the \
         costs to date\". \"Let's finish it off this week itself\" becomes \"I'd like to \
         complete this by the end of the week\".\n\
         - Use precise verbs and plain business words, and keep sentences short.\n\
         - Sound natural, never stiff or old-fashioned. Contractions may stay where they read \
         well.\n\
         - Keep every fact, request, condition and commitment, and keep it about as long as the \
         original.",
    ),
    (
        "friendly",
        "Rewrite the text the way you'd say it to a colleague you like. Someone comparing the \
         two should notice the warmer tone at once, so reword most sentences rather than only \
         correcting them:\n\
         - Talk to the reader directly, with contractions and everyday phrases. \"Here is the \
         status of the project\" becomes \"Here's a quick update on the project\".\n\
         - Sound pleased wherever the text has good news, in a list too. \"The design has been \
         approved\" becomes \"Good news: the design is approved!\"\n\
         - Ask the way you would in person. \"Please check the file\" becomes \"Could you take \
         a quick look at the file?\"\n\
         - Stay sincere, not gushing, and don't add emoji.\n\
         - Keep deadlines, warnings and anything confidential just as firm.\n\
         - Keep every fact and request, correct any errors, and keep it about as long as the \
         original.",
    ),
    (
        "expand",
        "Make the text fuller, so that a reader without the background can follow it. It should \
         come out clearly longer, about one and a half times its words:\n\
         - Give each short point two or three full sentences that spell out what it implies. \
         \"Copy done, waiting on Sam\" becomes \"The copy has been written. Before we can use \
         it, Sam still needs to approve it, and we have not heard back yet.\"\n\
         - Do the same for the opening, requests and warnings: make plain what they refer to, \
         who should do what, and by when.\n\
         - Make clear how points relate, and spell out any abbreviation whose meaning is \
         certain.\n\
         - Use only what the text itself says. Don't add new facts, reasons, results, examples, \
         numbers, promises or opinions.\n\
         - Never pad with a sentence that only repeats the last one or states a status, such as \
         \"This item is complete\" or \"It remains pending until then\".\n\
         - Keep the original tone, and correct any errors.",
    ),
    (
        "translate",
        "Translate the text into {language}. Keep the meaning, tone and level of formality, and \
         write it as a native speaker would rather than word for word. Leave names, brands, \
         code and links as written.",
    ),
];

/// Whether an action may leave details out: Shorten, and people's own actions.
pub fn condenses(id: &str) -> bool {
    id == "shorten" || default_prompt(id).is_none()
}
/// The prompt a built-in action ships with, if it can be rewritten.
pub fn default_prompt(id: &str) -> Option<&'static str> {
    DEFAULTS.iter().find(|a| a.0 == id).map(|a| a.1)
}

/// Why `text` can't be the prompt for `id`, if it can't. `text` is taken as given: callers trim.
pub fn check_prompt(id: &str, text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        return Err("Write a prompt, or restore the default");
    }
    if text.len() > PROMPT_MAX {
        return Err("Make the prompt shorter");
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err("Remove special characters from the prompt");
    }
    if id == "translate" && text.matches(LANGUAGE).count() != 1 {
        return Err("Keep {language} once, where the language goes");
    }
    Ok(())
}

/// A prompt as typed, ready to keep: Windows line ends made plain and the ends trimmed.
pub fn tidy_prompt(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_string()
}
