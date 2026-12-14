use super::*;
use crate::costs::freeze::{Freeze, Slicing};
use crate::results::json::write_json;

#[test]
fn a_run_without_the_file_is_one_from_before_sim_29() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(BrokerageOrders::read(folder.path()).unwrap(), None);
    let orders = BrokerageOrders {
        fills: BTreeMap::from([
            (
                3,
                Slicing {
                    orders: 2,
                    freeze: Some(Freeze {
                        qty: 1_800,
                        row: 31,
                        verified: false,
                    }),
                },
            ),
            (4, Slicing::UNKNOWN),
        ]),
    };
    write_json(&folder.path().join(BROKERAGE_ORDERS_FILE), &orders).unwrap();
    assert_eq!(BrokerageOrders::read(folder.path()).unwrap(), Some(orders));
}
