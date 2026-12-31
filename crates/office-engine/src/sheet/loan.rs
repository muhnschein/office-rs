// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::set_cell;
use gridcraft_engine::{GroupToken, Session};

const TYPING: &str = "Typing";

struct Loan {
    page: usize,
    cell: String,
    input: String,
    group: GroupToken,
}

#[derive(Default)]
pub(crate) struct Lender {
    loan: Option<Loan>,
}

impl Lender {
    #[must_use]
    pub fn has_lent(&self) -> bool {
        self.loan.is_some()
    }

    pub fn lend(
        &mut self,
        session: &mut Session,
        page: usize,
        cell: &str,
        input: &str,
    ) -> Result<(), String> {
        if self.has_lent_this(page, cell, input) {
            return Ok(());
        }
        self.make_room(session, page, cell)?;
        let group = session.group_begin(TYPING).map_err(|e| e.to_string())?;
        let done = set_cell(session, page, cell, input);
        self.loan = Some(Loan {
            page,
            cell: cell.to_owned(),
            input: input.to_owned(),
            group,
        });
        if done.is_err() {
            self.take_back(session)?;
        }
        done
    }

    pub fn enter(
        &mut self,
        session: &mut Session,
        page: usize,
        cell: &str,
        input: &str,
    ) -> Result<(), String> {
        if self.has_lent_this(page, cell, input) {
            self.settle(session);
            return Ok(());
        }
        self.make_room(session, page, cell)?;
        set_cell(session, page, cell, input)
    }

    pub fn take_back(&mut self, session: &mut Session) -> Result<(), String> {
        self.loan.take().map_or(Ok(()), |loan| {
            session.group_rollback(loan.group).map_err(|e| e.to_string())
        })
    }

    pub fn settle(&mut self, session: &mut Session) {
        if let Some(loan) = self.loan.take() {
            session.group_end(loan.group).unwrap_or_default();
        }
    }

    fn has_lent_this(&self, page: usize, cell: &str, input: &str) -> bool {
        self.is_in(page, cell) && self.loan.as_ref().is_some_and(|loan| loan.input == input)
    }

    fn is_in(&self, page: usize, cell: &str) -> bool {
        let loan = self.loan.as_ref();
        loan.is_some_and(|loan| loan.page == page && loan.cell == cell)
    }

    fn make_room(&mut self, session: &mut Session, page: usize, cell: &str) -> Result<(), String> {
        if self.is_in(page, cell) {
            return self.take_back(session);
        }
        self.settle(session);
        Ok(())
    }
}
