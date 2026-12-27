use super::*;
use time::macros::date;

const HEADER: &str = "instrument_token,exchange_token,tradingsymbol,name,last_price,expiry,\
strike,tick_size,lot_size,instrument_type,segment,exchange";
const TODAY: Date = date!(2026 - 12 - 28);

fn option(token: u32, name: &str, expiry: &str, strike: &str, kind: &str) -> String {
    format!("{token},1,{name}26D,{name},0,{expiry},{strike},0.05,65,{kind},NFO-OPT,NFO")
}

fn listed(rows: &[String]) -> Vec<u8> {
    format!("{HEADER}\n{}\n", rows.join("\n")).into_bytes()
}

fn spots() -> Lists {
    let index =
        |token: u32, symbol: &str| format!("{token},1,{symbol},{symbol},0,,0,0,0,EQ,INDICES,NSE");
    let rows = [
        index(256_265, "NIFTY 50"),
        index(264_969, "INDIA VIX"),
        "738561,2885,RELIANCE,RELIANCE,0,,0,0.1,1,EQ,NSE,NSE".to_string(),
    ];
    Lists::read("NSE", &listed(&rows)).unwrap()
}

fn options() -> Lists {
    let rows = [
        option(11, "NIFTY", "2026-12-22", "24500", "CE"),
        option(21, "NIFTY", "2026-12-29", "24500", "CE"),
        option(22, "NIFTY", "2026-12-29", "24500", "PE"),
        option(23, "NIFTY", "2026-12-29", "24550.5", "PE"),
        option(31, "NIFTY", "2027-01-05", "24500", "CE"),
        option(41, "NIFTYNXT50", "2026-12-28", "70000", "CE"),
        option(51, "RELIANCE", "2026-12-28", "oops", "CE"),
        "61,1,NIFTY26DECFUT,NIFTY,0,2026-12-29,0,0.1,65,FUT,NFO-FUT,NFO".to_string(),
    ];
    Lists::read("NFO", &listed(&rows)).unwrap()
}

#[test]
fn an_index_has_its_token_and_the_two_sides_of_each_strike_of_the_nearest_expiry() {
    let lists = spots().with(options());
    let nifty = lists.of("NIFTY", TODAY).unwrap();
    assert_eq!(
        (nifty.index, nifty.expiry),
        (256_265, date!(2026 - 12 - 29))
    );
    let strikes = BTreeMap::from([
        (2_450_000, [Some(21), Some(22)]),
        (2_455_050, [None, Some(23)]),
    ]);
    assert_eq!(nifty.strikes, strikes);
    assert_eq!(lists.vix(), Ok(264_969));
}

#[test]
fn on_its_expiry_day_an_expiry_still_counts_and_the_day_after_the_next_one_does() {
    let lists = spots().with(options());
    let expiry = |today| lists.of("NIFTY", today).unwrap().expiry;
    assert_eq!(expiry(date!(2026 - 12 - 29)), date!(2026 - 12 - 29));
    assert_eq!(expiry(date!(2026 - 12 - 30)), date!(2027 - 01 - 05));
    let gone = lists.of("NIFTY", date!(2027 - 01 - 06));
    assert_eq!(gone, Err(ListError::NoOptions("NIFTY".to_string())));
}

#[test]
fn an_index_that_the_lists_do_not_name_is_refused_by_name() {
    let lists = spots().with(options());
    let no_index = |name: &str| Err(ListError::NoIndex(name.to_string()));
    assert_eq!(lists.of("BANKNIFTY", TODAY), no_index("BANKNIFTY"));
    assert_eq!(lists.of("RELIANCE", TODAY), no_index("RELIANCE"));
    assert_eq!(
        options().vix(),
        Err(ListError::NoIndex("INDIA VIX".to_string()))
    );
    let sensex = lists.of("SENSEX", TODAY);
    assert_eq!(sensex, Err(ListError::NoOptions("SENSEX".to_string())));
    assert_eq!(
        (lists.index("SENSEX"), lists.index("BANKEX")),
        (Ok(265), Ok(274_441))
    );
}

#[test]
fn a_list_that_cannot_be_read_names_itself_and_the_place() {
    let odd = listed(&[
        option(21, "NIFTY", "2026-12-29", "24500", "CE"),
        option(22, "NIFTY", "29-12-2026", "24500", "PE"),
    ]);
    let refused = ListError::BadCell {
        list: "NFO",
        line: 3,
        column: "expiry",
    };
    assert_eq!(Lists::read("NFO", &odd), Err(refused));
    for strike in ["0", "-5", "NaN", ""] {
        let odd = listed(&[option(21, "NIFTY", "2026-12-29", strike, "CE")]);
        let refused = Lists::read("NFO", &odd).unwrap_err();
        assert!(
            refused.to_string().contains("strike"),
            "{strike}: {refused}"
        );
    }
    let answer = b"<html>,try,again\n";
    let refused = Lists::read("NSE", answer);
    assert_eq!(refused, Err(ListError::NoColumn("NSE", "instrument_token")));
    let torn = format!("{HEADER}\n1,2,3\n");
    let refused = Lists::read("BFO", torn.as_bytes()).unwrap_err();
    assert!(matches!(refused, ListError::Unread("BFO", _)), "{refused}");
}

#[test]
fn three_lists_are_wanted_and_each_index_knows_its_own() {
    assert_eq!(lists_wanted(), ["NSE", "NFO", "BFO"]);
    assert_eq!(list_of("NIFTY"), Some("NFO"));
    assert_eq!(list_of("SENSEX"), Some("BFO"));
}
