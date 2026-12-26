use super::*;
use crate::whatif::average::Moment;
use crate::whatif::cut::cut;
use crate::whatif::cut::tests::{FORWARD, exact, moment, smile};
use crate::whatif::form::{Dial, Key, Shape};
use crate::whatif::growth::tests::growth;
use crate::whatif::rules::{Ahead, Alone};

pub(crate) struct OneRule {
    pub shape: Shape,
    pub bent: bool,
}

impl Dialled for OneRule {
    fn shape(&self) -> Shape {
        self.shape
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        let drift = match key.way {
            Way::Fall => 0.12,
            Way::Rise => -0.05,
        };
        Some(Alone {
            time: 0.0,
            drift,
            bend: self.bent.then(|| growth(0.35)),
        })
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        Some(match key.way {
            Way::Fall => Dial::CalmAndNervous {
                vix_limit: 10.0,
                calm: 0.7,
                nervous: 1.4,
            },
            Way::Rise => Dial::GrowsWithTheMove {
                level: 0.8,
                growth: 0.3,
            },
        })
    }
}

#[test]
fn the_height_along_a_path_is_what_the_rule_tells_at_the_money() {
    let start = moment();
    let then = cut(&exact(FORWARD, start, smile), start).unwrap();
    for (shape, bent) in [
        (Shape::Slope, false),
        (Shape::Slope, true),
        (Shape::Height, false),
        (Shape::Height, true),
    ] {
        let rule = OneRule { shape, bent };
        for (tau, index) in [(1.5, 24_700.0), (1.1, 25_260.0), (0.7, 24_990.0)] {
            let to = Moment {
                tau,
                index,
                ..start
            };
            let ahead = Ahead::new(&then, to);
            let place = (Group::OneLeft, Way::of(start.index, index));
            let usual_days = ahead.usual_days();
            let told = Told::after(45.0, &rule, place, 13.0, (start.tau, tau)).unwrap();
            let asked = rule_after(45.0, &rule, place, (13.0, usual_days)).unwrap();
            let expected = ahead.sigma(ahead.strike_at(0.0), asked).unwrap();
            let found = told.height(then.height, then.tilt, ahead.movement());
            let off = (found / expected - 1.0).abs();
            assert!(off < 1e-9, "{shape:?} {bent} {tau}: {found} {expected}");
        }
    }
}

#[test]
fn a_blend_leans_on_the_smile_s_own_tilt() {
    let rule = OneRule {
        shape: Shape::Blend,
        bent: false,
    };
    let told = Told::after(45.0, &rule, (Group::OneLeft, Way::Fall), 13.0, (1.6, 1.2)).unwrap();
    let movement = -0.004;
    let place = movement / 1.2_f64.sqrt();
    let expected = (0.0075 - 1.4 * 0.09 * place) * (0.12 * 0.4_f64).exp();
    assert!((told.height(0.0075, -0.09, movement) - expected).abs() < 1e-12);
    assert!((told.grown() - (0.12 * 0.4_f64).exp()).abs() < 1e-12);
}
