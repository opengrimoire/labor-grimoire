//! The companies that the person follows, with their open jobs.

use jiff::Timestamp;
use lg_core::opening::{Company, Followed, Listed};
use sqlx::SqliteConnection;

use crate::{Store, StoreError};

/// A row of the jobs: the company, when the job was found, since when it is missing, and the job.
type Row = (String, i64, Option<i64>, String);

fn listed(found: i64, missing: Option<i64>, value: &str) -> Result<Listed, StoreError> {
    Ok(Listed {
        opening: serde_json::from_str(value)?,
        found: Timestamp::from_millisecond(found)?,
        missing: missing.map(Timestamp::from_millisecond).transpose()?,
    })
}

impl Store {
    /// Reads the companies that the person follows, without their jobs.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a company.
    pub async fn companies(&self) -> Result<Vec<Company>, StoreError> {
        let rows: Vec<String> = sqlx::query_scalar("SELECT value FROM companies ORDER BY board")
            .fetch_all(&self.reader)
            .await?;
        rows.iter()
            .map(|row| Ok(serde_json::from_str(row)?))
            .collect()
    }

    /// Reads a company that the person follows, with its jobs.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a company.
    pub async fn company(&self, board: &str) -> Result<Option<Followed>, StoreError> {
        let mut all = self.read_followed(Some(board)).await?;
        Ok(all.pop())
    }

    /// Reads all the companies that the person follows, with their jobs.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read, or if its content is not a company.
    pub async fn followed(&self) -> Result<Vec<Followed>, StoreError> {
        self.read_followed(None).await
    }

    async fn read_followed(&self, board: Option<&str>) -> Result<Vec<Followed>, StoreError> {
        // Both tables at the same moment.
        let mut transaction = self.reader.begin().await?;
        let companies: Vec<String> = sqlx::query_scalar(
            "SELECT value FROM companies WHERE ?1 IS NULL OR board = ?1 ORDER BY board",
        )
        .bind(board)
        .fetch_all(&mut *transaction)
        .await?;
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT company, found, missing, value FROM openings \
             WHERE ?1 IS NULL OR company = ?1 ORDER BY company, id",
        )
        .bind(board)
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;
        let mut rows = rows.into_iter().peekable();
        companies
            .iter()
            .map(|company| {
                let company: Company = serde_json::from_str(company)?;
                let mut openings = Vec::new();
                while let Some((_, found, missing, value)) =
                    rows.next_if(|(board, ..)| *board == company.board)
                {
                    openings.push(listed(found, missing, &value)?);
                }
                Ok(Followed { company, openings })
            })
            .collect()
    }
}

/// Writes a company, and leaves its jobs as they are.
pub(crate) async fn write_company(
    database: &mut SqliteConnection,
    company: &Company,
) -> Result<(), StoreError> {
    // A replaced row would take its jobs with it.
    sqlx::query(
        "INSERT INTO companies (board, value) VALUES (?1, ?2) \
         ON CONFLICT (board) DO UPDATE SET value = excluded.value",
    )
    .bind(&company.board)
    .bind(serde_json::to_string(company)?)
    .execute(database)
    .await?;
    Ok(())
}

/// Writes a company with its jobs, in place of the last ones.
pub(crate) async fn write_followed(
    database: &mut SqliteConnection,
    followed: &Followed,
) -> Result<(), StoreError> {
    let board = &followed.company.board;
    write_company(&mut *database, &followed.company).await?;
    sqlx::query("DELETE FROM openings WHERE company = ?1")
        .bind(board)
        .execute(&mut *database)
        .await?;
    for one in &followed.openings {
        sqlx::query(
            "INSERT INTO openings (company, id, found, missing, value) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(board)
        .bind(&one.opening.id)
        .bind(one.found.as_millisecond())
        .bind(one.missing.map(Timestamp::as_millisecond))
        .bind(serde_json::to_string(&one.opening)?)
        .execute(&mut *database)
        .await?;
    }
    Ok(())
}

/// Deletes a company with its jobs. Without the company nothing happens.
pub(crate) async fn delete_company(
    database: &mut SqliteConnection,
    board: &str,
) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM companies WHERE board = ?1")
        .bind(board)
        .execute(database)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use lg_core::opening::Opening;

    use super::*;
    use crate::Write;

    fn moment(day: u8) -> Timestamp {
        format!("2026-12-{day:02}T15:00:00Z")
            .parse()
            .expect("a moment")
    }

    fn followed(board: &str, ids: &[&str]) -> Followed {
        Followed {
            company: Company::new(board.into(), "Casa Nube".into(), moment(1)),
            openings: ids
                .iter()
                .map(|id| Listed {
                    opening: Opening {
                        id: (*id).to_owned(),
                        title: "Soldadora".into(),
                        place: "Mérida".into(),
                        countries: BTreeSet::from(["MX".into()]),
                        is_remote: false,
                        posted: None,
                        closes: None,
                        address: format!("https://empleos.example/{id}"),
                    },
                    found: moment(2),
                    missing: (*id == "2").then(|| moment(3)),
                })
                .collect(),
        }
    }

    #[tokio::test]
    async fn each_company_comes_back_with_its_own_jobs() {
        let store = Store::temporary().await.expect("a database");
        let one = followed("ashby/main/nube", &["1", "2"]);
        let none = followed("lever/main/nada", &[]);
        let other = followed("lever/main/nube", &["1"]);
        for company in [&other, &none, &one] {
            store
                .write(&[Write::Followed(company)])
                .await
                .expect("a save");
        }
        assert_eq!(
            store.followed().await.expect("companies"),
            [one.clone(), none, other]
        );
        assert_eq!(
            store.company("ashby/main/nube").await.expect("a company"),
            Some(one)
        );
        assert_eq!(store.company("ashby/main/no").await.expect("nothing"), None);
        assert_eq!(store.companies().await.expect("companies").len(), 3);
    }

    #[tokio::test]
    async fn a_change_of_the_company_leaves_its_jobs() {
        let store = Store::temporary().await.expect("a database");
        let mut company = followed("ashby/main/nube", &["1", "2"]);
        store
            .write(&[Write::Followed(&company)])
            .await
            .expect("a save");
        company.company.shown = Some(moment(4));
        store
            .write(&[Write::Company(&company.company)])
            .await
            .expect("a save");
        let stored = store.company("ashby/main/nube").await.expect("a company");
        assert_eq!(stored, Some(company));
        store
            .write(&[Write::NoCompany("ashby/main/nube")])
            .await
            .expect("a save");
        assert!(store.followed().await.expect("companies").is_empty());
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM openings")
            .fetch_one(&store.reader)
            .await
            .expect("a count");
        assert_eq!(left, 0);
    }
}
