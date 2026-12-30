pub(super) enum DecimalError {
    NotANumber,
    MisplacedComma,
    TooManyPlaces,
    TooBig,
}

pub(super) fn parse(text: &str, places: usize) -> Result<u64, DecimalError> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let digits = whole.replace(',', "");
    if (digits.is_empty() && fraction.is_empty()) || !all_digits(&digits) {
        return Err(DecimalError::NotANumber);
    }
    if !all_digits(&fraction.replace(',', "")) {
        return Err(DecimalError::NotANumber);
    }
    if fraction.contains(',') || !grouped_by_thousands(whole) {
        return Err(DecimalError::MisplacedComma);
    }
    if fraction.len() > places {
        return Err(DecimalError::TooManyPlaces);
    }
    let mut value = match digits.as_str() {
        "" => 0,
        digits => digits.parse::<u64>().map_err(|_| DecimalError::TooBig)?,
    };
    let mut digits = fraction.bytes();
    for _ in 0..places {
        let digit = digits.next().map_or(0, |b| u64::from(b - b'0'));
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(digit))
            .ok_or(DecimalError::TooBig)?;
    }
    Ok(value)
}

fn grouped_by_thousands(whole: &str) -> bool {
    match whole.split_once(',') {
        None => true,
        Some((first, rest)) => {
            (1..=3).contains(&first.len())
                && !first.starts_with('0')
                && rest.split(',').all(|group| group.len() == 3)
        }
    }
}
