//! MobyGames' Moby Scores from `metadata/mobygames.csv` (§27).

use rusqlite::{params, Connection};

use super::{ImportError, ImportResult};
use crate::db::queries::family_expr;

/// One score row: a game named by collection family and shortcode (§1).
#[derive(Debug, Clone, PartialEq)]
pub struct MobyScore {
    pub collection: String,
    pub shortcode: String,
    pub moby_id: i64,
    pub moby_score: f64,
}

/// Parse the CSV (`collection,shortcode,moby_id,moby_score,...`, header
/// required, `#` lines are comments). Extra columns are for people only.
pub fn parse_scores(text: &str) -> ImportResult<Vec<MobyScore>> {
    let mut reader = csv::ReaderBuilder::new()
        .comment(Some(b'#'))
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers = reader.headers().map_err(|e| ImportError::Other(e.to_string()))?.clone();
    let col = |name: &str| {
        headers
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| ImportError::Other(format!("mobygames.csv: no `{name}` column")))
    };
    let (c, s, i, v) = (col("collection")?, col("shortcode")?, col("moby_id")?, col("moby_score")?);
    let mut out = Vec::new();
    for (n, rec) in reader.records().enumerate() {
        let rec = rec.map_err(|e| ImportError::Other(e.to_string()))?;
        let bad = || ImportError::Other(format!("mobygames.csv: bad row {}", n + 1));
        out.push(MobyScore {
            collection: rec.get(c).ok_or_else(bad)?.to_string(),
            shortcode: rec.get(s).ok_or_else(bad)?.to_string(),
            moby_id: rec.get(i).and_then(|x| x.parse().ok()).ok_or_else(bad)?,
            moby_score: rec.get(v).and_then(|x| x.parse().ok()).ok_or_else(bad)?,
        });
    }
    Ok(out)
}

/// Write the scores into `games`, every language variant of a game alike.
/// Clears earlier scores first. Returns the rows that matched no game.
pub fn apply_scores(conn: &Connection, scores: &[MobyScore]) -> ImportResult<Vec<MobyScore>> {
    let tx = conn.unchecked_transaction().map_err(crate::db::DbError::from)?;
    tx.execute("UPDATE games SET moby_score = NULL, moby_id = NULL", [])
        .map_err(crate::db::DbError::from)?;
    let mut unmatched = Vec::new();
    {
        let mut stmt = tx
            .prepare(&format!(
                "UPDATE games AS g SET moby_score = ?1, moby_id = ?2 \
                 WHERE g.shortcode = ?3 AND {} = ?4",
                family_expr("g")
            ))
            .map_err(crate::db::DbError::from)?;
        for row in scores {
            let n = stmt
                .execute(params![row.moby_score, row.moby_id, row.shortcode, row.collection])
                .map_err(crate::db::DbError::from)?;
            if n == 0 {
                unmatched.push(row.clone());
            }
        }
    }
    tx.commit().map_err(crate::db::DbError::from)?;
    Ok(unmatched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Game;

    fn game(title: &str, shortcode: &str, source: &str, language: &str) -> Game {
        Game {
            title: title.to_string(),
            platform: "MS-DOS".to_string(),
            language: language.to_string(),
            shortcode: Some(shortcode.to_string()),
            torrent_source: Some(source.to_string()),
            ..Default::default()
        }
    }

    const CSV: &str = "# comment line\n\
        collection,shortcode,moby_id,moby_score,year,title\n\
        eXoDOS,DOTT,719,8.7,1993,\"Maniac Mansion: Day of the Tentacle\"\n\
        eXoDOS,Gone,1,5.0,1990,Not in the catalogue\n";

    #[test]
    fn parses_rows_and_skips_comments() {
        let rows = parse_scores(CSV).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            MobyScore { collection: "eXoDOS".into(), shortcode: "DOTT".into(), moby_id: 719, moby_score: 8.7 }
        );
    }

    #[test]
    fn rejects_a_file_without_the_key_columns() {
        assert!(parse_scores("title,score\nDOOM,8\n").is_err());
    }

    /// A language pack row shares its eXoDOS game's score (one family, §1);
    /// the same shortcode in another family is a different game.
    #[test]
    fn scores_every_variant_of_the_family_and_reports_misses() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::init(&conn).unwrap();
        // insert_games leaves torrent_source unset; set it per row afterwards.
        let rows = [
            game("Day of the Tentacle", "DOTT", "eXoDOS", "EN"),
            game("Day of the Tentacle", "DOTT", "eXoDOS_GLP", "DE"),
            game("Other game", "DOTT", "eXoWin3x", "EN"),
        ];
        crate::db::queries::insert_games(&conn, &rows).unwrap();
        for (i, g) in rows.iter().enumerate() {
            conn.execute(
                "UPDATE games SET torrent_source = ?1 WHERE id = ?2",
                params![g.torrent_source, i as i64 + 1],
            )
            .unwrap();
        }

        let unmatched = apply_scores(&conn, &parse_scores(CSV).unwrap()).unwrap();
        assert_eq!(unmatched.len(), 1);
        assert_eq!(unmatched[0].shortcode, "Gone");

        let scored: Vec<(String, Option<f64>, Option<i64>)> = conn
            .prepare("SELECT torrent_source, moby_score, moby_id FROM games ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            scored,
            vec![
                ("eXoDOS".into(), Some(8.7), Some(719)),
                ("eXoDOS_GLP".into(), Some(8.7), Some(719)),
                ("eXoWin3x".into(), None, None),
            ]
        );
    }
}
