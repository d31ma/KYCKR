// @Delegate
type PureValidatorDelegate struct{}

func (PureValidatorDelegate) Check(
	// @Check(ProductInput)
	input BehaviorValue,
) (BehaviorValue, error) { return input, nil }
