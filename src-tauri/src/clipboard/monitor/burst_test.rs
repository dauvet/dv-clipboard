use super::*;
use std::{ptr::null, thread, time::Instant};
use windows_sys::Win32::System::StationsAndDesktops::*;
use windows_sys::core::w;

#[test]
fn queued_text_survives_a_busy_database() {
    let dir = std::env::temp_dir().join(format!("dv-queue-test-{}", std::process::id()));
    let db = Arc::new(Database::init(dir.clone()).unwrap());
    let (tx, rx) = sync_channel(16);
    let blocked = db.conn.lock().unwrap();
    let store = db.clone();
    let writer = thread::spawn(move || persist_captures(&store, rx, || {}));
    let expected: Vec<_> = (0..60).map(|i| format!("Đợt sao chép {i:03}")).collect();
    let send = |index: usize| {
        tx.send(Capture {
            sequence: Some(index as i64 + 1),
            source: Some("notepad.exe".into()),
            payload: Payload::Text(expected[index].clone()),
        })
        .unwrap();
    };
    for i in 0..8 {
        send(i);
    }
    drop(blocked);
    for i in 8..expected.len() {
        send(i);
    }
    drop(tx);
    writer.join().unwrap();
    let conn = db.conn.lock().unwrap();
    let actual: Vec<String> = conn
        .prepare("SELECT content_text FROM clipboard_records ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(actual, expected);
    drop(conn);
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "run alone in a dedicated test process; creates a private Windows window station"]
fn windows_burst_reaches_sqlite_in_order() {
    // The clipboard belongs to a window station. Never write until both isolation steps succeed.
    let name: Vec<_> = format!("DVClipboardTest-{}\0", std::process::id())
        .encode_utf16()
        .collect();
    let desktop = unsafe {
        let access = windows_sys::Win32::Foundation::GENERIC_ALL;
        let station = CreateWindowStationW(name.as_ptr(), 0, access, null());
        assert!(!station.is_null(), "{}", std::io::Error::last_os_error());
        assert_ne!(SetProcessWindowStation(station), 0);
        let desktop = CreateDesktopW(w!("Default"), null(), null(), 0, access, null());
        assert!(!desktop.is_null());
        assert_ne!(SetThreadDesktop(desktop), 0);
        desktop as usize
    };

    let dir = std::env::temp_dir().join(format!("dv-burst-{}", std::process::id()));
    let db = Arc::new(Database::init(dir).unwrap());
    let (tx, rx) = sync_channel(16);
    let (updated, changes) = std::sync::mpsc::channel();
    let store = db.clone();
    thread::spawn(move || {
        persist_captures(&store, rx, || {
            let _ = updated.send(());
        })
    });
    thread::spawn(move || {
        assert_ne!(unsafe { SetThreadDesktop(desktop as HDESK) }, 0);
        watch_windows(&Mutex::new(None), &IgnoredApps(Mutex::new(vec![])), tx);
    });

    let mut clipboard = arboard::Clipboard::new().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        clipboard.set_text("ready").unwrap();
        if changes.recv_timeout(Duration::from_millis(100)).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline, "listener did not become ready");
    }

    let expected: Vec<_> = (0..60).map(|i| format!("Đợt sao chép {i:03}")).collect();
    let mut blocked_db = Some(db.conn.lock().unwrap());
    for (i, text) in expected.iter().enumerate() {
        if i == 8 {
            drop(blocked_db.take());
        }
        clipboard.set_text(text.clone()).unwrap();
        thread::sleep(Duration::from_millis(25));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let actual = {
            let conn = db.conn.lock().unwrap();
            let mut stmt = conn.prepare("SELECT content_text FROM clipboard_records WHERE content_text != 'ready' ORDER BY id").unwrap();
            stmt.query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        if actual.len() == expected.len() || Instant::now() >= deadline {
            assert_eq!(actual, expected);
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
}
