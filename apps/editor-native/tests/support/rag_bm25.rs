use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};

pub struct Index<'a> {
    passages: Vec<(&'a str, String, usize)>,
    postings: BTreeMap<String, Vec<(usize, usize)>>,
    total_terms: usize,
}

impl<'a> Index<'a> {
    pub fn build(files: impl IntoIterator<Item = (&'a str, &'a Path)>) -> Self {
        let mut index = Self { passages: Vec::new(), postings: BTreeMap::new(), total_terms: 0 };
        for (label, path) in files {
            let bytes = fs::read(path).unwrap();
            if matches!(path.extension().and_then(|ext| ext.to_str()), Some("md" | "txt")) {
                let text = std::str::from_utf8(&bytes).unwrap().trim_start_matches('\u{feff}');
                for line in text.lines() {
                    index.add(label, line);
                }
            } else {
                let mut editor = jueony_editor_native::open();
                let document = editor.open_document(&bytes).unwrap();
                for location in editor.source_locations(document).unwrap() {
                    index.add(label, editor.source_text(document, location).unwrap());
                }
            }
        }
        index
    }

    fn add(&mut self, label: &'a str, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let mut counts = BTreeMap::new();
        let mut length = 0;
        for word in tokens(text) {
            *counts.entry(word).or_insert(0) += 1;
            length += 1;
        }
        let passage = self.passages.len();
        for (word, count) in counts {
            self.postings.entry(word).or_default().push((passage, count));
        }
        self.passages.push((label, text.to_owned(), length));
        self.total_terms += length;
    }

    pub fn costs(&self) -> (usize, usize, usize, usize) {
        let text_bytes = self.passages.iter().map(|(_, text, _)| text.len()).sum();
        let postings = self.postings.values().map(Vec::len).sum();
        (self.passages.len(), text_bytes, self.postings.len(), postings)
    }

    pub fn passages(&self) -> impl Iterator<Item = (&'a str, &str)> {
        self.passages.iter().map(|(label, text, _)| (*label, text.as_str()))
    }

    pub fn find(&self, query: &str) -> (Vec<(&'a str, &str)>, bool) {
        let (ids, has_more) = self.find_ids(query);
        (ids.into_iter().map(|i| {
            let (label, text, _) = &self.passages[i];
            (*label, text.as_str())
        }).collect(), has_more)
    }

    pub fn find_ids(&self, query: &str) -> (Vec<usize>, bool) {
        const K1: f64 = 1.2;
        const B: f64 = 0.75;
        const LIMIT: usize = 64;
        if self.total_terms == 0 {
            return (Vec::new(), false);
        }
        let n = self.passages.len() as f64;
        let average_length = self.total_terms as f64 / n;
        let mut scores = vec![0.0; self.passages.len()];
        for term in tokens(query).collect::<BTreeSet<_>>() {
            let Some(postings) = self.postings.get(&term) else { continue };
            let df = postings.len() as f64;
            let idf = ((n - df + 0.5) / (df + 0.5)).ln_1p();
            for &(i, count) in postings {
                let tf = count as f64;
                let length = self.passages[i].2 as f64;
                scores[i] += idf * tf * (K1 + 1.0)
                    / (tf + K1 * (1.0 - B + B * length / average_length));
            }
        }
        let mut matches: Vec<_> = scores.into_iter().enumerate().filter(|(_, score)| *score > 0.0).collect();
        matches.sort_by(|(left_id, left), (right_id, right)|
            right.total_cmp(left).then_with(|| left_id.cmp(right_id)));
        let has_more = matches.len() > LIMIT;
        let rows = matches.into_iter().take(LIMIT).map(|(i, _)| i).collect();
        (rows, has_more)
    }
}

fn tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|ch: char| !ch.is_alphanumeric()).filter_map(|word| {
        let stem = ["으로", "에서", "부터", "까지", "에는", "하는", "되는", "이다", "은", "는",
            "이", "가", "을", "를", "과", "와", "에", "의", "로"]
            .iter().find_map(|suffix| {
                let head = word.strip_suffix(suffix)?;
                (head.chars().take(2).count() == 2).then_some(head)
            }).unwrap_or(word);
        (stem.chars().take(2).count() == 2).then(|| stem.to_lowercase())
    })
}
