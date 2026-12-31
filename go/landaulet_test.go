package landaulet

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"
)

func demoSuite(freshCalls, workCalls *int) *Suite {
	suite := &Suite{}
	suite.With(
		NewBench(
			Declared{Name: "demo", Cost: "n", Constants: map[string]float64{"K": 8}},
			Doubling("n", 8, 16),
			func(s Sizes) int { return s.Count("n") },
		).Rounds(4).Fresh(func(*int) {
			*freshCalls++
		}).Run(func(n *int) {
			*workCalls += *n
			Record("message_bytes", uint64(*n)*4)
			BlackBox(*workCalls)
		}),
	)
	return suite
}

func TestDoublingAndProduct(t *testing.T) {
	xs := Doubling("n", 4, 16)
	if len(xs) != 3 || xs[0].Count("n") != 4 || xs[2].Count("n") != 16 {
		t.Fatalf("unexpected doubling points: %+v", xs)
	}
	ys := Doubling("m", 2, 4)
	grid := Product(xs, ys)
	if len(grid) != 6 || grid[0].Count("m") != 2 || grid[5].Count("n") != 16 {
		t.Fatalf("unexpected product points: %+v", grid)
	}
}

func TestDescribeAndRun(t *testing.T) {
	var freshCalls, workCalls int
	suite := demoSuite(&freshCalls, &workCalls)

	var out bytes.Buffer
	if err := suite.Answer([]string{"describe"}, &out, strings.NewReader("")); err != nil {
		t.Fatalf("describe failed: %v", err)
	}
	text := out.String()
	for _, want := range []string{`"language":"go"`, `"counter":"driver"`, `"batch_marker":"*landauletBatchBoundary*"`} {
		if !strings.Contains(text, want) {
			t.Fatalf("missing %s in describe output: %s", want, text)
		}
	}

	if err := suite.Answer([]string{"run", "demo", "average", "fresh", "3", "n=8"}, &out, strings.NewReader("")); err != nil {
		t.Fatalf("fresh run failed: %v", err)
	}
	if err := suite.Answer([]string{"run", "demo", "average", "work", "2", "n=16"}, &out, strings.NewReader("")); err != nil {
		t.Fatalf("work run failed: %v", err)
	}
	if freshCalls != 5 || workCalls != 32 {
		t.Fatalf("unexpected counts: fresh=%d work=%d", freshCalls, workCalls)
	}
}

func TestCountAndBatch(t *testing.T) {
	var freshCalls, workCalls int
	suite := demoSuite(&freshCalls, &workCalls)

	var countOut bytes.Buffer
	if err := suite.Answer([]string{"count", "demo", "average", "work", "3", "n=8"}, &countOut, strings.NewReader("")); err != nil {
		t.Fatalf("count failed: %v", err)
	}
	var counted countedPayload
	if err := json.Unmarshal(countOut.Bytes(), &counted); err != nil {
		t.Fatalf("bad count JSON: %v", err)
	}
	if counted.Instructions != 3 || counted.Metrics["message_bytes"] != 96 {
		t.Fatalf("unexpected count payload: %+v", counted)
	}

	batch := "[\"run\",\"demo\",\"average\",\"fresh\",\"2\",\"n=8\"]\n" +
		"[\"run\",\"demo\",\"average\",\"work\",\"3\",\"n=8\"]\n"
	var out bytes.Buffer
	if err := suite.Answer([]string{"batch"}, &out, strings.NewReader(batch)); err != nil {
		t.Fatalf("batch failed: %v", err)
	}
	if freshCalls != 8 || workCalls != 48 {
		t.Fatalf("unexpected counts after batch: fresh=%d work=%d", freshCalls, workCalls)
	}
}

func fibonacci(n int) int {
	State(n)
	if n < 2 {
		return n
	}
	return fibonacci(n-1) + fibonacci(n-2)
}

func TestStatesAreCountedForEachCallByItself(t *testing.T) {
	suite := &Suite{}
	suite.With(NewBench(
		Declared{Name: "fibonacci", Cost: "1, states: n"},
		Doubling("n", 5, 5),
		func(s Sizes) int { return s.Count("n") },
	).Fresh(func(*int) {
		State("readied")
	}).Run(func(n *int) {
		BlackBox(fibonacci(*n))
		// Another type of key is another state.
		State([2]int{*n, 0})
	}))
	for part, want := range map[string][3]uint64{"work": {34, 16, 34}, "fresh": {2, 2, 2}} {
		metrics := countedMetrics(t, suite, "fibonacci", "average", part, "2", "n=5")
		if got := stateCounts(metrics); got != want {
			t.Fatalf("%s: calls, states and solved are %v, not %v", part, got, want)
		}
	}
}

func stateCounts(metrics map[string]uint64) [3]uint64 {
	return [3]uint64{metrics["calls"], metrics["states"], metrics["solved"]}
}

func rods(length int, kept map[int]int) int {
	State(length)
	if found, known := kept[length]; known {
		return found
	}
	found := 1
	for rest := range length {
		found += rods(rest, kept)
	}
	kept[length] = found
	return found
}

func TestAResultLookedUpIsNotSolvedAgain(t *testing.T) {
	suite := &Suite{}
	suite.With(NewBench(
		Declared{Name: "rods", Cost: "1"},
		Doubling("n", 6, 6),
		func(s Sizes) int { return s.Count("n") },
	).Run(func(n *int) {
		BlackBox(rods(*n, map[int]int{}))
	}))
	// Length 0 asks for none, and is solved each of the 6 times; the 6 others once.
	want := [3]uint64{44, 14, 24}
	if got := stateCounts(countedMetrics(t, suite, "rods", "average", "work", "2", "n=6")); got != want {
		t.Fatalf("calls, states and solved are %v, not %v", got, want)
	}
}

func countedMetrics(t *testing.T, suite *Suite, args ...string) map[string]uint64 {
	t.Helper()
	var out bytes.Buffer
	if err := suite.Answer(append([]string{"count"}, args...), &out, strings.NewReader("")); err != nil {
		t.Fatalf("count failed: %v", err)
	}
	var counted countedPayload
	if err := json.Unmarshal(out.Bytes(), &counted); err != nil {
		t.Fatalf("bad count JSON: %v", err)
	}
	return counted.Metrics
}

// search goes through a binary tree of which only the sixth leaf is a result.
func search(depth, at int) {
	defer Node()()
	if depth > 0 {
		search(depth-1, 2*at)
		search(depth-1, 2*at+1)
	} else if at == 5 {
		Useful()
	}
}

func TestNodesOnTheWayToAResultAreLive(t *testing.T) {
	suite := &Suite{}
	suite.With(NewBench(
		Declared{Name: "search", Cost: "1, nodes: 2^n"},
		Doubling("n", 3, 3),
		func(s Sizes) int { return s.Count("n") },
	).Run(func(n *int) {
		search(*n, 0)
		// Without its end: the next call must not take it for its own.
		Node()
	}))
	metrics := countedMetrics(t, suite, "search", "average", "work", "2", "n=3")
	if got := [2]uint64{metrics["nodes"], metrics["live"]}; got != [2]uint64{32, 8} {
		t.Fatalf("nodes and live ones are %v", got)
	}
}
