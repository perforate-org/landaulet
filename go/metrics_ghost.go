//go:build landaulet_ghost

package landaulet

// IsCounting always returns false in ghost builds (`-tags landaulet_ghost`).
func IsCounting() bool { return false }

// Ghost is a no-op in ghost builds (`-tags landaulet_ghost`), allowing the compiler to inline it away.
func Ghost(func()) {}

// Record is a no-op in ghost builds (`-tags landaulet_ghost`).
func Record(string, uint64) {}

// State is a no-op in ghost builds (`-tags landaulet_ghost`).
func State[K comparable](K) {}

// Node is a no-op in ghost builds (`-tags landaulet_ghost`).
func Node() (leave func()) { return func() {} }

// Useful is a no-op in ghost builds (`-tags landaulet_ghost`).
func Useful() {}

func startCall() {}

// TrackAlloc runs action directly with zero overhead in ghost builds (`-tags landaulet_ghost`).
func TrackAlloc(action func()) { action() }

func collectMetrics(action func()) map[string]uint64 {
	action()
	return nil
}
