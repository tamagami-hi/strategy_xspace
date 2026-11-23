use crate::span::table::Contract;
use std::collections::BTreeMap;

pub type Book = BTreeMap<Contract, i64>;

pub fn netted(legs: impl IntoIterator<Item = (Contract, i64)>) -> Book {
    let mut book = Book::new();
    for (contract, quantity) in legs {
        *book.entry(contract).or_default() += quantity;
    }
    book.retain(|_, quantity| *quantity != 0);
    book
}
