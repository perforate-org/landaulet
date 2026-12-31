// Recursions that say nothing of what they do: landaulet finds out what they solve again and what
// they search in vain.
//
//	cd go && go build -o /tmp/unsaid ./examples/unsaid
//	landaulet measure -- /tmp/unsaid
package main

import landaulet "github.com/perforate-org/landaulet/go"

func fibonacci(n int) int {
	if n < 2 {
		return n
	}
	return fibonacci(n-1) + fibonacci(n-2)
}

func price(length int) int {
	return 1 + length*length*31%101
}

// cut is the most that a rod sells for, cut up.
func cut(left int, kept map[int]int) int {
	if known, ok := kept[left]; ok {
		return known
	}
	best := 0
	for first := 1; first <= left; first++ {
		best = max(best, price(first)+cut(left-first, kept))
	}
	kept[left] = best
	return best
}

// rod is a rod with the cuts made so far.
type rod struct {
	left int
	cuts string
}

// cutWithAWrongKey is the same, but the cuts so far are part of what a result is kept under.
func cutWithAWrongKey(left int, cuts string, kept map[rod]int) int {
	if known, ok := kept[rod{left, cuts}]; ok {
		return known
	}
	best := 0
	for first := 1; first <= left; first++ {
		rest := cutWithAWrongKey(left-first, cuts+string(rune('a'+first)), kept)
		best = max(best, price(first)+rest)
	}
	kept[rod{left, cuts}] = best
	return best
}

// reach is whether some of the steps add up to what is left, found by trying all.
func reach(steps []int, left int) bool {
	if len(steps) == 0 {
		return left == 0
	}
	return reach(steps[1:], left-steps[0]) || reach(steps[1:], left)
}

func on(name, cost string, from, to, step int, work func(int)) landaulet.Entry {
	var points landaulet.Points
	for n := from; n <= to; n += step {
		points = append(points, landaulet.Sizes{"n": float64(n)})
	}
	build := func(sizes landaulet.Sizes) int { return sizes.Count("n") }
	bench := landaulet.NewBench(landaulet.Declared{Name: name, Cost: cost}, points, build)
	return bench.Run(func(n *int) { work(*n) })
}

func main() {
	suite := &landaulet.Suite{}
	suite.
		With(on("fibonacci", "1.618^n", 6, 20, 2, func(n int) {
			landaulet.BlackBox(fibonacci(n))
		})).
		With(on("cut", "n^2", 8, 40, 4, func(n int) {
			landaulet.BlackBox(cut(n, map[int]int{}))
		})).
		With(on("cut_with_a_wrong_key", "n * 2^n", 4, 11, 1, func(n int) {
			landaulet.BlackBox(cutWithAWrongKey(n, "", map[rod]int{}))
		})).
		With(on("reach", "2^n", 4, 12, 1, func(n int) {
			steps := make([]int, n+1)
			for i := range steps {
				steps[i] = 2
			}
			// Only the last step fits.
			steps[n] = 1
			landaulet.BlackBox(reach(steps, 1))
		}))
	suite.Main()
}
