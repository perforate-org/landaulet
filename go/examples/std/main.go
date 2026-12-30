// Go's standard library operations, whose costs landaulet brings along:
//
//	(cd go && go build -o /tmp/go-std ./examples/std)
//	landaulet measure --record crates/cli/costs/go.json -- /tmp/go-std
package main

import (
	"container/heap"
	"slices"

	landaulet "github.com/perforate-org/landaulet/go"
)

type rng struct{ state uint64 }

func (r *rng) next() uint64 {
	r.state += 0x9e3779b97f4a7c15
	z := (r.state ^ (r.state >> 30)) * 0xbf58476d1ce4e5b9
	z = (z ^ (z >> 27)) * 0x94d049bb133111eb
	return z ^ (z >> 31)
}

func (r *rng) below(limit int) int {
	return int(r.next() % uint64(limit))
}

type u64Heap []uint64

func (h u64Heap) Len() int           { return len(h) }
func (h u64Heap) Less(i, j int) bool { return h[i] < h[j] }
func (h u64Heap) Swap(i, j int)      { h[i], h[j] = h[j], h[i] }
func (h *u64Heap) Push(x any)        { *h = append(*h, x.(uint64)) }
func (h *u64Heap) Pop() any {
	old := *h
	n := len(old)
	item := old[n-1]
	*h = old[:n-1]
	return item
}

type state[C any] struct {
	of   C
	keys []uint64
	key  uint64
	gen  rng
}

func (s *state[C]) present() { s.key = s.keys[s.gen.below(len(s.keys))] }
func (s *state[C]) absent()  { s.key = s.gen.next() }

func makeKeys(sizes landaulet.Sizes) []uint64 {
	g := rng{state: 1}
	n := sizes.Count("n")
	out := make([]uint64, n)
	for i := range out {
		out[i] = g.next()
	}
	return out
}

func withRoom(keys []uint64) []uint64 {
	out := make([]uint64, len(keys), len(keys)*2)
	copy(out, keys)
	return out
}

func makeBench[C any](name, cost string, pts landaulet.Points, collect func([]uint64) C) *landaulet.Bench[state[C]] {
	return landaulet.NewBench(
		landaulet.Declared{Name: name, Cost: cost},
		pts,
		func(s landaulet.Sizes) state[C] {
			ks := makeKeys(s)
			return state[C]{of: collect(ks), keys: ks, gen: rng{state: 2}}
		},
	)
}

func addSliceBenches(suite *landaulet.Suite) {
	sizes := landaulet.Doubling("n", 2048, 131072)
	sortSizes := landaulet.Doubling("n", 1024, 32768)
	identity := func(k []uint64) []uint64 { return k }
	sorted := func(k []uint64) []uint64 {
		c := slices.Clone(k)
		slices.Sort(c)
		return c
	}

	suite.
		With(makeBench("append", "1", sizes, withRoom).Rounds(1024).Run(func(s *state[[]uint64]) {
			s.of = append(s.of, 1)
		})).
		With(makeBench("slices.Contains", "n", sizes, identity).Rounds(16).Fresh(func(s *state[[]uint64]) {
			s.absent()
		}).Run(func(s *state[[]uint64]) {
			landaulet.BlackBox(slices.Contains(s.of, s.key))
		})).
		With(makeBench("slices.BinarySearch", "log(n)", sizes, sorted).Rounds(1024).Fresh(func(s *state[[]uint64]) {
			s.present()
		}).Run(func(s *state[[]uint64]) {
			_, ok := slices.BinarySearch(s.of, s.key)
			landaulet.BlackBox(ok)
		})).
		With(makeBench("slices.Sort", "n * log(n)", sortSizes, identity).Rounds(4).Fresh(func(s *state[[]uint64]) {
			for i := range s.of {
				s.of[i] = s.gen.next()
			}
		}).Run(func(s *state[[]uint64]) {
			slices.Sort(s.of)
		})).
		With(makeBench("slices.Reverse", "n", sizes, identity).Rounds(16).Run(func(s *state[[]uint64]) {
			slices.Reverse(s.of)
		})).
		With(makeBench("slices.Clone", "n", landaulet.Doubling("n", 2048, 32768), identity).Rounds(4).Run(func(s *state[[]uint64]) {
			landaulet.BlackBox(slices.Clone(s.of))
		}))
}

func addMapAndHeapBenches(suite *landaulet.Suite) {
	sizes := landaulet.Doubling("n", 2048, 131072)
	heapSizes := landaulet.Doubling("n", 4096, 262144)

	makeMap := func(keys []uint64) map[uint64]uint64 {
		m := make(map[uint64]uint64, len(keys)*2)
		for _, k := range keys {
			m[k] = k
		}
		return m
	}
	makeHeap := func(keys []uint64) u64Heap {
		h := make(u64Heap, len(keys), len(keys)*2)
		for i, k := range keys {
			h[i] = k + 1
		}
		heap.Init(&h)
		return h
	}

	suite.
		With(makeBench("map.get", "expected: 1", sizes, makeMap).Rounds(256).Fresh(func(s *state[map[uint64]uint64]) {
			s.present()
		}).Run(func(s *state[map[uint64]uint64]) {
			landaulet.BlackBox(s.of[s.key])
		})).
		With(makeBench("map.set", "expected: 1", sizes, makeMap).Rounds(256).Fresh(func(s *state[map[uint64]uint64]) {
			s.present()
		}).Run(func(s *state[map[uint64]uint64]) {
			s.of[s.key] = 1
		})).
		With(makeBench("heap.Push", "log(n)", heapSizes, makeHeap).Rounds(128).Run(func(s *state[u64Heap]) {
			heap.Push(&s.of, uint64(0))
		})).
		With(makeBench("heap.Pop", "log(n)", heapSizes, makeHeap).Rounds(128).Run(func(s *state[u64Heap]) {
			landaulet.BlackBox(heap.Pop(&s.of))
		}))
}

func main() {
	suite := &landaulet.Suite{}
	addSliceBenches(suite)
	addMapAndHeapBenches(suite)
	suite.Main()
}
