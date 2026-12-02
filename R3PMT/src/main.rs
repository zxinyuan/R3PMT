use std::thread;
use std::time::Duration;

use curve25519_dalek_ng::scalar::Scalar;
use rand::rngs::OsRng;

use r3pmt::crypto::elgamal::{generate_key_share, PublicKeyShare, SecretKeyShare};

const ADDR: &str = "127.0.0.1:7878";
const DEGREE: usize = 1_000;

#[derive(Clone, Copy, Debug)]
struct RunConfig {
    size: usize,
    in_set: bool,
}

impl RunConfig {
    fn parse(args: &[String]) -> Result<Self, String> {
        match args.get(1).map(String::as_str) {
            None | Some("exact") => {}
            Some(other) => return Err(format!("unknown protocol '{other}', expected: exact")),
        }

        let mut positional = Vec::with_capacity(2);
        let mut flags = Vec::new();
        let mut saw_flag = false;
        let mut remaining = args.iter().skip(2);
        while let Some(arg) = remaining.next() {
            if arg.starts_with("--") {
                saw_flag = true;
                if arg != "--pok" && arg != "--round1" {
                    return Err(format!("unknown exact option '{arg}'"));
                }
                flags.push(arg.clone());
                flags.push(
                    remaining
                        .next()
                        .ok_or_else(|| format!("{arg} requires true or false"))?
                        .clone(),
                );
            } else {
                if saw_flag || positional.len() == 2 {
                    return Err(
                        "exact accepts only [degree] [in_set] before --pok/--round1".into(),
                    );
                }
                positional.push(arg.as_str());
            }
        }
        let exact = r3pmt::exact::ProtocolConfig::from_args(&flags)?;
        let degree = match positional.first() {
            Some(raw) => raw
                .parse::<usize>()
                .map_err(|_| "for exact, degree must be a positive integer".to_string())?,
            None => DEGREE,
        };
        if degree == 0 {
            return Err("degree must be greater than zero".into());
        }
        if (exact.pok || !exact.round1) && degree >= r3pmt::exact::MAX_COEFFICIENTS {
            return Err(format!(
                "exact degree must be at most {} when --pok true or --round1 false (degree {degree} requires more than {} coefficients)",
                r3pmt::exact::MAX_COEFFICIENTS - 1,
                r3pmt::exact::MAX_COEFFICIENTS,
            ));
        }
        let in_set = match positional.get(1) {
            Some(raw) => raw
                .parse::<bool>()
                .map_err(|_| "for exact, in_set must be true/false".to_string())?,
            None => true,
        };

        Ok(Self {
            size: degree,
            in_set,
        })
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let config = RunConfig::parse(&args).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });

    let mut rng = OsRng;

    let (sk1, pk1) = generate_key_share(&mut rng);
    let (sk2, pk2) = generate_key_share(&mut rng);
    let pk2_for_target = pk2;
    let pk1_for_monitor = pk1;

    let t_set: Vec<Scalar> = (0..config.size).map(|_| Scalar::random(&mut rng)).collect();
    let m_elmt = if config.in_set {
        t_set[0]
    } else {
        Scalar::random(&mut rng)
    };

    println!("Protocol    = Exact");
    println!(
        "TSet        = [{} uniform random 𝔽_ℓ elements]",
        config.size
    );
    println!(
        "MElmt       = uniform random 𝔽_ℓ element  (in_set={})",
        config.in_set
    );
    println!(
        "Expected    = {}",
        if config.in_set { "MATCH" } else { "NO MATCH" }
    );
    println!();

    run_exact(
        t_set,
        m_elmt,
        sk1,
        pk1,
        pk2_for_target,
        sk2,
        pk1_for_monitor,
        pk2,
        config.size,
    );
}

#[allow(clippy::too_many_arguments)]
fn run_exact(
    t_set: Vec<Scalar>,
    m_elmt: Scalar,
    sk1: SecretKeyShare,
    pk1: PublicKeyShare,
    pk2_for_target: PublicKeyShare,
    sk2: SecretKeyShare,
    pk1_for_monitor: PublicKeyShare,
    pk2: PublicKeyShare,
    set_size: usize,
) {
    let target_handle = thread::spawn(move || {
        let mut target = r3pmt::exact::target::Target::new(t_set, sk1, pk1, pk2_for_target);
        target.run(ADDR, 1).expect("[Target] server error");
        println!("[Target] Final match count: {}", target.state);
    });

    thread::sleep(Duration::from_millis(50));

    let monitor =
        r3pmt::exact::monitor::Monitor::new(m_elmt, sk2, pk1_for_monitor, pk2, set_size);
    monitor.run(ADDR, 1).expect("[Monitor] client error");

    target_handle.join().expect("Target thread panicked");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<RunConfig, String> {
        RunConfig::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }
    #[test]
    fn exact_flags_follow_only_degree_and_query_selection() {
        for args in [
            vec![
                "app", "exact", "32", "false", "--pok", "true", "--round1", "false",
            ],
            vec![
                "app", "exact", "32", "false", "--round1", "true", "--pok", "false",
            ],
        ] {
            let config = parse(&args).unwrap();
            assert_eq!(config.size, 32);
            assert!(!config.in_set);
        }
        assert!(parse(&["app", "exact", "32", "true", "5"]).is_err());
        assert!(parse(&["app", "unknown"]).is_err());
    }
    #[test]
    fn exact_positionals_can_be_omitted_before_flags() {
        let config = parse(&["app", "exact", "--pok", "true", "--round1", "false"]).unwrap();
        assert_eq!(config.size, DEGREE);
        assert!(config.in_set);
        let config = parse(&["app", "exact", "12", "--round1", "true"]).unwrap();
        assert_eq!(config.size, 12);
        assert!(config.in_set);
        assert!(parse(&["app"]).is_ok());
    }
    #[test]
    fn exact_rejects_invalid_and_misspelled_arguments() {
        for args in [
            vec!["app", "exact", "0"],
            vec!["app", "exact", "12", "yes"],
            vec!["app", "exact", "12", "true", "5", "--pok", "true"],
            vec!["app", "exact", "--pok"],
            vec!["app", "exact", "--round1", "yes"],
            vec!["app", "exact", "--pok", "true", "--pok", "false"],
            vec!["app", "exact", "--round1", "true", "--round1", "false"],
            vec!["app", "exact", "--accum-degree", "5"],
            vec!["app", "exact", "--pok", "true", "12"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }
    #[test]
    fn exact_checks_coefficient_limit_before_starting_endpoints() {
        for (pok, round1) in [("true", "true"), ("true", "false"), ("false", "false")] {
            for degree in ["4095", "4096", "5000", "10000", "16383"] {
                assert!(
                    parse(&["app", "exact", degree, "true", "--pok", pok, "--round1", round1])
                        .is_ok()
                );
            }
            for degree in ["16384", "20000", &usize::MAX.to_string()] {
                let error = parse(&[
                    "app", "exact", degree, "true", "--pok", pok, "--round1", round1,
                ])
                .unwrap_err();
                assert!(error.contains("at most 16383"), "{error}");
            }
        }
        // Deployment without proofs does not use the bounded proof/update paths.
        assert!(parse(&["app", "exact", "5000", "--pok", "false", "--round1", "true"]).is_ok());
    }
}
