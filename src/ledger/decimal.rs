pub(super) enum DecimalError {
    NotANumber,
    TooManyPlaces,
    TooBig,
}

pub(super) fn parse(text: &str, places: usize) -> Result<u64, DecimalError> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if fraction.len() > places {
        return Err(DecimalError::TooManyPlaces);
    }
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if (whole.is_empty() && fraction.is_empty()) || !all_digits(whole) || !all_digits(fraction) {
        return Err(DecimalError::NotANumber);
    }
    let mut value = match whole {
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
