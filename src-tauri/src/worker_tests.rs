use super::*;
const FIRST: &str = "GPU-00000000-0000-0000-0000-000000000001";
const SECOND: &str = "GPU-00000000-0000-0000-0000-000000000002";
fn group() -> Config {
    let mut config = Config {
        gpu: FIRST.into(),
        threads: 3,
        ..Default::default()
    };
    config.devices.hybrid = true;
    config.devices.extra.push(SECOND.into());
    config.devices.caps.insert(SECOND.into(), 50);
    config
}
fn cards() -> [Gpu; 2] {
    [0, 1].map(|index| Gpu {
        index,
        uuid: if index == 0 { FIRST } else { SECOND }.into(),
        compute: "8.9".into(),
        name: "Test GPU".into(),
        temp: Some(55 + index),
        watts: Some(100.0 + f64::from(index)),
        ..Default::default()
    })
}
#[test]
fn group_health() {
    let mut g = cards();
    let mut c = group();
    assert!(selected(&g[..1], Duration::ZERO, &c).is_err());
    let stale = Duration::from_secs(8);
    let error = selected(&g, stale, &c).unwrap_err();
    assert!(error.downcast_ref::<Fault>().is_none());
    g.swap(0, 1);
    assert_eq!(
        selected(&g, Duration::from_millis(7999), &c).unwrap()[1].uuid,
        SECOND
    );
    g[0].temp = Some(c.limit);
    assert!(selected(&g, Duration::ZERO, &c).is_err());
    g[0].temp = None;
    assert!(selected(&g, Duration::ZERO, &c).is_err());
    c.devices.hybrid = false;
    let mut live = Live::default();
    live.begin(&c).unwrap();
    assert_eq!(live.workers.len(), 2);
    assert_eq!(c.node_threads(), 0);
    c.cpu = true;
    assert_eq!(c.gpu_ids().count(), 0);
    assert!(selected(&[], stale, &c).unwrap().is_empty());
}
#[derive(Default)]
struct TestGate(u32);
impl Control for TestGate {
    fn set(&mut self, load: u32) -> Result<()> {
        self.0 = load;
        Ok(())
    }
}
#[test]
#[cfg(target_os = "macos")]
fn hybrid_metal_smart_load_and_sync_loss() {
    let mut c = Config {
        gpu: platform::METAL_ID.into(),
        threads: 2,
        load: 75,
        ..Default::default()
    };
    c.devices.hybrid = true;
    c.smart.enabled = true;
    platform::validate_device(&c).unwrap();
    assert_eq!(c.node_threads(), 2);
    let mut live = Live::default();
    live.begin(&c).unwrap();
    let mut gates = [TestGate(0), TestGate(0)];
    let mut controller = crate::smart::Controller::default();
    let now = Instant::now();
    for (idle, temp, load) in [(None, 55, 50), (Some(180), 55, 75), (Some(1), 75, 25)] {
        let decision = controller.decide(&c.smart, c.load, c.limit, temp, idle, now);
        live.workers[0].load = c.threads;
        live.workers[1].load = decision.load;
        let ready = || Sync {
            height: 1,
            target: 1,
            peers: 1,
            verified: true,
            syncing: false,
        };
        tick(&mut live, &mut gates, ready()).unwrap();
        assert_eq!(gates.each_ref().map(|g| g.0), [2, load]);
        assert_eq!(live.rate, None);
        live.output("MFC_HASHRATE threads=2 hps=100", "cpu");
        live.output(
            &format!("MFC_METAL_HASHRATE load={load} hps=200"),
            platform::METAL_ID,
        );
        tick(&mut live, &mut gates, ready()).unwrap();
        assert_eq!(live.rate, Some(300));
    }
    tick(&mut live, &mut gates, Sync::default()).unwrap();
    assert_eq!(gates.each_ref().map(|g| g.0), [0, 0]);
    assert_eq!(live.rate, None);
}
#[test]
fn hybrid_rates_history_and_sync() {
    let c = group();
    let mut live = Live::default();
    live.begin(&c).unwrap();
    let mut gates = [TestGate(0), TestGate(0), TestGate(0)];
    let ready = || Sync {
        height: 1,
        target: 1,
        peers: 1,
        syncing: false,
        verified: true,
    };
    for (w, v) in live.workers.iter_mut().zip([3, 75, 50]) {
        w.load = v;
    }
    tick(&mut live, &mut gates, ready()).unwrap();
    assert_eq!(gates.each_ref().map(|g| g.0), [3, 75, 50]);
    live.output("MFC_HASHRATE threads=3 hps=100", "cpu");
    live.output("MFC_CUDA_HASHRATE load=75 hps=200", FIRST);
    live.output("MFC_CUDA_HASHRATE load=75 hps=300", SECOND);
    tick(&mut live, &mut gates, ready()).unwrap();
    assert_eq!(live.rate, None);
    assert_eq!(live.workers[0].rate, Some(100));
    live.output("MFC_CUDA_HASHRATE load=50 hps=300", SECOND);
    let marker = format!("MFC_BLOCK_FOUND height=632701 hash=0x{}", "cd".repeat(32));
    assert_eq!(live.output(&marker, FIRST), None);
    assert_eq!(live.output(&marker, "cpu"), Some(632701));
    live.output("Successfully mined block on top of: 0x0", "cpu");
    tick(&mut live, &mut gates, ready()).unwrap();
    assert_eq!((live.rate, live.blocks), (Some(600), 1));
    let mut db = crate::storage::Store::open(Path::new(":memory:")).unwrap();
    db.save(&c).unwrap();
    assert!(db.config().unwrap() == c);
    let devices = cards();
    let id = db.start(&c, &devices).unwrap();
    for _ in 0..2 {
        db.sample_devices(id, live.rate, &devices, live.blocks, &live.workers, None)
            .unwrap();
    }
    let history = db.history().unwrap();
    let row = &history["rows"][0];
    assert_eq!(row["rate"], 600);
    assert_eq!(row["devices"].as_array().unwrap().len(), 3);
    assert_eq!(row["peak"], 56);
    assert_eq!(history["sensors"][0]["watts"], 201.0);
    live.workers[1].sample.as_mut().unwrap().2 -= Duration::from_secs(13);
    tick(&mut live, &mut gates, ready()).unwrap();
    assert_eq!(live.rate, None);
    assert_eq!(live.phase, Phase::Starting);
    tick(&mut live, &mut gates, Sync::default()).unwrap();
    assert_eq!(gates.each_ref().map(|g| g.0), [0, 0, 0]);
    assert!(live.workers.iter().all(|w| w.rate.is_none()));
}
#[test]
fn second_gpu_exit_and_group_shutdown() {
    struct Fake(bool);
    impl Worker for Fake {
        fn alive(&mut self) -> Result<bool> {
            Ok(self.0)
        }
        fn shutdown(&mut self, _: bool) {
            self.0 = false
        }
    }
    let mut node = Fake(true);
    let mut cuda = [Fake(true), Fake(false)];
    assert!(check_workers(&mut node, &mut cuda).is_err());
    stop_workers(&mut node, &mut cuda, true);
    assert!(!node.0 && cuda.iter().all(|c| !c.0));
}
