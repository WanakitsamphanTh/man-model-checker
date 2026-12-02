use std::{hash::{DefaultHasher, Hash, Hasher}, iter, ops::{Add, Index, IndexMut}, path::Iter, vec};
use crate::frontend::token::Location;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct StringIndex(pub u32);
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StringHash(pub u64);

#[derive(Debug)]
pub struct StringPool {
    arena: String,
    list: Vec<Location>,
    table: Vec<Option<StringIndex>>,
    count: usize,
}

impl StringPool {
    pub fn new() -> Self {
        Self {
            arena: String::new(),
            list: Vec::new(),
            table: vec![None; 4],
            count: 0,
        }
    }

    pub fn hash_string(string: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        string.hash(&mut hasher);
        hasher.finish()
    }

    pub fn insert(&mut self, string: &str, hash: u64) -> StringIndex {
        if self.count + 1 > self.table.len() * 9 / 10 {
            self.grow();
        }

        if let Some(id) = self.lookup(string, hash) {
            return id
        }

        let mut index = (hash % self.table.len() as u64) as usize;
        while let Some(_) = self.table[index] {
            index = (index + 1) % self.table.len();
        }

        let offset = self.arena.len();
        self.arena.push_str(string);
        let loc = Location::new(offset,string.len());
        let string_id = self.list.len();
        self.list.push(loc);

        let entry: &mut Option<StringIndex> = self.table.index_mut(index);
        *entry = Some(StringIndex(string_id as u32));
        self.count += 1;

        StringIndex(string_id as u32)
    }

    pub fn lookup(&self, string: &str, hash: u64) -> Option<StringIndex> {
        let mut index = (hash % self.table.len() as u64) as usize;
        while let Some(ind) = self.table[index] {
            let cache = &self[self.list[ind.0 as usize]];
            if StringPool::hash_string(cache) == hash && &cache == &string {
                return Some(ind)
            }
            index = (index + 1) % self.table.len();
        }
        None
    }
    fn grow(&mut self) {
        let old_cap = self.table.len();
        let cap = old_cap * 2;
        let mut new_vec: Vec<Option<StringIndex>> 
            = iter::repeat(Option::<StringIndex>::None)
                .take(cap)
                .collect();
        for entry in &self.table {
            if let Some(str_index) = entry {
                let loc = self[*str_index];
                let string = &self[loc];
                let hash = StringPool::hash_string(string);
                let mut index = (hash % cap as u64) as usize;
                while let Some(_) = new_vec[index] {
                    index = (index + 1) % cap;
                }
                new_vec[index] = Some(*str_index)
            }
        }
        self.table = new_vec;
    }
}

impl Index<StringIndex> for StringPool {
    type Output = Location;
    fn index(&self, index: StringIndex) -> &Self::Output {
        &self.list[index.0 as usize]
    }
}

impl Index<Location> for StringPool {
    type Output = str;
    fn index(&self, index: Location) -> &Self::Output {
        &self.arena.as_str()[index.offset..(index.offset + index.length)]
    }
}

pub struct StringPoolIterator<'a> {
    pool: &'a StringPool,
    iter: std::slice::Iter<'a,Location>
}

impl<'a> IntoIterator for &'a StringPool {
    type IntoIter = StringPoolIterator<'a>;
    type Item = &'a str;
    fn into_iter(self) -> Self::IntoIter {
        let vec = self.list.iter();
        StringPoolIterator {
            pool: &self,
            iter: vec
        }
    }
}

impl<'a> Iterator for StringPoolIterator<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<Self::Item> {
        let loc = self.iter.next()?;
        Some(&self.pool[*loc])
    }
}
