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
	for part, want := range map[string][2]uint64{"work": {34, 16}, "fresh": {2, 2}} {
		var out bytes.Buffer
		args := []string{"count", "fibonacci", "average", part, "2", "n=5"}
		if err := suite.Answer(args, &out, strings.NewReader("")); err != nil {
			t.Fatalf("count failed: %v", err)
		}
		var counted countedPayload
		if err := json.Unmarshal(out.Bytes(), &counted); err != nil {
			t.Fatalf("bad count JSON: %v", err)
		}
		if got := [2]uint64{counted.Metrics["calls"], counted.Metrics["states"]}; got != want {
			t.Fatalf("%s: calls and states are %v, not %v", part, got, want)
		}
	}
}
