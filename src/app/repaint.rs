use std::time::Duration;

pub(super) fn delay(
    transitions: [f32; 3],
    fast_animation: bool,
    halo: bool,
    polling: bool,
) -> Duration {
    // Les deux extrémités sont stables, y compris le capot fermé à zéro.
    if fast_animation || transitions.into_iter().any(|t| t > 0.0 && t < 1.0) {
        Duration::from_millis(16)
    } else if halo {
        Duration::from_millis(33)
    } else if polling {
        Duration::from_millis(250)
    } else {
        // Les clics réveillent egui directement. Le réseau et le taux expirent sans clic.
        Duration::from_secs(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_settled_switch_combinations_allow_idle() {
        for cover in [0.0, 1.0] {
            for pin in [0.0, 1.0] {
                for sound in [0.0, 1.0] {
                    let idle = delay([cover, pin, sound], false, false, false);
                    assert_eq!(idle, Duration::from_secs(1));
                }
            }
        }
    }

    #[test]
    fn transitions_and_other_animations_take_priority() {
        for index in 0..3 {
            let mut values = [0.0; 3];
            values[index] = 0.5;
            assert_eq!(delay(values, false, true, true).as_millis(), 16);
        }
        assert_eq!(delay([0.0; 3], true, true, true).as_millis(), 16);
        assert_eq!(delay([0.0; 3], false, true, true).as_millis(), 33);
        assert_eq!(delay([0.0; 3], false, false, true).as_millis(), 250);
    }
}
