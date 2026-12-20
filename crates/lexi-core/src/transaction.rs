//! Transactions: the unit of change that the editor applies and undoes
//! (M1_PLAN section 3.2).

use crate::document::Document;
use crate::error::ModelError;
use crate::position::Selection;
use crate::step::{Mapping, Step};

/// A list of steps applied together, with the selection before and after.
///
/// Every edit the user makes is one transaction. Undo applies the inverse
/// transaction, which also restores the selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transaction {
    pub steps: Vec<Step>,
    pub selection_before: Selection,
    pub selection_after: Selection,
}

/// The result of applying a transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The transaction that undoes the one applied.
    pub inverse: Transaction,
    /// How the transaction moved positions.
    pub mapping: Mapping,
}

impl Document {
    /// Applies a transaction: all of its steps, or none.
    ///
    /// The selection before must be valid in the document as it is, and the
    /// selection after valid once the steps are applied. If any step fails, or the
    /// selection after is not valid, the steps already applied are undone and the
    /// error is returned. The document is then unchanged, except that block ids
    /// handed out meanwhile are not handed out again.
    pub fn apply(&mut self, tx: &Transaction) -> Result<Applied, ModelError> {
        self.check_selection(tx.selection_before)?;

        let mut inverses = Vec::with_capacity(tx.steps.len());
        let mut maps = Vec::with_capacity(tx.steps.len());
        for step in &tx.steps {
            match self.apply_step(step) {
                Ok((inverse, map)) => {
                    inverses.push(inverse);
                    maps.push(map);
                }
                Err(e) => {
                    self.roll_back(inverses);
                    return Err(e);
                }
            }
        }
        if let Err(e) = self.check_selection(tx.selection_after) {
            self.roll_back(inverses);
            return Err(e);
        }

        inverses.reverse();
        Ok(Applied {
            inverse: Transaction {
                steps: inverses,
                selection_before: tx.selection_after,
                selection_after: tx.selection_before,
            },
            mapping: Mapping(maps),
        })
    }

    /// Undoes steps that were just applied, last first.
    fn roll_back(&mut self, mut inverses: Vec<Step>) {
        while let Some(inverse) = inverses.pop() {
            if let Err(e) = self.apply_step(&inverse) {
                // The inverse of a step that was just applied always applies.
                unreachable!("undoing a step that was just applied failed: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BlockContent, BlockId};
    use crate::position::Position;

    fn doc() -> Document {
        Document::from_contents(vec![
            BlockContent::paragraph("first").unwrap(),
            BlockContent::paragraph("second").unwrap(),
        ])
        .unwrap()
    }

    #[test]
    fn applies_all_steps_and_inverts() {
        let mut d = doc();
        let before = d.blocks().to_vec();
        let a = d.blocks()[0].id();
        let caret = Selection::caret(Position::new(a, 5));
        let tx = Transaction {
            steps: vec![
                Step::InsertText {
                    at: Position::new(a, 5),
                    text: "!".into(),
                    runs: vec![],
                },
                Step::JoinBlocks { block: a },
            ],
            selection_before: caret,
            selection_after: Selection::caret(Position::new(a, 6)),
        };
        let applied = d.apply(&tx).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d.blocks()[0].text(), "first!second");
        assert_eq!(applied.inverse.selection_after, caret);

        d.apply(&applied.inverse).unwrap();
        assert_eq!(d.blocks(), &before[..]);
    }

    #[test]
    fn a_failing_step_leaves_the_document_unchanged() {
        let mut d = doc();
        let before = d.blocks().to_vec();
        let a = d.blocks()[0].id();
        let caret = Selection::caret(Position::new(a, 0));
        let tx = Transaction {
            steps: vec![
                Step::InsertText {
                    at: Position::new(a, 0),
                    text: "x".into(),
                    runs: vec![],
                },
                Step::JoinBlocks { block: a },
                Step::RemoveBlock {
                    block: BlockId(999),
                },
            ],
            selection_before: caret,
            selection_after: caret,
        };
        assert_eq!(d.apply(&tx), Err(ModelError::UnknownBlock(BlockId(999))));
        assert_eq!(d.blocks(), &before[..]);
        d.check_invariants().unwrap();
    }

    #[test]
    fn an_invalid_selection_after_leaves_the_document_unchanged() {
        let mut d = doc();
        let before = d.blocks().to_vec();
        let a = d.blocks()[0].id();
        let b = d.blocks()[1].id();
        let tx = Transaction {
            steps: vec![Step::JoinBlocks { block: a }],
            selection_before: Selection::caret(Position::new(b, 0)),
            // Block b no longer exists after the join.
            selection_after: Selection::caret(Position::new(b, 0)),
        };
        assert_eq!(d.apply(&tx), Err(ModelError::UnknownBlock(b)));
        assert_eq!(d.blocks(), &before[..]);
    }
}
