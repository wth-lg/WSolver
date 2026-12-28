//! Version, length-delimited sets and a trailing checksum. Counts and columns
//! fit in one byte. Each drill is its original bounded WSDrill record.
use super::*;

const MAGIC: &[u8; 4] = b"WPS1";

fn checksum(body: &[u8]) -> [u8; 8] {
    body.iter()
        .fold(0xcbf29ce484222325u64, |s, &b| {
            (s ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
        .to_le_bytes()
}

fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8], Error> {
    bytes.split_off(..n).ok_or(Error::Invalid)
}

fn array<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], Error> {
    take(bytes, N)?.try_into().map_err(|_| Error::Invalid)
}

fn short<'a>(bytes: &mut &'a [u8]) -> Result<&'a [u8], Error> {
    let [n] = array(bytes)?;
    take(bytes, n.into())
}

fn push(bytes: &mut Vec<u8>, data: &[u8]) {
    bytes.push(data.len() as u8);
    bytes.extend(data);
}

impl Book {
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut b = MAGIC.to_vec();
        b.extend(self.revision.to_le_bytes());
        b.push(self.sets.len() as u8);
        for set in &self.sets {
            b.extend(set.id.to_le_bytes());
            push(&mut b, set.name.as_bytes());
            b.push(set.count() as u8);
            for d in set.items.iter() {
                let raw = d.encode();
                b.extend((raw.len() as u16).to_le_bytes());
                b.extend(raw);
            }
            if let Some(run) = &set.run {
                b.push(if run.feedback { 2 } else { 1 });
                push(&mut b, &run.previous);
                push(&mut b, &run.answers);
            } else {
                b.push(0);
            }
        }
        b.extend(checksum(&b));
        b
    }

    pub(super) fn decode(original: Option<Vec<u8>>) -> Result<Self, Error> {
        let Some(bytes) = original.as_deref() else {
            return Ok(Self {
                original: None,
                revision: 0,
                sets: vec![],
            });
        };
        if !bytes.starts_with(MAGIC) {
            return Err(Error::Version);
        }
        let (body, sum) = bytes.split_last_chunk::<8>().ok_or(Error::Invalid)?;
        if checksum(body) != *sum {
            return Err(Error::Invalid);
        }
        let mut b = body.get(MAGIC.len()..).ok_or(Error::Invalid)?;
        let revision = u64::from_le_bytes(array(&mut b)?);
        let [count] = array(&mut b)?;
        if revision == 0 || count as usize > CAPACITY {
            return Err(Error::Invalid);
        }
        let mut book = Self {
            original: None,
            revision,
            sets: vec![],
        };
        let mut last = 0;
        for _ in 0..count {
            let id = u64::from_le_bytes(array(&mut b)?);
            if id <= last || id > revision {
                return Err(Error::Invalid);
            }
            last = id;
            let name = std::str::from_utf8(short(&mut b)?).map_err(|_| Error::Invalid)?;
            book.check_name(name)?;
            let [n] = array(&mut b)?;
            if n as usize > QUESTIONS {
                return Err(Error::Count);
            }
            let mut items = vec![];
            for _ in 0..n {
                let len = u16::from_le_bytes(array(&mut b)?);
                items.push(Drill::decode(take(&mut b, len.into())?).map_err(|_| Error::Invalid)?);
            }
            check_items(&items)?;
            let [phase] = array(&mut b)?;
            let run = match phase {
                0 => None,
                1 | 2 => Some(Run {
                    previous: short(&mut b)?.to_vec(),
                    answers: short(&mut b)?.to_vec(),
                    feedback: phase == 2,
                }),
                _ => return Err(Error::Phase),
            };
            let set = Set {
                id,
                name: name.into(),
                items: items.into(),
                run,
            };
            set.validate_run()?;
            book.sets.push(set);
        }
        if !b.is_empty() {
            return Err(Error::Invalid);
        }
        book.original = original;
        Ok(book)
    }
}

impl Set {
    fn validate_run(&self) -> Result<(), Error> {
        let Some(run) = &self.run else { return Ok(()) };
        let valid = |i: usize, c: u8| (c as usize) < self.items[i].question().choices.len();
        if !run.previous.is_empty()
            && (run.previous.len() != self.count()
                || !run.previous.iter().enumerate().all(|(i, &c)| valid(i, c)))
        {
            return Err(Error::Column);
        }
        let order = self.order();
        if order.is_empty()
            || run.answers.len() > order.len()
            || (run.feedback && run.answers.is_empty())
        {
            return Err(Error::Phase);
        }
        if !order
            .into_iter()
            .zip(&run.answers)
            .all(|(i, &c)| valid(i, c))
        {
            return Err(Error::Column);
        }
        Ok(())
    }
}
