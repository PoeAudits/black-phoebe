use std::error::Error;

use black_phoebe::location;
use black_phoebe::store::Store;

fn main() -> Result<(), Box<dyn Error>> {
    Store::open(location::data_dir(std::env::var_os)?)?;
    Ok(())
}
