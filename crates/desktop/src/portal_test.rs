use futures_util::StreamExt;
use std::{collections::HashMap, path::PathBuf};
use zbus::{ObjectPath, OwnedVariant, Variant};

#[test]
#[ignore = "requires a private dbus-run-session without a desktop portal"]
fn isolated_chooser() {
    assert_eq!(std::env::var("YARIXAMP_TEST_PORTAL").as_deref(), Ok("1"));
    zbus::block_on(async {
        let conn = crate::media::local_bus().unwrap().build().await.unwrap();
        let mut messages = zbus::MessageStream::from(&conn);
        conn.request_name_with_flags(
            "org.freedesktop.portal.Desktop",
            zbus::fdo::RequestNameFlags::DO_NOT_QUEUE,
        )
        .await
        .unwrap();
        let client = std::thread::spawn(|| {
            let dialog = rfd::FileDialog::new;
            assert_eq!(
                dialog().add_filter("Audio", &["flac"]).pick_files(),
                Some(vec![
                    PathBuf::from("/tmp/a b.flac"),
                    PathBuf::from("/tmp/c.flac")
                ])
            );
            assert_eq!(dialog().pick_folder(), Some(PathBuf::from("/tmp")));
            assert_eq!(dialog().save_file(), None);
        });
        for (method, uris) in [
            (
                "OpenFile",
                vec!["file:///tmp/a%20b.flac", "file:///tmp/c.flac"],
            ),
            ("OpenFile", vec!["file:///tmp"]),
            ("SaveFile", vec![]),
        ] {
            let call = loop {
                let message = messages.next().await.unwrap().unwrap();
                if message.header().message_type() == zbus::message::Type::MethodCall {
                    break message;
                }
            };
            let header = call.header();
            assert_eq!(header.member().unwrap().as_str(), method);
            let (_, _, mut options): (String, String, HashMap<String, OwnedVariant>) =
                call.body().deserialize().unwrap();
            if method == "OpenFile" {
                let flag = if uris.len() > 1 {
                    "multiple"
                } else {
                    "directory"
                };
                assert!(bool::try_from(options.remove(flag).unwrap()).unwrap());
            }
            let token = String::try_from(options.remove("handle_token").unwrap()).unwrap();
            let sender = header.sender().unwrap();
            let id = sender.as_str().trim_start_matches(':').replace('.', "_");
            let path = ObjectPath::try_from(format!(
                "/org/freedesktop/portal/desktop/request/{id}/{token}"
            ))
            .unwrap();
            conn.reply(&header, &path).await.unwrap();
            let code = u32::from(uris.is_empty());
            let result = HashMap::from([("uris", Variant::from(uris))]);
            conn.emit_signal(
                Some(sender.as_str()),
                &path,
                "org.freedesktop.portal.Request",
                "Response",
                &(code, result),
            )
            .await
            .unwrap();
        }
        client.join().unwrap();
    });
}
