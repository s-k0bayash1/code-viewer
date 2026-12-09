package main

import (
	"fmt"

	"example.com/playground/internal/cache"
	db "example.com/playground/internal/store"
)

func main() {
	s := db.New("orders")
	c := cache.New(16)
	for i, key := range []string{"a", "b"} {
		c.Put(key, i)
	}
	fmt.Println(s.Name, c)
}
