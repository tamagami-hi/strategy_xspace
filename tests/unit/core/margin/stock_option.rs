use crate::backtest::support::sessions;
use crate::clock::unix_second;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::exposure::holding::Holding;
use crate::margin::at::{Asked, MarginAt, margin_at};
use crate::margin::position::Position;
use crate::margin::store::{Store, held, of_underlying};
use crate::margin::support::{LOT, MONTHLY};
use crate::span::name::Kind;
use crate::span::support::{CONTRACT_ELM, DAY, call, edited};
use crate::tables::InstrumentKind;
use time::macros::time;

const M_AND_M_STRIKE: i64 = 360_000;

const M_AND_M_OPTIONS: &str = "<oopPf><pfId>6</pfId><pfCode>M&amp;M</pfCode>\
<exercise>EURO</exercise><currency>INR</currency><cvf>1.00</cvf>\n\
<undPf><exch>NSE</exch><pfId>4</pfId><pfCode>M&amp;M</pfCode><pfType>PHY</pfType>\
<s>B</s><i>1.000000</i></undPf>\n\
<series><pe>20261123</pe><v>0.30000</v><setlDate>20261123</setlDate><cvf>1.00</cvf>\
<sc>1.00000</sc><scanRate><r>1</r><priceScan>600.00</priceScan><volScan>0.10</volScan>\
</scanRate>\n\
<opt><cId>1</cId><o>C</o><k>3600.00</k><p>80.00</p><d>0.52000000</d><v>0.3000</v>\
<ra><r>1</r><a>-20.00</a><a>25.00</a><a>-170.00</a><a>-160.00</a><a>60.00</a><a>70.00</a>\
<a>-370.00</a><a>-365.00</a><a>78.00</a><a>79.00</a><a>-560.00</a><a>-555.00</a>\
<a>80.00</a><a>80.00</a><a>-400.00</a><a>24.00</a><d>0.5100</d></ra></opt>\n\
</series>\n\
</oopPf>\n\
<oopPf><pfId>3</pfId><pfCode>NIFTY</pfCode>";

const M_AND_M_LINK: &str = "<pfLink><exch>NSE</exch><pfId>5</pfId><pfCode>M&amp;M</pfCode>\
<pfType>FUT</pfType><sc>1.00000</sc><cmbMeth>NONE</cmbMeth><applyBasisRisk>0</applyBasisRisk>\
</pfLink>";

const M_AND_M_OPTION_LINK: &str = "\n<pfLink><exch>NSE</exch><pfId>6</pfId>\
<pfCode>M&amp;M</pfCode><pfType>OOP</pfType><sc>1.00000</sc><cmbMeth>NONE</cmbMeth>\
<applyBasisRisk>0</applyBasisRisk></pfLink>";

fn with_m_and_m_options() -> String {
    let text = edited(
        "<oopPf><pfId>3</pfId><pfCode>NIFTY</pfCode>",
        M_AND_M_OPTIONS,
    );
    let linked = format!("{M_AND_M_LINK}{M_AND_M_OPTION_LINK}");
    assert!(text.contains(M_AND_M_LINK));
    text.replacen(M_AND_M_LINK, &linked, 1)
}

fn sold_m_and_m_call() -> crate::results::trades::Trade {
    let entry = (DAY, time!(09:20), 8_000);
    let call = held(1, call(MONTHLY, M_AND_M_STRIKE), -LOT, entry, None);
    of_underlying(call, "M&M")
}

fn margin_at_ten(store: &Store, trade: crate::results::trades::Trade) -> MarginAt {
    let (folder, sessions, trades) = (store.folder(), sessions(), [trade]);
    let asked = Asked {
        kind: UnderlyingKind::Stock,
        trades: &trades,
        date: DAY,
        second: unix_second(DAY, time!(10:00)),
        exchange: Exchange::Nse,
        sessions: &sessions,
        holidays: &[],
        folder: &folder,
    };
    margin_at(&asked).unwrap()
}

#[test]
fn a_stock_run_s_option_is_held_and_margined_as_a_stock_s_option() {
    let trade = sold_m_and_m_call();
    let holding = Holding::of(&trade, UnderlyingKind::Stock).unwrap();
    assert_eq!(holding.instrument(), InstrumentKind::StockOption);
    let position = Position::of(&trade, UnderlyingKind::Stock).unwrap();
    assert_eq!(position.kind, UnderlyingKind::Stock);
    assert_eq!(position.instrument(), InstrumentKind::StockOption);
    assert_eq!(position.exchange(), Some(Exchange::Nse));
    assert!(position.is_stock_derivative());
    let nifty = of_underlying(trade, "NIFTY");
    let nifty = Position::of(&nifty, UnderlyingKind::Index).unwrap();
    assert_eq!(nifty.instrument(), InstrumentKind::IndexOption);
}

#[test]
fn a_stock_option_s_margin_reads_its_own_span_contract() {
    let store = Store::new();
    let evening = "2026-11-03T22:26";
    let text = with_m_and_m_options();
    store.span_of(DAY, Kind::BeginOfDay, "202611032225", evening, &text);
    store.contract_elm(DAY, CONTRACT_ELM);
    store.stock_elm(DAY);
    let margin = margin_at_ten(&store, sold_m_and_m_call());
    let said: Vec<String> = margin.unknown.iter().map(ToString::to_string).collect();
    assert!(margin.span.is_some_and(|span| span > 0), "{said:?}");
    assert!(
        !said.iter().any(|unknown| unknown.starts_with("no_file")),
        "{said:?}"
    );
    assert!(
        !said
            .iter()
            .any(|unknown| unknown.starts_with("contract_missing")),
        "{said:?}"
    );
    assert!(!margin.files.is_empty());
}
