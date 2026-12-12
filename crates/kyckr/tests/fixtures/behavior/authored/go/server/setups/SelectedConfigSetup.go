// @Setup
// @WhenProfile("development", "test")
// @WhenSetting({"name":"cache.enabled","havingValue":"true","matchIfMissing":false})
type SelectedConfigSetup struct{}

func (SelectedConfigSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) {
	if execution.Partition != "configured" {
		return nil, &BehaviorError{Code: "adapter", Message: "Inactive configuration executed"}
	}
	return NewBehaviorConfiguration(), nil
}
