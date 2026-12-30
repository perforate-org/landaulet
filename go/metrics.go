package landaulet

import (
	"encoding/json"
	"io"
	"runtime"
	"sync"
)

var (
	metricsMu     sync.Mutex
	activeMetrics map[string]uint64
)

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
	metricsMu.Lock()
	active := activeMetrics != nil
	metricsMu.Unlock()
	if !active {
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

type countedPayload struct {
	Instructions uint64            `json:"instructions"`
	Metrics      map[string]uint64 `json:"metrics,omitempty"`
}

func writeCountedJSON(out io.Writer, defaultInstructions uint64, recorded map[string]uint64) error {
	instructions := defaultInstructions
	if v, ok := recorded["instructions"]; ok {
		instructions = v
		delete(recorded, "instructions")
	}
	payload := countedPayload{Instructions: instructions}
	if len(recorded) > 0 {
		payload.Metrics = recorded
	}
	data, err := json.Marshal(payload)
	if err != nil {
		return err
	}
	_, err = out.Write(append(data, '\n'))
	return err
}
