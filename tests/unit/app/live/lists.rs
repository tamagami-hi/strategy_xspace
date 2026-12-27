use super::*;
use axum::Router;
use axum::extract::Path as Of;
use axum::http::StatusCode;
use axum::routing::get;
use time::macros::date;

pub(crate) const HEADER: &str = "instrument_token,exchange_token,tradingsymbol,name,last_price,\
expiry,strike,tick_size,lot_size,instrument_type,segment,exchange";
const TODAY: Date = date!(2026 - 12 - 28);

pub(crate) fn nse() -> String {
    format!(
        "{HEADER}\n256265,1,NIFTY 50,NIFTY 50,0,,0,0,0,EQ,INDICES,NSE\n\
         264969,1,INDIA VIX,INDIA VIX,0,,0,0,0,EQ,INDICES,NSE\n"
    )
}

pub(crate) fn nfo(strikes: &[i64]) -> String {
    let rows = strikes.iter().flat_map(|strike| {
        [(0, "CE"), (1, "PE")].map(|(side, kind)| {
            let (token, rupees) = (leg_token(*strike, side), strike / 100);
            format!("{token},1,N,NIFTY,0,2026-12-29,{rupees},0.05,65,{kind},NFO-OPT,NFO\n")
        })
    });
    format!("{HEADER}\n{}", rows.collect::<String>())
}

pub(crate) fn bfo() -> String {
    format!("{HEADER}\n7,1,S,SENSEX,0,2026-12-31,80000,0.05,20,CE,BFO-OPT,BFO\n")
}

pub(crate) fn leg_token(strike: i64, side: usize) -> u32 {
    (strike / 100) as u32 * 512 + side as u32 * 256 + 2
}

pub(crate) fn write(folder: &Path, today: Date, lists: &[(&str, String)]) {
    let day = folder.join(today.to_string());
    std::fs::create_dir_all(&day).unwrap();
    for (list, text) in lists {
        std::fs::write(day.join(format!("{list}.csv")), text).unwrap();
    }
}

async fn served(status: u16, body: String) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let answer = move |Of(list): Of<String>| async move {
        let status = StatusCode::from_u16(status).unwrap();
        (status, if list == "NFO" { body } else { String::new() })
    };
    let app = Router::new().route("/instruments/{list}", get(answer));
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{addr}/instruments")
}

fn client() -> Client {
    crate::live::token::client().unwrap()
}

#[tokio::test]
async fn the_lists_of_the_day_are_read_as_they_come_and_never_another_days() {
    let folder = tempfile::tempdir().unwrap();
    let mut read = Read::default();
    write(
        folder.path(),
        date!(2026 - 12 - 24),
        &[("NFO", nfo(&[2_450_000]))],
    );
    let refused = read.from_the_folder(folder.path(), TODAY).await;
    assert_eq!(refused.len(), 3);
    assert!(
        refused
            .iter()
            .all(|error| matches!(error, NoList::NotThere(_)))
    );
    assert!(read.is_empty());
    write(
        folder.path(),
        TODAY,
        &[("NFO", nfo(&[2_450_000])), ("NSE", nse())],
    );
    let refused = read.from_the_folder(folder.path(), TODAY).await;
    assert_eq!(refused.len(), 1);
    assert_eq!(read.missing(), ["BFO"]);
    let nifty = read.whole().of("NIFTY", TODAY).unwrap();
    assert_eq!((nifty.index, nifty.strikes.len()), (256_265, 1));
}

#[tokio::test]
async fn a_list_that_cannot_be_read_stays_missing_and_is_named() {
    let folder = tempfile::tempdir().unwrap();
    write(folder.path(), TODAY, &[("NSE", "odd\n1\n".to_string())]);
    let mut read = Read::default();
    let refused = read.from_the_folder(folder.path(), TODAY).await;
    assert!(
        refused
            .iter()
            .any(|error| matches!(error, NoList::Refused(_)))
    );
    assert!(read.missing().contains(&"NSE"));
}

#[tokio::test]
async fn a_missing_list_is_downloaded_into_memory() {
    let url = served(200, nfo(&[2_450_000, 2_455_000])).await;
    let mut read = Read::default();
    read.download(&client(), &url, "NFO").await.unwrap();
    assert_eq!(read.missing(), ["NSE", "BFO"]);
    let refused = read.download(&client(), &url, "NSE").await;
    assert!(matches!(refused, Err(NoList::Refused(_))));
}

#[tokio::test]
async fn a_download_that_is_refused_not_answered_or_endless_gives_no_list() {
    let endless = "x".repeat(MOST_LIST_BYTES + 1);
    let given = [
        (served(503, String::new()).await, "refused"),
        ("http://127.0.0.1:9/instruments".to_string(), "no answer"),
        (served(200, endless).await, "it does not end"),
    ];
    for (url, expected) in given {
        let mut read = Read::default();
        match read.download(&client(), &url, "NFO").await {
            Err(NoList::NotDownloaded("NFO", why)) => assert_eq!(why, expected),
            other => panic!("{expected}: {other:?}"),
        }
        assert!(read.is_empty());
    }
}

#[tokio::test]
async fn a_file_that_could_not_be_read_is_read_again_only_when_it_is_another() {
    let folder = tempfile::tempdir().unwrap();
    let mut read = Read::default();
    write(folder.path(), TODAY, &[("NSE", "odd\n1\n".to_string())]);
    let new = |refused: &[NoList]| refused.iter().filter(|error| error.is_new()).count();
    assert_eq!(new(&read.from_the_folder(folder.path(), TODAY).await), 1);
    let again = read.from_the_folder(folder.path(), TODAY).await;
    assert_eq!((again.len(), new(&again)), (3, 0));
    write(folder.path(), TODAY, &[("NSE", nse())]);
    read.from_the_folder(folder.path(), TODAY).await;
    assert_eq!(read.missing(), ["NFO", "BFO"]);
}
