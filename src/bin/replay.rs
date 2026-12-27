//! Fixed synthetic requests. The driver has no network or URL input.
use std::hint::black_box;
use std::io::{self, Read, Write};
use std::time::Instant;
use wardencore::{Broker, Destination, Mode, Origin, UpdateError};

const ROUTES: [Destination; 4] = [
    Destination::Media,
    Destination::Tracker,
    Destination::Beacon,
    Destination::Manual,
];

fn rules(revision: u64) -> &'static [u8] {
    if revision % 2 == 1 {
        b"tracker\nbeacon\n"
    } else {
        b"tracker\n"
    }
}

fn trace(stepped: bool) -> io::Result<()> {
    let broker = Broker::default();
    let tabs = [
        (1, broker.commit(1, Origin::Journal, Mode::Regular, 0)),
        (2, broker.commit(2, Origin::Journal, Mode::Regular, 0)),
        (3, broker.commit(3, Origin::Studio, Mode::Regular, 1)),
        (4, broker.commit(4, Origin::Studio, Mode::Private, 1)),
    ];
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut input = io::stdin().lock();
    for round in 0..=32 {
        if round != 0 {
            if round % 4 == 0 {
                assert_eq!(
                    broker.install(round, b"tracker\nbeac"),
                    Err(UpdateError::InvalidRules)
                );
            } else {
                broker.install(round, rules(round)).unwrap();
            }
        }
        assert!(broker.pause(2, &tabs[1].1, round % 3 == 1));
        for (tab, document) in &tabs {
            for target in ROUTES {
                let decision = broker.decide(*tab, document, target);
                writeln!(
                    output,
                    "{round} {tab} {target:?} {} {:?} {}",
                    decision.revision.unwrap_or(0),
                    decision.verdict,
                    u8::from(decision.allows()),
                )?;
            }
        }
        output.flush()?;
        if stepped {
            let mut ack = [0];
            input.read_exact(&mut ack)?;
            if ack != [round as u8] {
                return Err(io::Error::other("Invalid round acknowledgement"));
            }
        }
    }
    Ok(())
}

// A batch includes lookup, the decision and, when selected, a periodic update.
// Timings exclude allocation of the documents and the output of the trace.
fn measure(count: usize, update: bool) {
    const BATCH: usize = 4096;
    let broker = Broker::default();
    let documents: Vec<_> = (0..count)
        .map(|index| {
            let origin = if index % 2 == 0 {
                Origin::Journal
            } else {
                Origin::Studio
            };
            broker.commit(index as u64, origin, Mode::Regular, 0)
        })
        .collect();
    broker.install(1, rules(1)).unwrap();
    let mut revision = 1;
    let mut samples = [0_u128; 200];
    for run in 0..samples.len() + 10 {
        let start = Instant::now();
        for index in 0..BATCH {
            if update && index % 256 == 0 {
                revision += 1;
                broker.install(revision, rules(revision)).unwrap();
            }
            let tab = index % count;
            let target = ROUTES[(index / count) % ROUTES.len()];
            let _ = black_box(broker.decide(tab as u64, &documents[tab], target));
        }
        if run >= 10 {
            samples[run - 10] = start.elapsed().as_nanos();
        }
    }
    samples.sort_unstable();
    println!(
        "tabs={count} updates={update} batch={BATCH} p50_ns={:.2} p95_ns={:.2}",
        samples[99] as f64 / BATCH as f64,
        samples[189] as f64 / BATCH as f64
    );
}

// Three regular tabs, before and after fresh document commits. This mode
// gives the private HTTPS controller a fixed, bounded dispatch plan.
fn reference() -> io::Result<()> {
    let broker = Broker::default();
    broker.install(1, rules(1)).unwrap();
    let open = || {
        [
            broker.commit(1, Origin::Journal, Mode::Regular, 0),
            broker.commit(2, Origin::Journal, Mode::Regular, 0),
            broker.commit(3, Origin::Studio, Mode::Regular, 0),
        ]
    };
    let mut tabs = open();
    let mut plan = Vec::with_capacity(72);
    for paused in [false, true, false] {
        assert!(broker.pause(1, &tabs[0], paused));
        for reload in [false, true] {
            if reload {
                tabs = open();
            }
            for (index, document) in tabs.iter().enumerate() {
                for destination in ROUTES {
                    let result = broker.decide(index as u64 + 1, document, destination);
                    assert_eq!(result.revision, Some(1));
                    plan.push(if result.allows() { b'1' } else { b'0' });
                }
            }
        }
    }
    io::stdout().write_all(&plan)
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (None, None) => trace(false),
        (Some(flag), None) if flag == "--step" => trace(true),
        (Some(flag), None) if flag == "--reference" => reference(),
        (Some(flag), None) if flag == "--measure" => {
            for count in [1, 10, 50] {
                measure(count, false);
                measure(count, true);
            }
            Ok(())
        }
        _ => Err(io::Error::other(
            "Expected no arguments, --step, --reference or --measure",
        )),
    }
}
