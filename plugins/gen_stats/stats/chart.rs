use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
fn time(s: f64) -> String {
    let m = (s / 60.) as u64;
    match m {
        0 if s > 0. => "< 1 MIN".into(),
        0..60 => format!("{m} MIN"),
        _ if m.is_multiple_of(60) => format!("{} H", m / 60),
        _ => format!("{} H {} MIN", m / 60, m % 60),
    }
}
fn plays(n: i64) -> String {
    if n == 1 {
        "1 PLAY".into()
    } else {
        format!("{n} PLAYS")
    }
}
fn local(t: i64) -> libc::tm {
    let mut out = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut out) };
    out
}
fn day(t: i64, month: bool) -> String {
    let d = local(t);
    if month {
        format!(
            "{} {}",
            d.tm_mday,
            [
                "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"
            ][d.tm_mon as usize]
        )
    } else {
        ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"][d.tm_wday as usize].into()
    }
}
fn level(n: f64, peak: f64) -> f64 {
    if peak > 0. {
        (1000. * (n / peak).clamp(0., 1.)).round() / 1000.
    } else {
        0.
    }
}
const TRACKS:&str="SELECT t.title,CASE WHEN t.stream THEN t.artist||' · on '||t.station WHEN t.artist='' THEN t.album WHEN t.album='' THEN t.artist ELSE t.artist||' · '||t.album END,t.url,t.art,sum(l.counted),sum(l.seconds)
 FROM listens l JOIN tracks t ON l.track=t.id WHERE l.at>=?1 AND (NOT t.stream OR t.artist!='') GROUP BY t.id HAVING sum(l.seconds)>=1 ORDER BY 5 DESC,6 DESC LIMIT 10";
const ARTISTS:&str="WITH songs AS (SELECT t.*,sum(l.counted) plays,sum(l.seconds) seconds FROM tracks t JOIN listens l ON t.id=l.track WHERE l.at>=?1 AND t.artist!='' GROUP BY t.id),
 ranked AS (SELECT *,row_number() OVER(PARTITION BY lower(artist) ORDER BY stream,plays DESC,seconds DESC) AS rank FROM songs)
 SELECT max(artist),count(*)||CASE count(*) WHEN 1 THEN ' song' ELSE ' songs' END,max(CASE WHEN rank=1 THEN url END),max(CASE WHEN rank=1 THEN art END),sum(plays),sum(seconds) FROM ranked GROUP BY lower(artist) ORDER BY 5 DESC,6 DESC LIMIT 10";
const STATIONS:&str="SELECT (SELECT station FROM tracks x JOIN listens y ON x.id=y.track WHERE x.url=t.url AND x.stream ORDER BY y.at DESC LIMIT 1),count(DISTINCT CASE WHEN t.artist!='' THEN t.id END)||' songs heard',t.url,NULL,0,sum(l.seconds)
 FROM tracks t JOIN listens l ON t.id=l.track WHERE t.stream AND l.at>=?1 GROUP BY t.url ORDER BY 6 DESC LIMIT 10";
impl Stats {
    pub(super) fn draw(&mut self, db: &Connection) -> rusqlite::Result<()> {
        let radio = self.view == "Stations";
        let (prefix, count, hours, width, pitch, ticks): (&str, i64, i64, i64, i64, &[i64]) =
            match self.period.as_str() {
                "3 days" => ("days", 12, 6, 14, 20, &[0, 4, 8]),
                "Month" => ("month", 30, 24, 6, 8, &[0, 7, 14, 21, 29]),
                _ => ("week", 7, 24, 26, 36, &[0, 1, 2, 3, 4, 5, 6]),
            };
        let now = now() as i64;
        let slot = hours * 3600;
        let since = now - count * slot;
        let mut d = local(now);
        d.tm_hour = ((d.tm_hour as i64 / hours + 1) * hours) as i32;
        d.tm_min = 0;
        d.tm_sec = 0;
        d.tm_isdst = -1;
        let start = unsafe { libc::mktime(&mut d) } - count * slot;
        let sql = match self.view.as_str() {
            "Stations" => STATIONS,
            "Artists" => ARTISTS,
            _ => TRACKS,
        };
        let mut query = db.prepare(sql)?;
        let top = query
            .query_map([since], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, f64>(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let by_time = radio || top.iter().all(|r| r.4 == 0);
        let max = top
            .first()
            .map_or(0., |r| if by_time { r.5 } else { r.4 as f64 });
        self.rows.clear();
        let mut changes = vec![];
        let mut add = |id: String, mut patch: Value| {
            if self.sent.get(&id) != Some(&patch) {
                self.sent.insert(id.clone(), patch.clone());
                patch["id"] = json!(id);
                changes.push(patch);
            }
        };
        for i in 0..10 {
            let mut name = String::new();
            let mut detail = String::new();
            let mut value = String::new();
            let mut image = String::new();
            let mut amount = 0.;
            let mut available = false;
            if let Some((title, subtitle, url, art, n, s)) = top.get(i) {
                name = title.clone();
                detail = subtitle.clone();
                self.rows.push(url.clone());
                available = self.playlist.contains_key(url) || Path::new(url).is_file();
                amount = if by_time { *s } else { *n as f64 };
                value = if !available {
                    "MISSING".into()
                } else if by_time {
                    time(*s)
                } else if i == 0 {
                    format!("{} · {}", plays(*n), time(*s))
                } else {
                    plays(*n)
                };
                if let Some(id) = art {
                    let jpeg: Vec<u8> =
                        db.query_row("SELECT jpeg FROM art WHERE id=?", [id], |r| r.get(0))?;
                    image = STANDARD.encode(jpeg);
                }
            } else if i == 0 {
                name = "Nothing played yet".into();
                detail = "Play something: it's counted here, on this Mac".into();
            }
            let room = 46usize.saturating_sub(value.len());
            let cut = |s: &str| {
                if s.chars().count() > room {
                    format!(
                        "{}…",
                        s.chars().take(room.saturating_sub(1)).collect::<String>()
                    )
                } else {
                    s.to_owned()
                }
            };
            if i == 0 {
                add("detail0".into(), json!({"text":cut(&detail)}))
            } else {
                name = cut(&name)
            }
            add(
                format!("name{i}"),
                json!({"text":name.chars().take(128).collect::<String>()}),
            );
            add(format!("art{i}"), json!({"image":image}));
            add(format!("value{i}"), json!({"text":value}));
            add(format!("play{i}"), json!({"enabled":available}));
            add(
                format!("bar{i}"),
                json!({"visible":i<top.len(),"value":level(amount,max)}),
            );
        }
        let mut chart = vec![(0i64, 0f64); count as usize];
        let mut q=db.prepare("SELECT cast((l.at-?1)/?2 AS INTEGER),sum(l.counted),sum(l.seconds) FROM listens l JOIN tracks t ON t.id=l.track WHERE l.at>=?1 AND (?3=0 OR t.stream) GROUP BY 1")?;
        let mut rows = q.query(params![start, slot, radio])?;
        while let Some(row) = rows.next()? {
            if let Some(v) = chart.get_mut(row.get::<_, usize>(0)?) {
                *v = (row.get(1)?, row.get(2)?)
            }
        }
        let peak = chart.iter().map(|v| v.1).fold(0., f64::max);
        for (p, len) in [("days", 12), ("week", 7), ("month", 30)] {
            for i in 0..len {
                let id = format!("{p}{i}");
                if p != prefix {
                    add(id, json!({"visible":false}));
                    continue;
                }
                let (n, s) = chart[i as usize];
                let t = start + i * slot;
                let mut tip = format!("{} {}", day(t, false), day(t, true));
                if hours == 6 {
                    tip += &format!(
                        ", {:02}:00–{:02}:00",
                        local(t).tm_hour,
                        local(t + slot).tm_hour
                    );
                }
                let desc = if s == 0. {
                    "nothing played".into()
                } else if radio {
                    format!("{} on the radio", time(s))
                } else if n > 0 {
                    format!("{}, {}", plays(n), time(s))
                } else {
                    time(s)
                };
                add(
                    id,
                    json!({"visible":true,"value":level(s,peak),"tip":format!("{tip}: {}",desc.to_lowercase())}),
                );
            }
        }
        for i in 0..7 {
            let id = format!("tick{i}");
            if let Some(&index) = ticks.get(i) {
                let x = 6
                    + (263 - ((count - 1) * pitch + width)) / 2
                    + index * pitch
                    + width / 2
                    + if hours == 6 { 30 } else { 0 };
                let label = if i + 1 == ticks.len() {
                    "TODAY".into()
                } else {
                    day(start + index * slot, count == 30)
                };
                add(
                    id,
                    json!({"visible":true,"at":[(x-17).clamp(6,235),100],"text":label}),
                );
            } else {
                add(id, json!({"visible":false}))
            }
        }
        let (n,s):(i64,f64)=db.query_row("SELECT coalesce(sum(l.counted),0),coalesce(sum(l.seconds),0) FROM listens l JOIN tracks t ON l.track=t.id WHERE l.at>=? AND (?=0 OR t.stream)",params![since,radio],|r|Ok((r.get(0)?,r.get(1)?)))?;
        let summary = if radio {
            format!("{} ON THE RADIO", time(s))
        } else {
            format!("{} · {}", time(s), plays(n))
        };
        add(
            "total".into(),
            json!({"text":format!("{} · {summary}",self.period.to_uppercase())}),
        );
        for chunk in changes.chunks(25) {
            println!("{}", json!({"cmd":"skin_set","controls":chunk}))
        }
        Ok(())
    }
}
