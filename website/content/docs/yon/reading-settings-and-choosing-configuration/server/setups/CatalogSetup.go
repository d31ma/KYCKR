// @Setup
// @Settings({"path":"catalog","defaults":{"pageSize":20,"cacheEnabled":false}})
// @WhenProfile("development")
// @WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
type CatalogSetup struct {
	// @Min(1)
	// @Max(100)
	pageSize     int64
	cacheEnabled bool
}

func (CatalogSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) {
	return NewBehaviorConfiguration(), nil
}
