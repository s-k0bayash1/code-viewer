package store

type Store struct {
	Name string
}

// New は store.New。cache.New と同じ名前
func New(name string) *Store {
	return &Store{Name: name}
}
