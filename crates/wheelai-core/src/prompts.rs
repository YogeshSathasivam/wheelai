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
        "Act as a spelling corrector, content writer and text editor. Correcting the text is \
         not enough: write each sentence the way a fluent writer would have put it in the first \
         place, changing its structure where that reads better:\n\
         - Correct spelling, grammar and punctuation errors.\n\
         - Make it clearer and more concise without changing the original meaning.\n\
         - Split long sentences into shorter, more readable ones.\n\
         - Remove unnecessary repetition, keeping every important point.\n\
         - Prefer the active voice to the passive voice.\n\
         - Choose simpler, more familiar words where possible.\n\
         - Replace awkward or redundant phrases with what a fluent writer would say. \"Costs \
         till now, please see once\" becomes \"Please check the costs so far\". \"Sorry I \
         couldn't join, I was in other meeting and didn't get time to inform you\" becomes \
         \"Sorry I couldn't join. I was in another meeting and couldn't let you know in time\". \
         \"There are some points which are still to be decided\" becomes \"We still need to \
         decide a few points\".\n\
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
         left\". Drop a sentence that only announces the list after it.\n\
         Keep every request, even a small \"please check\" before some figures, and every \
         condition, warning, name, number and date, and the original tone. Never change how far \
         something has got: \"looking into it\" is not \"fixing it\", and \"had no time to read \
         it\" is not \"missed it\". Then go through your answer once more and cut every word a \
         busy reader wouldn't miss.",
    ),
    (
        "grammar",
        "Correct every spelling, grammar and punctuation error, and change nothing else:\n\
         - Fix wrong words that sound right, wrong tenses, and missing small words such as \
         \"the\".\n\
         - Never leave two full sentences joined by only a comma. \"Sorry for the delay, I was \
         away\" becomes \"Sorry for the delay. I was away\". \"The page is slow, Sam is \
         checking it\" becomes \"The page is slow, and Sam is checking it\". Check every comma \
         for this, in lists too. Two full sentences joined by \"but\", \"and\" or \"so\" need a \
         comma before it.\n\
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
         complete this by the end of the week\". \"Few things are left\" becomes \"A few items \
         are still outstanding\". \"It goes live Friday if all is ok\" becomes \"It is \
         scheduled to go live on Friday, provided everything goes as planned\".\n\
         - Use precise verbs and plain business words, and keep sentences short.\n\
         - Being professional doesn't mean switching to English: Hindi, Tamil or any other \
         language stays in that language, also when it is typed in English letters or mixed \
         with English. Polish it there.\n\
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
         approved\" becomes \"Good news: the design is approved!\" Say \"good news\" once at \
         most, and only for something finished, with nothing still pending.\n\
         - Ask the way you would in person. \"Please check the file\" becomes \"Could you take \
         a quick look at the file?\"\n\
         - Stay sincere, not gushing, and don't add emoji.\n\
         - Keep deadlines, warnings and anything confidential just as firm. \"Don't share \
         this\" stays an instruction and never becomes a question or a favour.\n\
         - Keep every fact and request, correct any errors, and keep it about as long as the \
         original.",
    ),
    (
        "expand",
        "Expand the text so that a reader without the background can follow it. Correcting it \
         is not enough: every clipped sentence and list item should come out fuller, by saying \
         in full what it already says.\n\
         - Name things in full, using the headings and sentences around them, instead of \
         leaving \"it\", \"the first one\" or a bare noun. Under the heading \"Invites\", \
         \"first one goes Friday if all ok\" becomes \"The first of the invites will be sent \
         out on Friday, provided that everything goes well.\"\n\
         - Give each separate fact its own full sentence. Under \"Homepage\", \"Copy done, \
         waiting on Sam for the logo\" becomes \"The copy for the homepage has been completed. \
         However, we are still waiting for Sam to send us the logo.\"\n\
         - Show how points depend on each other when the text says so. \"Venue booked, menu \
         waiting on headcount\" becomes \"The venue has been booked. The menu has not been \
         settled yet, because it depends on the headcount, which we are still waiting for.\"\n\
         - Never add an opening of your own. If the text has one, let it say what the message \
         covers: \"Here is where we are with the move\" becomes \"Here is an update on where \
         each part of the move stands, including what is still open.\"\n\
         - Say what a list or table shows. \"Costs so far, pls check\" becomes \"The table \
         below shows what we have spent so far. Please check these figures.\"\n\
         - Spell out abbreviations whose meaning is certain: \"the NDA line\" becomes \"the \
         line about the non-disclosure agreement (NDA)\".\n\
         Add clarity, never content:\n\
         - Don't repeat a point in other words. Make each request and warning only once: \
         \"Don't post this until Lee agrees\" needs no second sentence.\n\
         - Don't add facts, reasons, results, next steps, promises or opinions, and don't say \
         who is responsible when the text doesn't. \"Ana is checking the bug\" doesn't mean \
         that Ana has to fix it.\n\
         - Keep every condition, warning and doubt exactly as strong as it is. \"Pending \
         because we have no date yet\" doesn't mean \"can't go ahead without a date\".\n\
         - Keep the original tone, including contractions such as \"it's\" and \"let's\", and \
         correct any errors.",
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
