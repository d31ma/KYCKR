#[Delegate]
struct LedgerDelegate {
    #[Autowired]
    behaviors: BehaviorContext,
}

impl LedgerDelegate {
    #[Transactional({"adapter":"data"})]
    fn post(&self, id: BehaviorValue) -> BehaviorResult<BehaviorValue> {
        self.behaviors.repository::<ProductEntity>()?.save(BehaviorValue::object([("id", id)]))
    }

    #[Transactional({"adapter":"data"})]
    fn refuse(&self, id: BehaviorValue) -> BehaviorResult<BehaviorValue> {
        let _ = self.behaviors.repository::<ProductEntity>()?.save(BehaviorValue::object([("id", id)]))?;
        Err(BehaviorError::new("validation", "the ledger refused the entry"))
    }
}

