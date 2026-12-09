package cache

type Cache struct {
	size int
	data map[string]int
}

// New は cache.New。store.New と同じ名前
func New(size int) *Cache {
	return &Cache{size: size, data: map[string]int{}}
}

func (c *Cache) Put(key string, value int) {
	c.data[key] = value
}
