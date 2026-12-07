// @yon::Service()
type CounterService struct {
	value int
}

func (counter *CounterService) Value() int { return 42 }
