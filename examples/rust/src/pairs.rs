//! The dependency pairs of a text, as the example `dependency_pairs` and the measurement of its
//! weights in `eval/` make them, with Lindera and its token filter `japanese_dependency`.
//!
//! A tokenizer of FTS5 passes only the text and the offsets of each token to SQLite, so the
//! dependencies cannot reach an index through `lindera_tokenizer`: the caller makes the pairs
//! itself, and keeps them in a table of its own.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use lindera::analysis::token_filter::BoxTokenFilter;
use lindera::analysis::token_filter::japanese_dependency::JapaneseDependencyTokenFilter;
/// The tokenizer of Lindera that [`analyzer`] returns, for the callers that name its type.
pub use lindera::analysis::tokenizer::Tokenizer;
use lindera::dictionary::load_dictionary;
use lindera::error::LinderaError;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use lindera::token::{BunsetsuRole, Token};

/// A bunsetsu of a text.
struct Bunsetsu {
    /// The surfaces of its tokens.
    text: String,
    /// The number of the bunsetsu it depends on, in the same sentence.
    head: Option<u32>,
    /// The base form of its head word.
    word: Option<String>,
    /// Its function word, when that is a particle.
    particle: Option<String>,
}

/// The dependency pairs of a text.
pub struct Pairs {
    /// `<word>><head word>`, such as `頭痛>治す`.
    pub a: BTreeSet<String>,
    /// `<word>/<particle>><head word>`, such as `頭痛/を>治す`.
    pub b: BTreeSet<String>,
    /// Each bunsetsu and the one it depends on, as `頭痛を→治す`, for the output.
    pub arcs: Vec<String>,
    /// The text of each bunsetsu, as `頭痛を`, in the order of the text.
    pub bunsetsu: Vec<String>,
}

impl Pairs {
    /// The pairs A and B.
    pub fn terms(&self) -> impl Iterator<Item = &String> {
        self.a.iter().chain(self.b.iter())
    }
}

/// The tokenizer of Lindera that analyzes the dependencies of a text, with the dictionary
/// `embedded://<name>` and the model for it of the filter `japanese_dependency`.
///
/// # Errors
///
/// Returns an error when the dictionary or the model is not embedded: the features
/// `embed-<name>` and `embed-dependency-<name>` of this package embed them.
pub fn analyzer(name: &str) -> Result<Tokenizer, LinderaError> {
    let mut analyzer = Tokenizer::new(Segmenter::new(
        Mode::Normal,
        load_dictionary(&format!("embedded://{name}"))?,
        None,
    ));
    analyzer.append_token_filter(BoxTokenFilter::from(
        JapaneseDependencyTokenFilter::from_embedded(name)?,
    ));
    Ok(analyzer)
}

/// The base form of `token`, as the token filter `japanese_base_form` makes it for the table of
/// the text: the column `base_form` (IPADIC), replaced by the column `orthographic_base_form`
/// (UniDic) when the token has it, and the surface for an unknown word or a word with neither.
/// The words of the pairs are then those of the table of the text.
fn base_form(token: &mut Token<'_>) -> String {
    let mut form = token.surface.to_string();
    if token.word_id.is_unknown() {
        return form;
    }
    for column in ["base_form", "orthographic_base_form"] {
        if let Some(value) = token.get(column)
            && value != "*"
        {
            form = value.to_string();
        }
    }
    form
}

/// Makes the dependency pairs of `text` with `analyzer`, a tokenizer that has the token filter
/// `japanese_dependency`, such as the one of [`analyzer`].
///
/// The tokens are grouped into bunsetsu by `Token::dependency()`. The word of a bunsetsu is the
/// base form of its head word, and its particle the surface of its function word when that is a
/// particle (助詞). Each bunsetsu that depends on another gives a pair A of its word and the word
/// of its head, and a pair B with its particle too, when it has one.
///
/// # Errors
///
/// Returns an error when the analyzer fails, or does not give the dependencies of the tokens.
pub fn pairs(analyzer: &Tokenizer, text: &str) -> Result<Pairs, Box<dyn Error>> {
    let mut tokens = analyzer.tokenize(text)?;
    let mut bunsetsu: BTreeMap<(u32, u32), Bunsetsu> = BTreeMap::new();
    for token in tokens.iter_mut() {
        let dependency = token
            .dependency()
            .ok_or("japanese_dependency did not analyze the text")?
            .clone();
        let surface = token.surface.to_string();
        let part_of_speech = token.get("part_of_speech").unwrap_or_default().to_string();
        let base_form = base_form(token);
        let entry = bunsetsu
            .entry((dependency.sentence, dependency.bunsetsu))
            .or_insert_with(|| Bunsetsu {
                text: String::new(),
                head: dependency.head,
                word: None,
                particle: None,
            });
        entry.text.push_str(&surface);
        match dependency.role {
            BunsetsuRole::Head | BunsetsuRole::HeadAndFunction => entry.word = Some(base_form),
            BunsetsuRole::Function if part_of_speech == "助詞" => entry.particle = Some(surface),
            _ => {}
        }
    }

    let mut pairs = Pairs {
        a: BTreeSet::new(),
        b: BTreeSet::new(),
        arcs: Vec::new(),
        bunsetsu: Vec::new(),
    };
    for (&(sentence, _), dependent) in &bunsetsu {
        let head = dependent
            .head
            .and_then(|number| bunsetsu.get(&(sentence, number)));
        pairs.bunsetsu.push(dependent.text.clone());
        pairs.arcs.push(format!(
            "{}→{}",
            dependent.text,
            head.map_or("(root)", |head| head.text.as_str())
        ));
        if let (Some(head), Some(word)) = (head, &dependent.word)
            && let Some(head_word) = &head.word
        {
            pairs.a.insert(format!("{word}>{head_word}"));
            if let Some(particle) = &dependent.particle {
                pairs.b.insert(format!("{word}/{particle}>{head_word}"));
            }
        }
    }
    Ok(pairs)
}
