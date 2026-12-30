//! Cities for the world clocks, from the east to the west, with what Windows calls their time zone.
pub const ALL: [(&str, &str); 42] = [
    ("Auckland", "New Zealand Standard Time"),
    ("Sydney", "AUS Eastern Standard Time"),
    ("Tokyo", "Tokyo Standard Time"),
    ("Seoul", "Korea Standard Time"),
    ("Beijing", "China Standard Time"),
    ("Hong Kong", "China Standard Time"),
    ("Manila", "Singapore Standard Time"),
    ("Singapore", "Singapore Standard Time"),
    ("Jakarta", "SE Asia Standard Time"),
    ("Bangkok", "SE Asia Standard Time"),
    ("Dhaka", "Bangladesh Standard Time"),
    ("Kathmandu", "Nepal Standard Time"),
    ("Kolkata", "India Standard Time"),
    ("Delhi", "India Standard Time"),
    ("Karachi", "Pakistan Standard Time"),
    ("Dubai", "Arabian Standard Time"),
    ("Riyadh", "Arab Standard Time"),
    ("Moscow", "Russian Standard Time"),
    ("Istanbul", "Turkey Standard Time"),
    ("Nairobi", "E. Africa Standard Time"),
    ("Cairo", "Egypt Standard Time"),
    ("Kyiv", "FLE Standard Time"),
    ("Johannesburg", "South Africa Standard Time"),
    ("Warsaw", "Central European Standard Time"),
    ("Berlin", "W. Europe Standard Time"),
    ("Rome", "W. Europe Standard Time"),
    ("Paris", "Romance Standard Time"),
    ("Madrid", "Romance Standard Time"),
    ("Lagos", "W. Central Africa Standard Time"),
    ("London", "GMT Standard Time"),
    ("Lisbon", "GMT Standard Time"),
    ("Reykjavik", "Greenwich Standard Time"),
    ("São Paulo", "E. South America Standard Time"),
    ("Buenos Aires", "Argentina Standard Time"),
    ("New York", "Eastern Standard Time"),
    ("Toronto", "Eastern Standard Time"),
    ("Chicago", "Central Standard Time"),
    ("Mexico City", "Central Standard Time (Mexico)"),
    ("Denver", "Mountain Standard Time"),
    ("Los Angeles", "Pacific Standard Time"),
    ("Vancouver", "Pacific Standard Time"),
    ("Honolulu", "Hawaiian Standard Time"),
];
/// More than these find no room.
pub const MOST: usize = 6;
pub const USUAL: [&str; 4] = ["Tokyo", "London", "New York", "Los Angeles"];

pub fn zone(city: &str) -> Option<&'static str> {
    ALL.iter().find(|c| c.0 == city).map(|c| c.1)
}
/// Chosen or not any more. They stay in the order of the list.
pub fn toggle(of: &mut Vec<String>, city: &str) {
    if of.iter().any(|c| c == city) {
        of.retain(|c| c != city);
    } else if of.len() < MOST {
        of.push(city.into());
    }
    repair(of);
}
pub fn repair(of: &mut Vec<String>) {
    let had = std::mem::take(of);
    *of = ALL.iter().filter(|c| had.iter().any(|h| h == c.0)).map(|c| c.0.to_string()).take(MOST).collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cities_come_and_go_in_their_order() {
        let mut v = vec!["London".to_string(), "Nowhere".into()];
        toggle(&mut v, "Tokyo");
        assert_eq!(v, ["Tokyo", "London"]);
        toggle(&mut v, "London");
        assert_eq!(v, ["Tokyo"]);
        ALL.iter().skip(5).for_each(|c| toggle(&mut v, c.0));
        assert_eq!(v.len(), MOST);
        assert!(USUAL.iter().all(|c| zone(c).is_some()));
    }
}
