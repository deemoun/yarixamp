//! RSS enclosures only. Reading a feed never follows item links or fetches artwork.
use super::{bounded, request};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::{Read, Write},
};
use url::Url;

#[derive(Clone, Serialize, Deserialize)]
pub struct Feed {
    pub url: Url,
    pub title: String,
    pub episodes: Vec<Episode>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Episode {
    pub title: String,
    pub date: String,
    pub url: Url,
    pub bytes: Option<u64>,
    format: String,
}

pub fn fetch(url: Url) -> Result<Feed, &'static str> {
    super::address(url.as_str())?;
    let (base, response) = request(url.clone(), &None, false, None)?;
    parse(url, &base, &bounded(response, 4 << 20)?)
}

fn parse(url: Url, base: &Url, data: &[u8]) -> Result<Feed, &'static str> {
    let xml = std::str::from_utf8(data).map_err(|_| "Expected UTF-8 RSS")?;
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            nodes_limit: 100_000,
            ..Default::default()
        },
    )
    .map_err(|_| "Invalid RSS document")?;
    let channel = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name("channel"))
        .ok_or("Missing RSS channel")?;
    let text = |node: roxmltree::Node, name: &str| -> String {
        node.children()
            .find(|n| n.has_tag_name(name))
            .and_then(|n| n.text())
            .unwrap_or_default()
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(256)
            .collect()
    };
    let mut seen = HashSet::new();
    let episodes: Vec<_> = channel
        .children()
        .filter(|n| n.has_tag_name("item"))
        .filter_map(|item| {
            let enc = item.children().find(|n| n.has_tag_name("enclosure"))?;
            let mut url = base.join(enc.attribute("url")?).ok()?;
            url.set_fragment(None);
            if !crate::directory::web(&url) || (base.scheme() == "https" && url.scheme() != "https")
            {
                return None;
            }
            let format = enc
                .attribute("type")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let mut episode = Episode {
                title: text(item, "title"),
                date: text(item, "pubDate"),
                url,
                format,
                bytes: enc
                    .attribute("length")
                    .and_then(|s| s.parse().ok())
                    .filter(|&n| n > 0),
            };
            episode.extension()?;
            if !seen.insert(episode.url.clone()) {
                return None;
            }
            if episode.title.is_empty() {
                episode.title = episode
                    .url
                    .path()
                    .rsplit('/')
                    .next()?
                    .chars()
                    .take(256)
                    .collect();
            }
            Some(episode)
        })
        .take(1000)
        .collect();
    if episodes.is_empty() {
        return Err("No supported RSS audio enclosures");
    }
    let mut title = text(channel, "title");
    if title.is_empty() {
        title = url.host_str().unwrap_or_default().into();
    }
    Ok(Feed {
        url,
        title,
        episodes,
    })
}

impl Episode {
    pub fn extension(&self) -> Option<&'static str> {
        match self.format.split(';').next()?.trim() {
            "audio/mpeg" | "audio/mp3" => Some("mp3"),
            "audio/ogg" | "application/ogg" => Some("ogg"),
            "audio/flac" | "audio/x-flac" => Some("flac"),
            "audio/wav" | "audio/x-wav" => Some("wav"),
            "" | "application/octet-stream" => {
                let path = self.url.path().to_ascii_lowercase();
                ["mp3", "ogg", "flac", "wav"]
                    .into_iter()
                    .find(|ext| path.rsplit_once('.').is_some_and(|(_, s)| s == *ext))
            }
            _ => None,
        }
    }

    pub fn download(
        &self,
        file: &mut std::fs::File,
        mut progress: impl FnMut(u64) -> bool,
    ) -> Result<(), &'static str> {
        const LIMIT: u64 = 512 << 20;
        super::address(self.url.as_str())?;
        let (_, response) = request(self.url.clone(), &None, false, None)?;
        if response.status() != 200 || self.extension().is_none() {
            return Err("Expected a complete audio file");
        }
        let length = response
            .headers()
            .get("content-length")
            .and_then(|h| h.to_str().ok()?.parse::<u64>().ok());
        if length.or(self.bytes).is_some_and(|n| n > LIMIT) {
            return Err("Episode exceeds 512 MiB");
        }
        let mut reader = response.into_body().into_reader();
        let mut buf = [0; 65536];
        let mut total = 0;
        loop {
            let n = reader.read(&mut buf).map_err(|_| "Download interrupted")?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > LIMIT {
                return Err("Episode exceeds 512 MiB");
            }
            if !progress(total) {
                return Err("Download canceled");
            }
            file.write_all(&buf[..n])
                .map_err(|_| "Cannot save episode")?;
        }
        if total == 0
            || length.is_some_and(|n| n != total)
            || self.bytes.is_some_and(|n| n != total)
        {
            return Err("Incomplete episode or incorrect RSS length");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enclosures() {
        let base = Url::parse("https://example.org/rss/index.xml").unwrap();
        let xml=br#"<rss><channel><title>A &amp; B</title>
        <item><enclosure url="http://example.org/audio.mp3"/></item>
        <item><enclosure url="https://u:p@example.org/audio.mp3"/></item>
        <item><enclosure url="x.exe"/></item>
        <item><title><![CDATA[Test & test]]></title><enclosure url="../test.mp3" length="42"/></item>
        <item><enclosure url="/test.mp3#dup"/></item></channel></rss>"#;
        let feed = parse(base.clone(), &base, xml).unwrap();
        assert_eq!(feed.title, "A & B");
        assert_eq!(feed.episodes.len(), 1);
        let ep = &feed.episodes[0];
        assert_eq!(ep.title, "Test & test");
        assert_eq!(ep.url.as_str(), "https://example.org/test.mp3");
        assert_eq!(ep.bytes, Some(42));
    }
}
