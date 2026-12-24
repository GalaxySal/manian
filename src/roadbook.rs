//! What the road builder worked out, kept on disk so that the next start only has to follow it.
use crate::shader::mark;

const FILE: &str = "save/roads.bin";

/// Answers in the order they were asked for. The first question that differs ends the reading, and everything after it is worked out anew.
#[derive(Default)]
pub struct Roadbook {
    words: Vec<u32>,
    at: usize,
    fresh: bool,
}
impl Roadbook {
    /// The book this very program wrote; any other build starts an empty one.
    pub fn open() -> Self {
        let words = std::fs::read(FILE).ok().and_then(|b| {
            let (key, b) = b.split_first_chunk::<8>()?;
            let (sum, b) = b.split_first_chunk::<8>()?;
            let sound = u64::from_le_bytes(*key) == own_mark()? && u64::from_le_bytes(*sum) == mark(&[b]);
            sound.then(|| b.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect::<Vec<_>>())
        });
        Self { fresh: words.is_none(), words: words.unwrap_or_default(), at: 0 }
    }
    pub fn recall(&mut self, ask: [usize; 3]) -> Option<Vec<u32>> {
        if self.fresh {
            return None;
        }
        let page = self.words.get(self.at..).and_then(|w| {
            let (head, rest) = w.split_first_chunk::<4>()?;
            let same = ask.iter().zip(head).all(|(a, b)| *a as u32 == *b);
            rest.get(..head[3] as usize).filter(|_| same).map(<[u32]>::to_vec)
        });
        match &page {
            Some(p) => self.at += 4 + p.len(),
            None => {
                self.words.truncate(self.at);
                self.fresh = true;
            }
        }
        page
    }
    pub fn note(&mut self, ask: [usize; 3], answer: &[u32]) {
        self.fresh = true;
        self.words.extend(ask.map(|a| a as u32));
        self.words.push(answer.len() as u32);
        self.words.extend(answer);
    }
    /// Writes the book if anything in it is new. Without a writable folder the roads are simply worked out again next time.
    pub fn close(&self) {
        let Some(key) = own_mark().filter(|_| self.fresh) else { return };
        let body: Vec<u8> = self.words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut file = key.to_le_bytes().to_vec();
        file.extend(mark(&[&body]).to_le_bytes());
        file.extend(body);
        let temp = format!("{FILE}.new");
        let _ = std::fs::create_dir_all("save").and_then(|()| std::fs::write(&temp, file)).and_then(|()| std::fs::rename(&temp, FILE));
    }
}
fn own_mark() -> Option<u64> {
    let m = std::fs::metadata(std::env::current_exe().ok()?).ok()?;
    let when = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(mark(&[&m.len().to_le_bytes(), &when.as_nanos().to_le_bytes()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_is_followed_until_a_question_differs() {
        let mut b = Roadbook { fresh: true, ..Roadbook::default() };
        b.note([1, 2, 3], &[7, 8]);
        b.note([4, 5, 6], &[]);
        b.note([7, 8, 9], &[1]);
        let mut again = Roadbook { words: b.words.clone(), at: 0, fresh: false };
        assert_eq!(again.recall([1, 2, 3]), Some(vec![7, 8]));
        assert_eq!(again.recall([4, 5, 6]), Some(vec![]));
        assert_eq!(again.recall([7, 8, 1]), None);
        again.note([7, 8, 1], &[2]);
        assert_eq!(again.words.len(), 15);
        assert!(again.fresh && again.recall([7, 8, 9]).is_none());
    }
    #[test]
    fn a_followed_country_is_the_same_country() {
        let (a, book) = crate::world::World::built(true, Roadbook { fresh: true, ..Roadbook::default() });
        let (b, book) = crate::world::World::built(true, Roadbook { at: 0, fresh: false, ..book });
        assert!(!book.fresh, "the second time asked something else");
        assert!(a.road == b.road && a.h.iter().zip(&b.h).all(|(p, q)| p.to_bits() == q.to_bits()));
        assert!(a.places.len() == b.places.len() && a.farms.len() == b.farms.len());
    }
}
