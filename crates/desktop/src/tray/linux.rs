// StatusNotifierItem and DBusMenu use the user's local session bus, independent of MPRIS.
use super::*;
use futures_util::StreamExt;
use std::{collections::HashMap, sync::Arc};
use zbus::{
    Connection, MatchRule, MessageStream, ObjectPath, Proxy, Variant, block_on, fdo,
    fdo::DBusProxy, message::Type,
};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCH_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/Menu";
type Dispatch = Arc<dyn Fn(Action) + Send + Sync>;
type Props = HashMap<&'static str, Variant<'static>>;
type Layout = (i32, Props, Vec<Variant<'static>>);
type Pixmap = (i32, i32, Vec<u8>);

struct Indicator(Dispatch);
#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Indicator {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &str {
        "yarixamp"
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        "YarixAmp"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        let mut icon = image::load_from_memory(include_bytes!(
            "../../../../assets/macos/AppIcon.appiconset/icon_32x32@1x.png"
        ))
        .expect("bundled tray icon")
        .into_rgba8();
        for p in icon.pixels_mut() {
            p.0.rotate_right(1);
        }
        vec![(icon.width() as i32, icon.height() as i32, icon.into_raw())]
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (&str, Vec<Pixmap>, &str, &str) {
        ("", vec![], "YarixAmp", "")
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'static> {
        ObjectPath::from_static_str(MENU_PATH).unwrap()
    }
    fn activate(&self, _x: i32, _y: i32) {
        (self.0)(Activate);
    }
    fn secondary_activate(&self, _x: i32, _y: i32) {
        (self.0)(Toggle);
    }
    fn context_menu(&self, _x: i32, _y: i32) {
        (self.0)(Show);
    }
}

fn props(id: i32, names: &[&str]) -> fdo::Result<Props> {
    let (key, value) = if id == 0 {
        ("children-display", "submenu")
    } else {
        if !(1..=MENU.len() as i32).contains(&id) {
            return Err(fdo::Error::InvalidArgs("Unknown menu item".into()));
        }
        ("label", MENU[id as usize - 1].1)
    };
    let mut props = Props::new();
    if names.is_empty() || names.contains(&key) {
        props.insert(key, value.into());
    }
    Ok(props)
}
struct Menu(Dispatch);
#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        vec![]
    }
    #[zbus(out_args("revision", "layout"))]
    fn get_layout(&self, parent: i32, depth: i32, names: Vec<&str>) -> fdo::Result<(u32, Layout)> {
        let mut children = vec![];
        if parent == 0 && depth != 0 {
            for id in 1..=MENU.len() as i32 {
                let child: Layout = (id, props(id, &names)?, vec![]);
                children.push(child.into());
            }
        }
        Ok((1, (parent, props(parent, &names)?, children)))
    }
    fn get_group_properties(&self, mut ids: Vec<i32>, names: Vec<&str>) -> Vec<(i32, Props)> {
        if ids.is_empty() {
            ids.extend(0..=MENU.len() as i32);
        }
        ids.into_iter()
            .take(MENU.len() + 1)
            .filter_map(|id| Some((id, props(id, &names).ok()?)))
            .collect()
    }
    fn get_property(&self, id: i32, name: &str) -> fdo::Result<Variant<'static>> {
        props(id, &[])?
            .remove(name)
            .ok_or_else(|| fdo::Error::InvalidArgs("Unknown menu property".into()))
    }
    fn event(&self, id: i32, event: &str, _data: Variant<'_>, _time: u32) {
        if event == "clicked"
            && let Some(action) = item(id)
        {
            (self.0)(action);
        }
    }
    fn event_group(&self, events: Vec<(i32, &str, Variant<'_>, u32)>) -> Vec<i32> {
        let mut errors = vec![];
        for (id, event, data, time) in events {
            if id != 0 && item(id).is_none() {
                errors.push(id);
            } else {
                self.event(id, event, data, time);
            }
        }
        errors
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (vec![], vec![])
    }
}

async fn register(conn: &Connection, add: bool) -> zbus::Result<bool> {
    let owner = DBusProxy::new(conn)
        .await?
        .get_name_owner(WATCHER.try_into()?)
        .await?;
    let watcher = Proxy::new(conn, owner.as_str(), WATCH_PATH, WATCHER).await?;
    if add {
        watcher
            .call::<_, _, ()>("RegisterStatusNotifierItem", &(ITEM,))
            .await?;
    }
    watcher.get_property("IsStatusNotifierHostRegistered").await
}

async fn serve(send: Dispatch) -> zbus::Result<()> {
    let conn = crate::media::local_bus()?
        .method_timeout(std::time::Duration::from_secs(3))
        .serve_at(ITEM, Indicator(send.clone()))
        .serve_at(MENU_PATH, Menu(send.clone()))
        .build()
        .await?;
    let bus = DBusProxy::new(&conn).await?;
    let mut messages = MessageStream::from(&conn);
    let signal = || MatchRule::builder().msg_type(Type::Signal);
    bus.add_match_rule(
        signal()
            .sender("org.freedesktop.DBus")
            .interface("org.freedesktop.DBus")
            .member("NameOwnerChanged")
            .arg(0, WATCHER)
            .build()?,
    )
    .await?;
    bus.add_match_rule(
        signal()
            .sender(WATCHER)
            .path(WATCH_PATH)
            .interface(WATCHER)
            .build()?,
    )
    .await?;
    let mut ready = register(&conn, true).await;
    send(Available(ready.as_ref().is_ok_and(|v| *v)));
    while let Some(message) = messages.next().await {
        let message = message?;
        let header = message.header();
        if header.message_type() != Type::Signal {
            continue;
        }
        let owner = match header.member().map(|m| m.as_str()) {
            Some("NameOwnerChanged") => true,
            Some("StatusNotifierHostRegistered" | "StatusNotifierHostUnregistered") => false,
            _ => continue,
        };
        ready = register(&conn, owner || ready.is_err()).await;
        send(Available(ready.as_ref().is_ok_and(|v| *v)));
    }
    Ok(())
}

pub(super) fn start(proxy: EventLoopProxy<Message>) {
    let _ = std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || {
            let send: Dispatch = Arc::new(move |action| {
                let _ = proxy.send_event(Message::Tray(action));
            });
            let _ = block_on(serve(send.clone()));
            send(Available(false));
        });
}

#[test]
#[ignore = "requires a private dbus-run-session"]
fn isolated_tray() {
    use std::sync::mpsc;
    use zbus::OwnedVariant;
    assert_eq!(std::env::var("YARIXAMP_TEST_TRAY").as_deref(), Ok("1"));
    struct Watcher(mpsc::Sender<String>);
    #[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
    impl Watcher {
        #[zbus(property)]
        fn is_status_notifier_host_registered(&self) -> bool {
            true
        }
        fn register_status_notifier_item(
            &self,
            path: &str,
            #[zbus(header)] header: zbus::message::Header<'_>,
        ) {
            assert_eq!(path, ITEM);
            self.0.send(header.sender().unwrap().to_string()).unwrap();
        }
    }
    let (owner, service) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    let wait = std::time::Duration::from_secs(5);
    let host = block_on(
        crate::media::local_bus()
            .unwrap()
            .serve_at(WATCH_PATH, Watcher(owner))
            .build(),
    )
    .unwrap();
    std::thread::spawn(move || {
        let _ = block_on(serve(Arc::new(move |a| {
            let _ = tx.send(a);
        })));
    });
    assert_eq!(rx.recv_timeout(wait).unwrap(), Available(false));
    block_on(host.request_name(WATCHER)).unwrap();
    let name = service.recv_timeout(wait).unwrap();
    assert_eq!(rx.recv_timeout(wait).unwrap(), Available(true));
    let icon = block_on(Proxy::new(
        &host,
        name.as_str(),
        ITEM,
        "org.kde.StatusNotifierItem",
    ))
    .unwrap();
    assert_eq!(
        block_on(icon.get_property::<String>("Title")).unwrap(),
        "YarixAmp"
    );
    let pixels = block_on(icon.get_property::<Vec<Pixmap>>("IconPixmap")).unwrap();
    assert_eq!(pixels[0].2.len(), 32 * 32 * 4);
    block_on(icon.call::<_, _, ()>("Activate", &(1_i32, 2_i32))).unwrap();
    assert_eq!(rx.recv_timeout(wait).unwrap(), Activate);
    let menu = block_on(Proxy::new(
        &host,
        name.as_str(),
        MENU_PATH,
        "com.canonical.dbusmenu",
    ))
    .unwrap();
    type Row = (i32, HashMap<String, OwnedVariant>, Vec<OwnedVariant>);
    let (_, (_, _, rows)): (u32, Row) =
        block_on(menu.call("GetLayout", &(0_i32, -1_i32, Vec::<String>::new()))).unwrap();
    assert_eq!(rows.len(), MENU.len());
    for (row, (expected, label)) in rows.into_iter().zip(MENU) {
        let (id, mut props, _) = Row::try_from(row).unwrap();
        assert_eq!(
            String::try_from(props.remove("label").unwrap()).unwrap(),
            *label
        );
        block_on(menu.call::<_, _, ()>("Event", &(id, "clicked", Variant::from(0_i32), 0_u32)))
            .unwrap();
        assert_eq!(rx.recv_timeout(wait).unwrap(), *expected);
    }
    block_on(host.release_name(WATCHER)).unwrap();
    assert_eq!(rx.recv_timeout(wait).unwrap(), Available(false));
}
