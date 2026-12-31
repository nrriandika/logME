//! Writes the weekly and monthly reviews for the given dates.
//! `cargo run -p logme-core --example generate_reviews -- <vault> <date>...`

use chrono::NaiveDate;
use logme_core::{
    reviews::{self, Kind},
    settings::Settings,
    Vault,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let vault = Vault::open(args.next().ok_or("usage: generate_reviews <vault> <date>...")?)?;
    vault.prepare()?;
    let settings = Settings::default();
    for date in args {
        let date: NaiveDate = date.parse()?;
        for kind in [Kind::Weekly, Kind::Monthly] {
            let review = reviews::build(&vault, &settings, kind, date);
            let outcome = reviews::write(&vault, &review, date.and_hms_opt(18, 0, 0).ok_or("bad time")?, None)?;
            println!("{}: {outcome:?}", review.id);
        }
    }
    Ok(())
}
