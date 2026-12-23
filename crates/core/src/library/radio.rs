use super::Library;
use rusqlite::{OptionalExtension, Result, params, params_from_iter};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Station {
    #[serde(rename = "providerId")]
    pub provider_id: String,
    pub stationuuid: String,
    pub name: String,
    pub url_resolved: String,
    pub tags: String,
    pub country: String,
    pub countrycode: String,
    pub language: String,
    pub codec: String,
    pub bitrate: i64,
    pub votes: i64,
    pub clickcount: i64,
    pub homepage: String,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub providers: Vec<String>,
    pub favorites_only: bool,
    pub genre: String,
    pub languages: Vec<String>,
    pub unlabeled: Vec<String>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub search: String,
}

#[derive(Serialize)]
pub struct Source {
    pub updated: f64,
    pub count: i64,
    pub error: String,
}

fn providers(ids: &[String]) -> String {
    if ids.is_empty() {
        return "1".into();
    }
    format!("provider_id IN ({})", vec!["?"; ids.len()].join(","))
}

impl Library {
    pub fn replace_stations(
        &mut self,
        provider: &str,
        updated: f64,
        stations: &[Station],
    ) -> Result<()> {
        let tx = self.write_transaction()?;
        tx.execute("DELETE FROM radio_stations WHERE provider_id=?", [provider])?;
        {
            let mut insert = tx.prepare(
                "INSERT OR REPLACE INTO radio_stations(
                    provider_id,station_id,name,url_resolved,tags,genre,country,country_code,
                    language,codec,bitrate,votes,click_count,homepage,fetched_at)
                 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            )?;
            for s in stations {
                let genre = s
                    .tags
                    .split(',')
                    .find(|x| !x.is_empty())
                    .unwrap_or_default()
                    .trim();
                insert.execute(params![
                    provider,
                    s.stationuuid,
                    s.name,
                    s.url_resolved,
                    s.tags,
                    genre,
                    s.country,
                    s.countrycode.to_uppercase(),
                    s.language.to_lowercase(),
                    s.codec,
                    s.bitrate,
                    s.votes,
                    s.clickcount,
                    s.homepage,
                    updated
                ])?;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO radio_sources_meta(provider_id,updated_at,station_count,last_error)
             VALUES(?,?,?,'')",
            params![provider, updated, stations.len()],
        )?;
        tx.commit()
    }

    pub fn record_error(&mut self, provider: &str, message: &str) -> Result<()> {
        let tx = self.write_transaction()?;
        tx.execute(
            "INSERT INTO radio_sources_meta(provider_id,updated_at,station_count,last_error)
             VALUES (?,0,0,?) ON CONFLICT(provider_id) DO UPDATE SET last_error=excluded.last_error",
            [provider, message],
        )?;
        tx.commit()
    }

    pub fn source(&self, provider: &str) -> Result<Option<Source>> {
        self.db.query_row(
            "SELECT updated_at,station_count,last_error FROM radio_sources_meta WHERE provider_id=?",
            [provider],
            |r| Ok(Source {updated:r.get(0)?,count:r.get(1)?,error:r.get(2)?}),
        ).optional()
    }

    pub fn has_languages(&self, provider: &str) -> Result<bool> {
        self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM radio_stations WHERE provider_id=? AND language!='')",
            [provider],
            |r| r.get(0),
        )
    }

    pub fn favorites(&self) -> Result<Vec<String>> {
        self.db
            .prepare("SELECT provider_id||':'||station_id FROM radio_favorites")?
            .query_map([], |r| r.get(0))?
            .collect()
    }

    pub fn set_favorite(
        &mut self,
        provider: &str,
        station: &str,
        added: Option<f64>,
    ) -> Result<()> {
        let tx = self.write_transaction()?;
        if let Some(time) = added {
            tx.execute(
                "INSERT OR REPLACE INTO radio_favorites(provider_id,station_id,added_at) VALUES(?,?,?)",
                params![provider,station,time],
            )?;
        } else {
            tx.execute(
                "DELETE FROM radio_favorites WHERE provider_id=? AND station_id=?",
                [provider, station],
            )?;
        }
        tx.commit()
    }

    pub fn genres(&self, ids: &[String]) -> Result<Vec<String>> {
        let sql = format!(
            "SELECT genre FROM radio_stations WHERE genre!='' AND {} GROUP BY LOWER(genre) ORDER BY COUNT(*) DESC LIMIT 80",
            providers(ids)
        );
        self.db
            .prepare(&sql)?
            .query_map(params_from_iter(ids), |r| r.get(0))?
            .collect()
    }

    pub fn stations(&self, f: Filter) -> Result<Vec<Station>> {
        let mut clauses = vec![providers(&f.providers)];
        let mut args = f.providers;
        if f.favorites_only {
            clauses.push("EXISTS (SELECT 1 FROM radio_favorites f WHERE f.provider_id=s.provider_id AND f.station_id=s.station_id)".into());
        }
        if !f.genre.is_empty() {
            clauses.push("(LOWER(genre)=? OR LOWER(tags) LIKE ?)".into());
            let g = f.genre.to_lowercase();
            args.extend([g.clone(), format!("%{g}%")]);
        }
        let langs: Vec<_> = f
            .languages
            .iter()
            .map(|x| x.trim())
            .filter(|x| !x.is_empty())
            .collect();
        if !langs.is_empty() {
            let mut alternatives = vec!["language LIKE ?".to_owned(); langs.len()];
            args.extend(langs.iter().map(|x| format!("%{}%", x.to_lowercase())));
            if !f.unlabeled.is_empty() {
                alternatives.push(providers(&f.unlabeled));
                args.extend(f.unlabeled);
            }
            clauses.push(format!("({})", alternatives.join(" OR ")));
        }
        if let Some(min) = f.min {
            clauses.push(format!("bitrate>={min}"));
        }
        if let Some(max) = f.max {
            clauses.push(format!("bitrate>0 AND bitrate<={max}"));
        }
        for word in f.search.to_lowercase().split_whitespace() {
            clauses.push("(LOWER(name) LIKE ? OR LOWER(tags) LIKE ? OR LOWER(country) LIKE ? OR language LIKE ?)".into());
            args.extend(vec![format!("%{word}%"); 4]);
        }
        let sql = format!(
            "SELECT provider_id,station_id,name,url_resolved,tags,country,country_code,
                    language,codec,bitrate,votes,click_count,homepage
             FROM radio_stations s WHERE {} ORDER BY click_count DESC,votes DESC,name ASC",
            clauses.join(" AND ")
        );
        self.db
            .prepare(&sql)?
            .query_map(params_from_iter(args), |r| {
                Ok(Station {
                    provider_id: r.get(0)?,
                    stationuuid: r.get(1)?,
                    name: r.get(2)?,
                    url_resolved: r.get(3)?,
                    tags: r.get(4)?,
                    country: r.get(5)?,
                    countrycode: r.get(6)?,
                    language: r.get(7)?,
                    codec: r.get(8)?,
                    bitrate: r.get(9)?,
                    votes: r.get(10)?,
                    clickcount: r.get(11)?,
                    homepage: r.get(12)?,
                })
            })?
            .collect()
    }
}
