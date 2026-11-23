use super::name::Kind;
use super::read::read_span;
use super::refusal::Refusal;
use super::support::{BEGIN_OF_DAY, DAY, edited, name_of, read};
use time::macros::date;

fn refusal(from: &str, to: &str) -> Refusal {
    read(&edited(from, to)).unwrap_err()
}

fn modelled(refusal: &Refusal) -> (&'static str, &str, &str) {
    match refusal {
        Refusal::NotModelled {
            what, of, found, ..
        } => (what, of.as_str(), found.as_str()),
        other => panic!("{other}"),
    }
}

#[test]
fn a_short_option_minimum_is_refused() {
    let som = "<somTiers><tier><tn>0</tn><rate><r>1</r><val>0</val>";
    let refused = refusal(som, &som.replace("<val>0<", "<val>1500.00<"));
    assert_eq!(
        modelled(&refused),
        ("the short option minimum", "NIFTY", "1500.00")
    );
}

#[test]
fn a_file_without_a_short_option_minimum_is_refused_and_never_read_as_0() {
    let som = "<somTiers><tier><tn>0</tn><rate><r>1</r><val>0</val></rate></tier></somTiers>";
    assert_eq!(
        refusal(som, ""),
        Refusal::Incomplete("NIFTY".to_string(), "short option minimum")
    );
}

#[test]
fn an_inter_commodity_spread_is_refused() {
    assert_eq!(
        refusal("<spread></spread>", "<spread>1</spread>"),
        Refusal::InterCommodity
    );
}

#[test]
fn a_spread_method_other_than_flat_is_refused() {
    let refused = refusal("<chargeMeth>F<", "<chargeMeth>W<");
    assert_eq!(modelled(&refused), ("a spread's method", "NIFTY", "W"));
}

#[test]
fn a_contract_value_factor_other_than_1_is_refused_wherever_it_is() {
    for from in [
        "<pfCode>NIFTY</pfCode><currency>INR</currency><cvf>1.00<",
        "<v>0.000000</v><cvf>1.00<",
        "<v>0.16</v><cvf>1.00<",
        "<setlDate>20261109</setlDate><cvf>1.00<",
    ] {
        let refused = refusal(from, &from.replace("<cvf>1.00<", "<cvf>2.00<"));
        assert_eq!(
            modelled(&refused),
            ("the contract value factor", "NIFTY", "2.00"),
            "{from}"
        );
    }
}

#[test]
fn a_scaling_factor_other_than_1_is_refused_wherever_it_is() {
    let sc = "<cvf>1.00</cvf><sc>1.00000<";
    for (from, what) in [
        (format!("<v>0.16</v>{sc}"), "the scaling factor"),
        (
            format!("<setlDate>20261109</setlDate>{sc}"),
            "the scaling factor",
        ),
        (
            "<pfType>FUT</pfType><sc>1.00000<".to_string(),
            "a portfolio's scaling factor",
        ),
    ] {
        let refused = refusal(&from, &from.replace("<sc>1.00000<", "<sc>0.50000<"));
        assert_eq!(modelled(&refused), (what, "NIFTY", "0.50000"), "{from}");
    }
}

#[test]
fn a_spread_that_is_not_two_legs_of_its_own_commodity_at_1_to_1_is_refused() {
    let leg = "<pLeg><cc>NIFTY</cc><pe>20261229</pe><rs>B</rs><i>1.000000</i></pLeg></dSpread>";
    let cases = [
        (
            leg.replace("<cc>NIFTY<", "<cc>BANKNIFTY<"),
            "a spread's other commodity",
            "BANKNIFTY",
        ),
        (
            leg.replace("<i>1.000000<", "<i>2.000000<"),
            "a spread leg's ratio",
            "2.000000",
        ),
        (
            leg.replace("<rs>B<", "<rs>A<"),
            "a spread's sides",
            "A and A",
        ),
        ("</dSpread>".to_string(), "a spread's legs", "1"),
    ];
    for (to, what, found) in cases {
        let refused = refusal(leg, &to);
        assert_eq!(modelled(&refused), (what, "NIFTY", found));
    }
}

#[test]
fn a_portfolio_linked_under_another_name_is_refused() {
    let refused = refusal(
        "<pfCode>NIFTY</pfCode><pfType>OOP</pfType><sc>",
        "<pfCode>NIFTYNXT50</pfCode><pfType>OOP</pfType><sc>",
    );
    assert_eq!(
        modelled(&refused),
        ("a portfolio of another name", "NIFTY", "NIFTYNXT50")
    );
}

#[test]
fn a_date_that_disagrees_with_the_name_is_refused() {
    assert_eq!(
        refusal("<date>20261104<", "<date>20261105<"),
        Refusal::Date {
            found: date!(2026 - 11 - 05),
            named: DAY
        }
    );
}

#[test]
fn a_kind_that_disagrees_with_the_name_is_refused_both_ways() {
    let settlement = edited("<isSetl>0<", "<isSetl>1<");
    let kind = |found: &str, named| Refusal::Kind {
        found: found.to_string(),
        named,
    };
    assert_eq!(read(&settlement).unwrap_err(), kind("1", "i1"));
    let named = name_of(DAY, Kind::EndOfDay);
    let refused = read_span(BEGIN_OF_DAY.as_bytes(), named).unwrap_err();
    assert_eq!(refused, kind("0", "s"));
}

#[test]
fn another_file_format_is_refused() {
    let refused = refusal("<fileFormat>4.00<", "<fileFormat>4.50<");
    assert_eq!(modelled(&refused), ("the format", "the file", "4.50"));
}

#[test]
fn a_truncated_file_is_refused_wherever_it_is_cut() {
    let whole = BEGIN_OF_DAY.trim_end();
    for cut in [
        whole.len() - "</spanFile>".len(),
        whole.find("<ccDef>").unwrap(),
        whole.find("<k>25500").unwrap() + 5,
        whole.find("<a>").unwrap() + 1,
    ] {
        let refused = read(&whole[..cut]).unwrap_err();
        assert!(
            matches!(refused, Refusal::Truncated | Refusal::Malformed(_)),
            "{cut}: {refused}"
        );
    }
    assert_eq!(read("").unwrap_err(), Refusal::Missing("file format"));
}

#[test]
fn a_number_that_is_missing_or_is_not_one_is_refused_and_never_read_as_0() {
    let of_nifty = |what| Refusal::Incomplete("a contract of NIFTY".to_string(), what);
    assert_eq!(refusal("<a>95.00</a>", ""), of_nifty("16 scenario losses"));
    assert_eq!(
        refusal("<a>95.00</a>", "<a>95.00</a><a>95.00</a>"),
        of_nifty("16 scenario losses")
    );
    assert_eq!(refusal("<p>200.00</p>", ""), of_nifty("price"));
    assert_eq!(refusal("<d>0.5123</d>", ""), of_nifty("composite delta"));
    assert_eq!(refusal("<o>C</o>", ""), of_nifty("side"));
    assert_eq!(refusal("<k>24000.00</k>", ""), of_nifty("strike"));
    assert_eq!(refusal("<pe>20261123</pe>", ""), of_nifty("expiry"));
    for (from, what) in [
        ("<a>95.00</a>", "a scenario's loss"),
        ("<p>200.00</p>", "a price"),
        ("<k>24000.00</k>", "a strike"),
    ] {
        for bad in ["", "n/a", "1.005"] {
            let (open, close) = (&from[..3], &from[from.len() - 4..]);
            let refused = refusal(from, &format!("{open}{bad}{close}"));
            assert!(
                matches!(&refused, Refusal::Value { what: named, of, .. } if *named == what && of == "NIFTY"),
                "{from} as {bad}: {refused}"
            );
        }
    }
}

#[test]
fn an_underlying_without_a_price_or_a_definition_is_refused() {
    let incomplete = |of: &str, what| Refusal::Incomplete(of.to_string(), what);
    let price = "<p>24000.000000</p>";
    assert_eq!(
        refusal(price, ""),
        incomplete("a contract of NIFTY", "price")
    );
    let definition = BEGIN_OF_DAY.find("<ccDef><cc>M&amp;M").unwrap();
    let end = BEGIN_OF_DAY.find("<interSpreads>").unwrap();
    let without = format!("{}{}", &BEGIN_OF_DAY[..definition], &BEGIN_OF_DAY[end..]);
    assert_eq!(
        read(&without).unwrap_err(),
        incomplete("M&M", "combined commodity")
    );
}

#[test]
fn a_contract_or_a_priority_held_twice_is_refused() {
    let twice = refusal(
        "<o>P</o><k>24000.00</k><p>240.00</p>",
        "<o>C</o><k>24000.00</k><p>240.00</p>",
    );
    assert!(
        matches!(&twice, Refusal::Twice(what) if what.contains("NIFTY") && what.contains("2400000")),
        "{twice}"
    );
    let twice = refusal("<spread>3</spread>", "<spread>1</spread>");
    assert_eq!(twice, Refusal::Twice("NIFTY's spread priority".to_string()));
}

#[test]
fn scan_tiers_that_are_not_one_or_the_day_apart_are_refused() {
    let one =
        "<scanTiers><tier><tn>1</tn><sPe>20261109</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let tiers = Refusal::ScanTiers("NIFTY".to_string());
    let two = |first: &str, second: &str| {
        format!(
            "<scanTiers><tier><tn>1</tn><sPe>20261109</sPe><ePe>{first}</ePe></tier><tier><tn>2</tn><sPe>{second}</sPe><ePe>20261229</ePe></tier></scanTiers>"
        )
    };
    for to in [
        two("20261109", "20261117"),
        two("20261117", "20261123"),
        one.replace("20261229", "20261123"),
        one.replace("20261109", "20261110"),
        "<scanTiers></scanTiers>".to_string(),
    ] {
        assert_eq!(refusal(one, &to), tiers, "{to}");
    }
    let expiring = BEGIN_OF_DAY.replace("<date>20261104<", "<date>20261109<");
    let named = name_of(date!(2026 - 11 - 09), Kind::BeginOfDay);
    assert_eq!(read_span(expiring.as_bytes(), named).unwrap_err(), tiers);
}
