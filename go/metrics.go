//go:build !landaulet_ghost

package landaulet

import (
	"runtime"
	"sync"
)

var (
	metricsMu     sync.Mutex
	activeMetrics map[string]uint64
	// The states of the current call. A key of another type is another state.
	states map[any]*knownState
	// The calls for a state that the function is in, the innermost last.
	stateCalls []stateCall
	// Where stackDepth writes the stack.
	stack = make([]uintptr, 64)
)

type knownState struct {
	// Whether it asked for another in any of its calls: one that then asks for none only looked its
	// result up.
	asks bool
}

// stateCall is a call for a state.
type stateCall struct {
	state *knownState
	depth int
	// Whether it is counted as one that solves the state.
	isSolved bool
}

// IsCounting reports whether a `driver count` run is currently active.
func IsCounting() bool {
	metricsMu.Lock()
	active := activeMetrics != nil
	metricsMu.Unlock()
	return active
}

// Ghost runs measurement-only code solely during `driver count`.
// Build with `-tags landaulet_ghost` to erase all Ghost/Record/TrackAlloc calls at compile time.
func Ghost(action func()) {
	if IsCounting() {
		action()
	}
}

// Record accumulates a deterministic domain metric value (e.g. "message_bytes", "queries",
// "pages_read", "space") for the current `driver count` run. Ignored outside `count` mode.
func Record(metric string, value uint64) {
	metricsMu.Lock()
	if activeMetrics != nil {
		activeMetrics[metric] += value
	}
	metricsMu.Unlock()
}

// State says that the function got to the state key of the problem it solves: what a call of a
// recursion is given, as [2]int{i, j}.
//
// `landaulet measure --backend driver` sets how often a state is solved ("solved") against how many
// different ones there are ("states"), and says so where the same is solved again and again. A call
// that asks for no other state, where the same state did before, has only looked up a result kept and
// is not one that solves it. All are counted as "calls".
//
// Say it first thing in the call, before a result kept is looked up. Leave out of the key what does
// not change the result. All calls of a recursion have to be in one goroutine. Each call that is
// measured starts without any states.
func State[K comparable](key K) {
	metricsMu.Lock()
	defer metricsMu.Unlock()
	if activeMetrics == nil {
		return
	}
	activeMetrics["calls"]++
	state, known := states[key]
	if !known {
		if states == nil {
			states = make(map[any]*knownState)
		}
		state = &knownState{}
		states[key] = state
		activeMetrics["states"]++
	}
	enterState(state, stackDepth())
}

// enterState goes into a call for a state. The caller holds the lock.
func enterState(state *knownState, depth int) {
	// Those no less deep have ended.
	for len(stateCalls) > 0 && stateCalls[len(stateCalls)-1].depth >= depth {
		stateCalls = stateCalls[:len(stateCalls)-1]
	}
	if len(stateCalls) > 0 {
		caller := &stateCalls[len(stateCalls)-1]
		caller.state.asks = true
		caller.solve()
	}
	stateCalls = append(stateCalls, stateCall{state: state, depth: depth})
	if !state.asks {
		stateCalls[len(stateCalls)-1].solve()
	}
}

// solve counts the call, once, as one that solves its state.
func (call *stateCall) solve() {
	if !call.isSolved {
		call.isSolved = true
		activeMetrics["solved"]++
	}
}

// stackDepth is how many calls the goroutine is in.
func stackDepth() int {
	for {
		if depth := runtime.Callers(0, stack); depth < len(stack) {
			return depth
		}
		stack = make([]uintptr, 2*len(stack))
	}
}

// startCall starts the next call without any states or open nodes.
func startCall() {
	metricsMu.Lock()
	forgetCall()
	metricsMu.Unlock()
}

// forgetCall leaves no states or open nodes. The caller holds the lock.
func forgetCall() {
	states = nil
	stateCalls = nil
	openNodes = nil
}

// TrackAlloc runs action and records exact Go heap bytes ("space") and allocation count ("allocs")
// via runtime.ReadMemStats during `driver count`.
func TrackAlloc(action func()) {
	if !IsCounting() {
		action()
		return
	}
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	action()
	runtime.ReadMemStats(&after)
	if after.TotalAlloc >= before.TotalAlloc {
		Record("space", after.TotalAlloc-before.TotalAlloc)
	}
	if after.Mallocs >= before.Mallocs {
		Record("allocs", after.Mallocs-before.Mallocs)
	}
}

func collectMetrics(action func()) map[string]uint64 {
	collected := make(map[string]uint64)
	metricsMu.Lock()
	previous := activeMetrics
	activeMetrics = collected
	metricsMu.Unlock()
	defer func() {
		metricsMu.Lock()
		activeMetrics = previous
		forgetCall()
		metricsMu.Unlock()
	}()
	action()
	return collected
}
