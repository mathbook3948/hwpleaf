use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;

const NODE_SLACK: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Records,
    Memory,
}

/// What reading one document may still spend: records to read and bytes to build with.
///
/// Every structure the reader builds from the streams is charged here when it is made, at its
/// size with the room a growing vector keeps free, and nothing is given back. The total charged
/// is therefore at least what the reader holds at any moment. Once a charge fails, every later
/// one fails too, so a loop that stops on a failed charge ends at once.
#[derive(Debug)]
pub(crate) struct Budget {
    records: u64,
    bytes: u64,
    limit: u64,
    failure: Option<Failure>,
}

impl Budget {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            records: limits.max_records,
            bytes: limits.max_memory_bytes,
            limit: limits.max_memory_bytes,
            failure: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn unlimited() -> Self {
        Self::new(&Limits {
            max_records: u64::MAX,
            max_memory_bytes: u64::MAX,
            ..Limits::default()
        })
    }

    /// Counts one record read, and returns whether it may be read.
    pub(crate) fn record(&mut self) -> bool {
        self.records(1)
    }

    /// Counts `count` records read, and returns whether they may be read.
    pub(crate) fn records(&mut self, count: usize) -> bool {
        if self.failure.is_some() {
            return false;
        }
        let count = u64::try_from(count).unwrap_or(u64::MAX);
        match self.records.checked_sub(count) {
            Some(left) => {
                self.records = left;
                true
            }
            None => {
                self.failure = Some(Failure::Records);
                false
            }
        }
    }

    /// Charges `count` bytes, and returns whether the budget had them.
    pub(crate) fn bytes(&mut self, count: usize) -> bool {
        if self.failure.is_some() {
            return false;
        }
        let count = u64::try_from(count).unwrap_or(u64::MAX);
        match self.bytes.checked_sub(count) {
            Some(left) => {
                self.bytes = left;
                true
            }
            None => {
                self.failure = Some(Failure::Memory);
                false
            }
        }
    }

    /// Charges one node of type `T` that is kept in a vector, and `heap` bytes it owns.
    pub(crate) fn node<T>(&mut self, heap: usize) -> bool {
        self.bytes(
            size_of::<T>()
                .saturating_mul(NODE_SLACK)
                .saturating_add(heap),
        )
    }

    /// Whether no charge has failed yet.
    pub(crate) fn alive(&self) -> bool {
        self.failure.is_none()
    }

    /// The error of the charge that failed, if one did.
    pub(crate) fn check(&self) -> Result<(), Error> {
        match self.failure {
            None => Ok(()),
            Some(Failure::Records) => Err(Error::new(
                ErrorKind::LimitExceeded,
                "the document holds too many records",
            )),
            Some(Failure::Memory) => Err(Error::new(
                ErrorKind::LimitExceeded,
                format!(
                    "the document would take more than {} bytes of memory to read",
                    self.limit
                ),
            )),
        }
    }
}

#[cfg(test)]
#[path = "budget.test.rs"]
mod tests;
