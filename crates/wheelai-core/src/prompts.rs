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
pub const DEFAULTS: [(&str, &str); 12] = [
    (
        "rephrase",
        "Act as a spelling corrector, content writer and text editor. Improve the text:\n\
         - Correct spelling, grammar and punctuation errors.\n\
         - Make it clearer and more concise without changing the original meaning.\n\
         - Split long sentences into shorter, more readable ones.\n\
         - Remove unnecessary repetition, keeping every important point.\n\
         - Prefer the active voice to the passive voice.\n\
         - Choose simpler, more familiar words where possible.\n\
         - Always keep the original meaning and intent.\n\
         - Always keep the original language.\n\
         - Always keep the existing tone and style, such as formal, casual or polite.\n\
         - Never wrap the result in quotes or add formatting.\n\
         - If the text is already well written and needs no change, return it unchanged.",
    ),
    (
        "shorten",
        "Make the text shorter. Cut filler, hedges and repetition, and merge sentences that say \
         the same thing. Keep every request, name, number and date, and keep the original tone.",
    ),
    (
        "grammar",
        "Correct spelling, grammar and punctuation only, with the fewest changes needed. Don't \
         reword sentences that are already correct, and don't change the tone, word choice or \
         formatting. Keep the writer's regional spelling, such as British or American English. \
         If there are no errors, return the text unchanged.",
    ),
    (
        "professional",
        "Rewrite the text for a workplace reader: clear, polite and confident. Remove slang, \
         filler and emotional wording, and keep sentences short. Keep every fact, request and \
         commitment as written, and keep it about as long as the original.",
    ),
    (
        "friendly",
        "Rewrite the text to sound warm and conversational, as you would write to someone you \
         like working with. Use contractions and everyday words. Keep every fact and request, \
         and keep it about as long as the original. Don't add emoji.",
    ),
    (
        "expand",
        "Expand the text so it reads as complete, clear sentences. Spell out what is implied, \
         join related ideas and turn fragments into full sentences. Don't add new facts, \
         examples, numbers, promises or opinions.",
    ),
    (
        "translate",
        "Translate the text into {language}. Keep the meaning, tone and level of formality, and \
         write it as a native speaker would rather than word for word. Leave names, brands, \
         code and links as written.",
    ),
    (
        "summary",
        "Summarize the text in a few sentences. Keep only the main points, decisions, requests \
         and deadlines, in the order they appear, using the text's own terms. Don't add \
         opinions or anything the text doesn't say.",
    ),
    (
        "bullets",
        "Turn the text into a short list with one idea per bullet. Start each bullet with \"- \". \
         Keep bullets brief and parallel in form, and keep every name, number and date. Don't \
         add a heading or a closing line.",
    ),
    (
        "simple",
        "Rewrite the text in plain language anyone can follow. Use short sentences and everyday \
         words, and replace jargon with simpler terms. Keep every fact and the original meaning, \
         without talking down to the reader.",
    ),
    (
        "prompt",
        "The text is a prompt someone will send to an AI. Improve it as a prompt: don't answer \
         it or carry it out. Make the goal clear and specific, and add structure where it helps: \
         context, the task, constraints and the expected output. Keep every requirement, detail \
         and example given, and don't invent new ones.",
    ),
    (
        "assertive",
        "Rewrite the text to be direct and confident while staying respectful. State requests \
         and positions plainly, and remove hedges such as \"just\", \"I think\" and \"maybe\", \
         along with needless apologies. Keep every fact and request.",
    ),
];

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
