//! Prints the catalog of this source tree in one file, for the CI to publish.

fn main() {
    println!("{}", tuiverse_core::catalog::Catalog::embedded().publish());
}
