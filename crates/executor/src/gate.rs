use crate::journal::Run;
use crate::{Made, Plan};

/// A plan that a person said yes to. Only this file can make one.
pub struct Approved {
    pub(crate) plan: Plan,
    /// The folders that may be removed again.
    pub(crate) made: Vec<Made>,
    _only_here: (),
}

/// Holds the plan the person is looking at. The UI gets its number and sends back only that.
#[derive(Default)]
pub struct Gate {
    last: u32,
    shown: Option<Plan>,
}

impl Gate {
    /// Replaces the plan that was shown before.
    pub fn show(&mut self, plan: Plan) -> u32 {
        self.last += 1;
        self.shown = Some(plan);
        self.last
    }

    /// The person said yes to this plan. Works once, and only for the latest plan.
    pub fn approve(&mut self, id: u32) -> Option<Approved> {
        if id != self.last {
            return None;
        }
        let plan = self.shown.take()?;
        Some(Approved {
            plan,
            made: vec![],
            _only_here: (),
        })
    }

    /// The person asked to undo this run. What may happen comes from the journal alone:
    /// each file goes back to where it was.
    pub(crate) fn approve_undo(run: &Run, id: u64) -> Option<Approved> {
        (run.id == id).then(|| Approved {
            plan: Plan {
                root: run.root.clone(),
                create: vec![],
                moves: run
                    .moves
                    .iter()
                    .map(|(m, _)| crate::Move {
                        from: m.to.clone(),
                        to: m.from.clone(),
                        ..*m
                    })
                    .collect(),
            },
            made: run.made.clone(),
            _only_here: (),
        })
    }
}

impl Approved {
    /// Lets a run clean up a folder it has just made.
    pub(crate) fn add_made(&mut self, made: Made) {
        self.made.push(made);
    }
}
