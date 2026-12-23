use super::*;
use roxmltree::{Document, Node};
use std::{
    net::{Ipv4Addr, UdpSocket},
    time::Instant,
};

#[derive(Clone)]
pub(super) struct Server {
    control: Url,
    kind: String,
}

fn location(reply: &str, source: Ipv4Addr) -> Option<Url> {
    if !(source.is_private() || source.is_link_local() || source.is_loopback()) {
        return None;
    }
    let mut lines = reply.lines();
    if lines.next()?.split_whitespace().nth(1) != Some("200") {
        return None;
    }
    let value = lines
        .filter_map(|s| s.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("location"))?
        .1
        .trim();
    let url = Url::parse(value).ok()?;
    (web(&url) && url.host() == Some(url::Host::Ipv4(source))).then_some(url)
}
pub(super) fn discover(c: &Connection) -> Result<Vec<Entry>> {
    search(c, "239.255.255.250:1900", Duration::from_secs(3))
}
pub(super) fn search(c: &Connection, dest: &str, wait: Duration) -> Result<Vec<Entry>> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|_| "Cannot open discovery socket")?;
    socket
        .set_read_timeout(Some(Duration::from_millis(150)))
        .map_err(|_| "Cannot set discovery timeout")?;
    let query=b"M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:device:MediaServer:1\r\n\r\n";
    c.check()?;
    socket
        .send_to(query, dest)
        .map_err(|_| "Cannot search local network")?;
    let end = Instant::now() + wait;
    let mut buffer = [0; 8192];
    let mut urls = std::collections::HashSet::new();
    let mut rows = vec![];
    while Instant::now() < end && rows.len() < 64 {
        c.check()?;
        match socket.recv_from(&mut buffer) {
            Ok((n, std::net::SocketAddr::V4(from))) => {
                if let Ok(reply) = std::str::from_utf8(&buffer[..n])
                    && let Some(url) = location(reply, *from.ip())
                    && urls.insert(url.clone())
                {
                    rows.push(folder(
                        &url.origin().ascii_serialization(),
                        Page::Device(url),
                    ));
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            _ => return Err("Discovery failed"),
        }
    }
    Ok(rows)
}
fn related(base: &Url, path: &str) -> Option<Url> {
    if path.trim().is_empty() {
        return None;
    }
    let url = base.join(path.trim()).ok()?;
    (web(&url) && url.host() == base.host() && (base.scheme() == "http" || url.scheme() == "https"))
        .then_some(url)
}
fn parse(data: &str) -> Result<Document<'_>> {
    Document::parse_with_options(
        data,
        roxmltree::ParsingOptions {
            nodes_limit: 100000,
            ..Default::default()
        },
    )
    .map_err(|_| "Invalid UPnP XML")
}
fn child<'a>(node: Node<'a, '_>, tag: &str) -> &'a str {
    node.children()
        .find(|n| n.tag_name().name() == tag)
        .and_then(|n| n.text())
        .unwrap_or("")
        .trim()
}
fn description(data: &str, url: &Url) -> Result<(String, Server)> {
    let doc = parse(data)?;
    let root = doc.root_element();
    let base = related(url, child(root, "URLBase")).unwrap_or_else(|| url.clone());
    for service in root
        .descendants()
        .filter(|n| n.tag_name().name() == "service")
    {
        let kind = child(service, "serviceType");
        if kind
            .strip_prefix("urn:schemas-upnp-org:service:ContentDirectory:")
            .is_some_and(|v| v.parse::<u16>().is_ok())
            && let Some(control) = related(&base, child(service, "controlURL"))
        {
            let title = root
                .descendants()
                .find(|n| n.tag_name().name() == "friendlyName")
                .and_then(|n| n.text())
                .unwrap_or("Media Server");
            return Ok((
                title.to_owned(),
                Server {
                    control,
                    kind: kind.into(),
                },
            ));
        }
    }
    Err("No local ContentDirectory service")
}
pub(super) fn device(c: &Arc<Connection>, url: &Url) -> Result<Vec<Entry>> {
    let data = c.get(url)?;
    let (title, server) = description(
        std::str::from_utf8(&data).map_err(|_| "Invalid device description")?,
        url,
    )?;
    Ok(vec![folder(&title, Page::Folder(server, "0".into()))])
}
fn seconds(value: &str) -> f64 {
    value
        .split(':')
        .try_fold(0., |v, s| Some(v * 60. + s.parse::<f64>().ok()?))
        .unwrap_or_default()
}
fn didl(c: &Arc<Connection>, server: &Server, xml: &str, rows: &mut Vec<Entry>) -> Result<()> {
    let doc = parse(xml)?;
    for n in doc.root_element().children().filter(|n| n.is_element()) {
        if rows.len() >= MAX {
            break;
        }
        let title = child(n, "title");
        if n.tag_name().name() == "container" {
            if let Some(id) = n.attribute("id") {
                rows.push(folder(title, Page::Folder(server.clone(), id.into())))
            }
        } else if n.tag_name().name() == "item" {
            let class = child(n, "class");
            if !class.is_empty() && !class.starts_with("object.item.audioItem") {
                continue;
            }
            for r in n.children().filter(|n| n.tag_name().name() == "res") {
                let protocol = r.attribute("protocolInfo").unwrap_or_default();
                let mime = protocol.split(':').nth(2).unwrap_or_default();
                if !mime.starts_with("audio/")
                    && !(mime == "application/octet-stream"
                        && class.starts_with("object.item.audioItem"))
                {
                    continue;
                }
                let Some(url) = related(&server.control, r.text().unwrap_or_default()) else {
                    continue;
                };
                let art = related(&server.control, child(n, "albumArtURI"));
                let artist = match child(n, "artist") {
                    "" => child(n, "creator"),
                    x => x,
                };
                rows.push(song(
                    c,
                    Resource::File(url, art),
                    title,
                    artist,
                    child(n, "album"),
                    seconds(r.attribute("duration").unwrap_or_default()),
                ));
                break;
            }
        }
    }
    Ok(())
}
pub(super) fn browse(c: &Arc<Connection>, server: &Server, id: &str) -> Result<Vec<Entry>> {
    let escaped = id
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let kind = &server.kind;
    let mut rows = vec![];
    let mut start = 0usize;
    for _ in 0..100 {
        c.check()?;
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:Browse xmlns:u="{kind}"><ObjectID>{escaped}</ObjectID><BrowseFlag>BrowseDirectChildren</BrowseFlag><Filter>*</Filter><StartingIndex>{start}</StartingIndex><RequestedCount>200</RequestedCount><SortCriteria></SortCriteria></u:Browse></s:Body></s:Envelope>"#
        );
        let reply = bytes(
            c.agent
                .post(server.control.as_str())
                .header("Content-Type", "text/xml; charset=utf-8")
                .header("SOAPACTION", format!("\"{kind}#Browse\""))
                .send(body.as_str())
                .map_err(|_| "UPnP browse failed")?,
        )?;
        let doc = parse(std::str::from_utf8(&reply).map_err(|_| "Invalid SOAP encoding")?)?;
        let response = doc
            .descendants()
            .find(|n| n.tag_name().name() == "BrowseResponse")
            .ok_or("Invalid Browse response")?;
        let result = child(response, "Result");
        if !result.is_empty() {
            didl(c, server, result, &mut rows)?
        }
        let returned = child(response, "NumberReturned")
            .parse::<usize>()
            .unwrap_or_default();
        let total = child(response, "TotalMatches")
            .parse::<usize>()
            .unwrap_or_default();
        start = start.saturating_add(returned);
        if returned == 0 || start >= total || start >= MAX || rows.len() >= MAX {
            break;
        }
    }
    Ok(rows)
}
