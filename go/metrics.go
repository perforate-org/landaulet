//go:build !landaulet_ghost

package landaulet

import (
	"runtime"
	"sync"
)

var (
	metricsMu     sync.Mutex
	activeMetrics map[string]uint64
)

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
		metricsMu.Unlock()
	}()
	action()
	return collected
}
