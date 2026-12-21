# Changing a Shared File from Warm Handlers

Warm handler processes ([ADR 0111](adr/0111-yon-keeps-handler-processes-warm-by-default.md))
run one route in several processes at once. When a route reads a small
file, changes it and writes it back, two processes can read the same old
file, and one change is lost.

Hold a named lock around the read and the write
([ADR 0158](adr/0158-handlers-share-named-locks-held-by-the-server.md)).
The server keeps the lock. It frees the lock when the handler releases it,
when the request ends, when the handler process dies, and at the route
deadline at the latest. Waiters get the lock in the order they asked.

Write the new file to a temporary file in the same folder, then rename it
over the old one. A reader then never sees a half-written file.

## Go

```go
func (controller *ShelfController) AddBook(title string) error {
	return NamedLock{}.Hold("shelf", func() error {
		text, err := os.ReadFile("data/shelf.json")
		if err != nil {
			return err
		}
		var shelf Shelf
		if err := json.Unmarshal(text, &shelf); err != nil {
			return err
		}
		shelf.Titles = append(shelf.Titles, title)
		return replaceFile("data/shelf.json", shelf)
	})
}

func replaceFile(path string, shelf Shelf) error {
	text, err := json.Marshal(shelf)
	if err != nil {
		return err
	}
	temporary, err := os.CreateTemp(filepath.Dir(path), ".shelf-*")
	if err != nil {
		return err
	}
	defer os.Remove(temporary.Name())
	if _, err := temporary.Write(text); err != nil {
		temporary.Close()
		return err
	}
	if err := temporary.Close(); err != nil {
		return err
	}
	return os.Rename(temporary.Name(), path)
}
```

`Hold` returns `YonLockBusyError` when the lock was not free before the
route deadline.

## Other languages

The Go prelude has `NamedLock` today. Other preludes will add the same
name. Until then a handler can send the command through its resource call:
`{"operation":"lock","action":"hold","name":"shelf"}`, then
`{"operation":"lock","action":"release","name":"shelf"}`. The answer is
`{"held":true}` or `{"held":false}`. `waitMs` limits the wait. The server
binds the resource endpoint for a handler whose source contains
`NamedLock`.

## Limits

- Locks live inside one server process. Two servers or two machines that
  share a folder do not share locks; use a store with conditional writes.
- A request holds at most 16 names. A name has 1 to 128 bytes.
- Rename is atomic on one local file system. On a network mount, readers
  on other clients may see the change late or not atomically.
